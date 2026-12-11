//! Loopback feasibility experiment. No TUN, public discovery, accounts or production keys.
use aws_lc_rs::{
    encoding::AsDer,
    signature::{KeyPair, ML_DSA_65, ML_DSA_65_SIGNING, PqdsaKeyPair, UnparsedPublicKey},
};
use iroh::{
    Endpoint, EndpointAddr, RelayConfig, RelayMode, RelayUrl,
    endpoint::{Connection, presets},
};
use iroh_relay::server::{RelayConfig as Listener, Server, ServerConfig};
use rustls::crypto::aws_lc_rs::{default_provider, kx_group};
use std::{net::Ipv4Addr, time::Duration};

const ALPN: &[u8] = b"/quilt/probe/1";
async fn relay() -> (Server, RelayUrl) {
    let mut cfg = ServerConfig::default();
    cfg.relay = Some(Listener::new((Ipv4Addr::LOCALHOST, 0)));
    let server = Server::spawn(cfg).await.unwrap();
    let url = format!("http://{}", server.http_addr().unwrap())
        .parse()
        .unwrap();
    (server, url)
}
async fn peer(url: RelayUrl, hybrid: bool) -> Endpoint {
    let mut tls = default_provider();
    tls.kx_groups = vec![if hybrid {
        kx_group::X25519MLKEM768
    } else {
        kx_group::X25519
    }];
    let ep = Endpoint::builder(presets::Empty)
        .crypto_provider(tls.into())
        .clear_ip_transports()
        .clear_address_lookup()
        .relay_mode(RelayMode::Custom(RelayConfig::new(url, None).into()))
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .unwrap();
    ep.online().await;
    assert_eq!(ep.addr().ip_addrs().count(), 0);
    ep
}

fn proof(c: &Connection, role: u8, ctx: &[u8]) -> Vec<u8> {
    let mut key = [0; 32];
    c.export_keying_material(&mut key, b"EXPORTER-Quilt-probe-1", ctx)
        .unwrap();
    [b"quilt-proof-1".as_slice(), &[role], ctx, &key].concat()
}

