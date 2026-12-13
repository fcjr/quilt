use std::{
    fmt,
    fs::File,
    io::{Read, Write},
    path::Path,
    str::FromStr,
};

use anyhow::{Context, Result, ensure};
use aws_lc_rs::{
    encoding::AsDer,
    signature::{KeyPair, ML_DSA_65, ML_DSA_65_SIGNING, PqdsaKeyPair, UnparsedPublicKey},
};
use iroh::{EndpointId, SecretKey};
use tempfile::NamedTempFile;

const MAGIC: &[u8; 8] = b"QUILT01\0";
pub const SIGNATURE_LEN: usize = 3309;

pub fn random() -> Result<[u8; 32]> {
    let mut buf = [0; 32];
    getrandom::fill(&mut buf).map_err(|_| anyhow::anyhow!("OS randomness unavailable"))?;
    Ok(buf)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pin {
    pub endpoint: EndpointId,
    pub digest: blake3::Hash,
}

impl fmt::Display for Pin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "q1.{}.{}", self.endpoint, self.digest)
    }
}

impl FromStr for Pin {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        let (id, hash) = value
            .strip_prefix("q1.")
            .and_then(|s| s.split_once('.'))
            .context("expected q1.ENDPOINT.FINGERPRINT")?;
        let pin = Self {
            endpoint: id.parse()?,
            digest: blake3::Hash::from_hex(hash)?,
        };
        ensure!(pin.to_string() == value, "noncanonical device pin");
        Ok(pin)
    }
}

impl Pin {
    pub fn verify(self, key: &[u8], message: &[u8], signature: &[u8]) -> Result<()> {
        ensure!(blake3::hash(key) == self.digest, "untrusted device key");
        UnparsedPublicKey::new(&ML_DSA_65, key)
            .verify(message, signature)
            .map_err(|_| anyhow::anyhow!("invalid device proof"))
    }
}

pub struct Device {
    pub routing: SecretKey,
    signing: PqdsaKeyPair,
    pub public: Vec<u8>,
    // Keep the exclusive runtime lock for the lifetime of the endpoint.
    _file: File,
}

impl Device {
    pub fn init(path: &Path) -> Result<Pin> {
        let mut temp = NamedTempFile::new_in(path.parent().context("invalid key path")?)?;
        temp.write_all(MAGIC)?;
        temp.write_all(&random()?)?;
        temp.write_all(&random()?)?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(path)
            .context("cannot create key (refusing to replace an existing file)")?;
        Ok(Self::read(path, false)?.pin())
    }

    pub fn read(path: &Path, exclusive: bool) -> Result<Self> {
        let mut file = File::open(path).context("open device key (run init first)")?;
        let meta = file.metadata()?;
        ensure!(
            meta.is_file() && meta.len() == 72,
            "invalid device key file"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            ensure!(
                meta.permissions().mode() & 0o077 == 0,
                "key must be private (chmod 600)"
            );
        }
        if exclusive {
            file.try_lock()
                .context("cannot lock device key (already in use?)")?;
        }
        let mut magic = [0; 8];
        let mut routing = [0; 32];
        let mut signing = [0; 32];
        file.read_exact(&mut magic)?;
        ensure!(&magic == MAGIC, "unsupported key format");
        file.read_exact(&mut routing)?;
        file.read_exact(&mut signing)?;
        let signing = PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, &signing)
            .map_err(|_| anyhow::anyhow!("invalid device seed"))?;
        let public = signing
            .public_key()
            .as_der()
            .map_err(|_| anyhow::anyhow!("invalid public key"))?
            .as_ref()
            .to_vec();
        Ok(Self {
            routing: SecretKey::from_bytes(&routing),
            signing,
            public,
            _file: file,
        })
    }

    pub fn pin(&self) -> Pin {
        Pin {
            endpoint: self.routing.public(),
            digest: blake3::hash(&self.public),
        }
    }

    pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>> {
        let mut signature = vec![0; SIGNATURE_LEN];
        let len = self
            .signing
            .sign(message, &mut signature)
            .map_err(|_| anyhow::anyhow!("device signing failed"))?;
        ensure!(len == SIGNATURE_LEN, "unexpected signature size");
        Ok(signature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_pin_exclusive_use_and_no_overwrite() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("device.key");
        let pin = Device::init(&path)?;
        assert!(Device::init(&path).is_err());
        let device = Device::read(&path, true)?;
        assert!(Device::read(&path, true).is_err());
        assert_eq!(pin, device.pin());
        assert_eq!(pin, pin.to_string().parse()?);
        assert!(format!("{pin}.extra").parse::<Pin>().is_err());
        drop(device);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))?;
            assert!(Device::read(&path, false).is_err());
        }
        Ok(())
    }
}
