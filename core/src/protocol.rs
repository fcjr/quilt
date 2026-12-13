//! Experimental, directly pinned profile. Each connection opens one service once.
use anyhow::{Result, ensure};
use iroh::endpoint::{Connection, RecvStream, SendStream};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::identity::{Device, Pin, SIGNATURE_LEN, random};

pub const ALPN: &[u8] = b"/quilt/lab/share/1";
const HELLO: u8 = 1;
const HOST: u8 = 2;
const CLIENT: u8 = 3;
const ACCEPT: u8 = 4;
const NONCE: usize = 32;
pub type Service = [u8; 32];

fn header(kind: u8, len: usize) -> [u8; 5] {
    let [a, b, c, d] = ((len + 1) as u32).to_be_bytes();
    [a, b, c, d, kind]
}

async fn send(out: &mut (impl AsyncWrite + Unpin), kind: u8, body: &[u8]) -> Result<()> {
    out.write_all(&header(kind, body.len())).await?;
    out.write_all(body).await?;
    Ok(())
}

async fn receive(input: &mut (impl AsyncRead + Unpin), kind: u8, len: usize) -> Result<Vec<u8>> {
    let mut prefix = [0; 5];
    input.read_exact(&mut prefix).await?;
    // The expected size is local. Never allocate from a peer-provided length.
    ensure!(prefix == header(kind, len), "unexpected frame");
    let mut body = vec![0; len];
    input.read_exact(&mut body).await?;
    Ok(body)
}

fn transcript(client: Pin, host: Pin, hello: &[u8]) -> blake3::Hasher {
    let mut h = blake3::Hasher::new();
    h.update(ALPN);
    for pin in [client, host] {
        h.update(pin.endpoint.as_bytes());
        h.update(pin.digest.as_bytes());
    }
    h.update(&header(HELLO, hello.len())).update(hello);
    h
}

fn proof_input(role: u8, digest: blake3::Hash, exporter: &[u8; 32]) -> Vec<u8> {
    [
        b"quilt-lab-proof-1".as_slice(),
        &[role],
        digest.as_bytes(),
        exporter,
    ]
    .concat()
}

fn proof(
    conn: &Connection,
    hash: &mut blake3::Hasher,
    role: u8,
    unsigned: &[u8],
) -> Result<Vec<u8>> {
    hash.update(&header(role, unsigned.len() + SIGNATURE_LEN))
        .update(unsigned);
    let digest = hash.finalize();
    let mut exporter = [0; 32];
    conn.export_keying_material(
        &mut exporter,
        b"EXPORTER-Quilt-lab-share-1",
        digest.as_bytes(),
    )
    .map_err(|_| anyhow::anyhow!("cannot bind proof to connection"))?;
    Ok(proof_input(role, digest, &exporter))
}

pub struct Channel {
    pub tx: SendStream,
    pub rx: RecvStream,
}

pub async fn host(conn: &Connection, me: &Device, peer: Pin, service: Service) -> Result<Channel> {
    ensure!(
        conn.remote_id() == peer.endpoint,
        "unapproved routing identity"
    );
    let (mut tx, mut rx) = conn.accept_bi().await?;
    ensure!(rx.id().index() == 0, "expected first stream");
    let hello = receive(&mut rx, HELLO, NONCE + service.len()).await?;
    ensure!(hello[NONCE..] == service, "unknown service");
    let mut hash = transcript(peer, me.pin(), &hello);
    let mut flight = [random()?.as_slice(), &me.public].concat();
    let signature = me.sign(&proof(conn, &mut hash, HOST, &flight)?)?;
    hash.update(&signature);
    flight.extend(signature);
    send(&mut tx, HOST, &flight).await?;
    let response = receive(&mut rx, CLIENT, me.public.len() + SIGNATURE_LEN).await?;
    let (key, sig) = response.split_at(me.public.len());
    peer.verify(key, &proof(conn, &mut hash, CLIENT, key)?, sig)?;
    Ok(Channel { tx, rx })
}

impl Channel {
    /// Called only after authentication and successful connection to the fixed backend.
    pub async fn accept(&mut self) -> Result<()> {
        send(&mut self.tx, ACCEPT, &[]).await
    }
}

pub async fn client(
    conn: &Connection,
    me: &Device,
    peer: Pin,
    service: Service,
) -> Result<Channel> {
    ensure!(
        conn.remote_id() == peer.endpoint,
        "unexpected host endpoint"
    );
    let (mut tx, mut rx) = conn.open_bi().await?;
    let hello = [random()?.as_slice(), &service].concat();
    let mut hash = transcript(me.pin(), peer, &hello);
    send(&mut tx, HELLO, &hello).await?;
    let unsigned = NONCE + me.public.len();
    let flight = receive(&mut rx, HOST, unsigned + SIGNATURE_LEN).await?;
    let (body, sig) = flight.split_at(unsigned);
    peer.verify(&body[NONCE..], &proof(conn, &mut hash, HOST, body)?, sig)?;
    hash.update(sig);
    let signature = me.sign(&proof(conn, &mut hash, CLIENT, &me.public)?)?;
    send(
        &mut tx,
        CLIENT,
        &[me.public.as_slice(), &signature].concat(),
    )
    .await?;
    receive(&mut rx, ACCEPT, 0).await?;
    Ok(Channel { tx, rx })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn bad_type_oversize_and_truncated_frames_fail() {
        for wire in [
            &[0xff; 5][..],
            &header(CLIENT, 64),
            &header(HELLO, 64),
            &[0, 0],
        ] {
            assert!(receive(&mut &wire[..], HELLO, 64).await.is_err());
        }
    }

    #[test]
    fn proofs_are_not_interchangeable() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let key = dir.path().join("device");
        let pin = Device::init(&key)?;
        let other = Device::init(&dir.path().join("other"))?;
        let d = Device::read(&key, false)?;
        let digest = transcript(pin, other, &[0; 64]).finalize();
        let msg = proof_input(HOST, digest, &[42; 32]);
        let sig = d.sign(&msg)?;
        pin.verify(&d.public, &msg, &sig)?;
        assert!(other.verify(&d.public, &msg, &sig).is_err());
        for changed in [
            proof_input(CLIENT, digest, &[42; 32]),
            proof_input(HOST, digest, &[43; 32]),
            proof_input(HOST, transcript(other, pin, &[0; 64]).finalize(), &[42; 32]),
            proof_input(HOST, transcript(pin, other, &[1; 64]).finalize(), &[42; 32]),
        ] {
            assert!(pin.verify(&d.public, &changed, &sig).is_err());
        }
        Ok(())
    }
}