async fn run() {
    let (ra, ua) = relay().await;
    let (rb, ub) = relay().await;
    assert_ne!(ua, ub);
    let (a, b) = tokio::join!(peer(ua.clone(), true), peer(ub.clone(), true));
    println!("Independent home relays {ua} and {ub}, IP paths disabled");
    let target = EndpointAddr::new(b.id()).with_relay_url(ub.clone());
    let (client, server) = tokio::join!(a.connect(target.clone(), ALPN), async {
        b.accept().await.unwrap().await
    });
    let (ca, cb) = (client.unwrap(), server.unwrap());
    assert_eq!(ca.remote_id(), b.id());
    assert_eq!(cb.remote_id(), a.id());
    println!("Cross-relay handshake succeeded, hybrid-only group");
    // Model independent pins with fresh local keys, not a PKI.
    let keys = [0, 1].map(|_| PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).unwrap());
    let pins = keys.each_ref().map(|k| k.public_key().as_der().unwrap());
    let ctx = blake3::hash(
        &[
            ALPN,
            a.id().as_bytes(),
            b.id().as_bytes(),
            pins[0].as_ref(),
            pins[1].as_ref(),
        ]
        .concat(),
    );
    let (mut tx, mut rx) = ca.open_bi().await.unwrap();
    tx.write_all(b"Q").await.unwrap();
    let (mut back, mut input) = cb.accept_bi().await.unwrap();
    let mut hello = [0];
    input.read_exact(&mut hello).await.unwrap();
    assert_eq!(hello, *b"Q");
    for (role, from, to, out, recv) in [
        (1u8, &cb, &ca, &mut back, &mut rx),
        (0, &ca, &cb, &mut tx, &mut input),
    ] {
        let mut sig = vec![0; ML_DSA_65_SIGNING.signature_len()];
        let len = keys[role as usize]
            .sign(&proof(from, role, ctx.as_bytes()), &mut sig)
            .unwrap();
        assert_eq!(len, 3309);
        out.write_all(&sig).await.unwrap();
        let mut wire = vec![0; len];
        recv.read_exact(&mut wire).await.unwrap();
        let pk = UnparsedPublicKey::new(&ML_DSA_65, pins[role as usize].as_ref());
        pk.verify(&proof(to, role, ctx.as_bytes()), &wire).unwrap();
        assert!(
            pk.verify(&proof(to, 1 - role, ctx.as_bytes()), &wire)
                .is_err()
        );
    }
    println!("Both ML-DSA-65 exporter proofs verified, reflected roles rejected");
    let limit = ca.max_datagram_size().unwrap();
    println!("DATAGRAM payload ceiling {limit}");
    let mut packet = vec![0u8; 1280];
    packet[0] = 0x60;
    packet[4..6].copy_from_slice(&1240u16.to_be_bytes());
    packet[6] = 59; // IPv6 No Next Header with test padding
    packet[7] = 64;
    packet[8..10].copy_from_slice(&[0xfd, 0x71]);
    packet[23] = 2;
    packet[24..26].copy_from_slice(&[0xfd, 0x71]);
    packet[39] = 3;
    for (i, v) in packet[40..].iter_mut().enumerate() {
        *v = i as u8;
    }
    if limit >= 1292 {
        let whole = [
            &1u64.to_be_bytes()[..],
            &1280u16.to_be_bytes(),
            &0u16.to_be_bytes(),
            &packet,
        ]
        .concat();
        ca.send_datagram_wait(whole.clone().into()).await.unwrap();
        assert_eq!(cb.read_datagram().await.unwrap().as_ref(), whole);
        println!("Delivered 1280 bytes plus header without splitting");
    }
    assert!(limit >= 652);
    // Force split even on large paths. This only tests a single synthetic packet.
    let stride = (limit.min(1100) - 12) / 8 * 8;
    let pieces = packet.len().div_ceil(stride);
    for (i, chunk) in packet.chunks(stride).enumerate().rev() {
        let frame = [
            &2u64.to_be_bytes()[..],
            &1280u16.to_be_bytes(),
            &((i * stride) as u16).to_be_bytes(),
            chunk,
        ]
        .concat();
        ca.send_datagram_wait(frame.into()).await.unwrap();
    }
    let mut buf = vec![0; packet.len()];
    let mut seen = vec![false; pieces];
    for _ in 0..pieces {
        let f = cb.read_datagram().await.unwrap();
        assert_eq!(f.get(..8), Some(2u64.to_be_bytes().as_slice()));
        assert_eq!(&f[8..10], &1280u16.to_be_bytes());
        let start = u16::from_be_bytes([f[10], f[11]]) as usize;
        assert!(start < 1280 && start.is_multiple_of(stride) && !seen[start / stride]);
        seen[start / stride] = true;
        buf[start..(start + stride).min(1280)].copy_from_slice(&f[12..]);
    }
    assert_eq!(buf, packet);
    println!("Reassembled 1280 bytes across {pieces} datagrams");
    let old = peer(ua, false).await;
    let (c, s) = tokio::join!(old.connect(target, ALPN), async {
        b.accept().await.unwrap().await
    });
    assert!(c.is_err() && s.is_err());
    let reason = format!("{:?}", s.unwrap_err());
    assert!(reason.contains("NoKxGroupsInCommon"), "{reason}");
    println!("Classical-only peer rejected: {reason}");
    ca.close(0u32.into(), b"done");
    tokio::join!(a.close(), b.close(), old.close());
    ra.shutdown().await.unwrap();
    rb.shutdown().await.unwrap();
}

#[tokio::main]
async fn main() {
    tokio::time::timeout(Duration::from_secs(30), run())
        .await
        .expect("probe timed out");
}
