//! Deterministic, non-secret test vector. No network traffic.
//! A real publisher generates fresh keys and a new random nonce per encryption.
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use ed25519_dalek::{Signer, SigningKey};

fn be_string(bytes: &[u8]) -> Vec<u8> {
    [format!("{}:", bytes.len()).as_bytes(), bytes].concat()
}

fn associated(generation: u64, slot: u64, seq: u64, writer: &[u8; 32]) -> Vec<u8> {
    [
        b"quilt-dht-1".as_slice(),
        &[1],
        &generation.to_be_bytes(),
        &slot.to_be_bytes(),
        &seq.to_be_bytes(),
        writer,
    ]
    .concat()
}

#[test]
fn compact_bep44_hint() {
    let writer = SigningKey::from_bytes(&[1; 32]);
    let public = writer.verifying_key();
    let reader_secret = [2u8; 32];
    let (generation, slot, seq) = (4u64, 83000u64, 9u64);
    let info = associated(generation, slot, seq, public.as_bytes());
    let key = blake3::keyed_hash(&reader_secret, &info);
    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    let nonce = XNonce::from_slice(&[3; 24]);
    let mut plain = [0u8; 72];
    plain[..8].copy_from_slice(&((slot + 1) * 21600 + 300).to_be_bytes());
    plain[8] = 1;
    let relay_id = blake3::hash(b"https://relay.example.org/");
    plain[9..25].copy_from_slice(&relay_id.as_bytes()[..16]);
    let sealed = cipher
        .encrypt(
            nonce,
            Payload {
                msg: &plain,
                aad: &info,
            },
        )
        .unwrap();
    let v = [&[1u8][..], nonce.as_slice(), &sealed].concat();
    let encoded = be_string(&v);
    assert_eq!((v.len(), encoded.len()), (113, 117));
    let to_sign = [format!("3:seqi{seq}e1:v").as_bytes(), &encoded].concat();
    let signature = writer.sign(&to_sign);
    public.verify_strict(&to_sign, &signature).unwrap();
    let open = |aad: &[u8]| {
        cipher.decrypt(
            XNonce::from_slice(&v[1..25]),
            Payload { msg: &v[25..], aad },
        )
    };
    assert_eq!(open(&info).unwrap(), plain);
    assert!(open(&associated(generation, slot + 1, seq, public.as_bytes())).is_err());
    assert!(open(&associated(generation, slot, seq + 1, public.as_bytes())).is_err());
    let fake = SigningKey::from_bytes(&reader_secret).sign(&to_sign);
    assert!(public.verify_strict(&to_sign, &fake).is_err());
    assert_eq!(
        blake3::hash(&v).to_hex().as_str(),
        "346d3f06b01883eb8e24fdee00a3e4da9de4161fb675d8a37158dcf489fa2cdb"
    );
    println!(
        "BEP44 v bytes = {}, encoded = {}, BLAKE3(v) = {}",
        v.len(),
        encoded.len(),
        blake3::hash(&v)
    );
}
