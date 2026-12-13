//! Exercise the installed CLI surface, with no external network, credentials or public ports.
use anyhow::{Context, Result, ensure};
use std::{
    net::{Ipv4Addr, SocketAddr},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

#[path = "../examples/support/mod.rs"]
mod support;
use support::{Process, WAIT, pin, relay};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_quilt")
}

async fn closed(tcp: &mut TcpStream) -> Result<()> {
    match timeout(WAIT, tcp.read(&mut [0; 1])).await? {
        Ok(0) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::ConnectionReset => Ok(()),
        other => anyhow::bail!("expected EOF/reset, got {other:?}"),
    }
}

async fn denied(addr: SocketAddr, backend: &TcpListener) -> Result<()> {
    let mut tcp = TcpStream::connect(addr).await?;
    tcp.write_all(b"must not arrive").await?;
    closed(&mut tcp).await?;
    ensure!(
        timeout(Duration::from_millis(100), backend.accept())
            .await
            .is_err(),
        "unexpected backend dial"
    );
    Ok(())
}

async fn open(addr: SocketAddr, backend: &TcpListener) -> Result<(TcpStream, TcpStream)> {
    let mut tcp = TcpStream::connect(addr).await?;
    tcp.write_all(b"GET /album HTTP/1.0\r\n\r\n").await?;
    let (mut app, _) = timeout(WAIT, backend.accept())
        .await
        .context("backend not reached")??;
    let mut request = [0; 23];
    app.read_exact(&mut request).await?;
    assert_eq!(&request, b"GET /album HTTP/1.0\r\n\r\n");
    app.write_all(b"HTTP/1.0 200 OK\r\n\r\nphotos").await?;
    let mut response = [0; 25];
    tcp.read_exact(&mut response).await?;
    assert_eq!(&response, b"HTTP/1.0 200 OK\r\n\r\nphotos");
    Ok((tcp, app))
}

async fn scenario() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let [a, b, c] = ["host", "client", "other"].map(|name| dir.path().join(name));
    let host = pin(&a).await?;
    let client = pin(&b).await?;
    let stranger = pin(&c).await?;
    let (ra, home) = relay().await?;
    let (rb, away) = relay().await?;
    assert_ne!(home, away);
    let backend = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = backend.local_addr()?.port().to_string();
    let mut owner = Process::spawn(
        &a,
        &[
            "share",
            "--relay",
            &home,
            "--to",
            &client,
            "--dedicated-port",
            &port,
        ],
    )?;
    let id = owner
        .line()
        .await?
        .strip_prefix("service ")
        .context("expected service")?
        .to_string();
    println!("Independent home relays {home} and {away}");
    let (mut unapproved, addr) = Process::connect(&c, &away, &home, &host, &id).await?;
    denied(addr, &backend).await?;
    unapproved.child.kill().await?;
    // Keep the right routing endpoint but substitute the wrong signing key.
    let wrong = format!(
        "{}.{}",
        host.rsplit_once('.').unwrap().0,
        stranger.rsplit_once('.').unwrap().1
    );
    let (mut mistaken, addr) = Process::connect(&b, &away, &home, &wrong, &id).await?;
    denied(addr, &backend).await?;
    mistaken.child.kill().await?;
    println!("Unapproved client and wrong host pin denied before backend dial");

    let (mut recipient, addr) = Process::connect(&b, &away, &home, &host, &id).await?;
    let (mut tcp, mut app) = open(addr, &backend).await?;
    let (mut tcp2, mut app2) = open(addr, &backend).await?;
    println!("Two concurrent HTTP conversations crossed the independent relays");
    owner.command("pause\n").await?;
    assert_eq!(
        owner.line().await.context("no pause acknowledgement")?,
        "paused"
    );
    for stream in [&mut app, &mut app2, &mut tcp, &mut tcp2] {
        closed(stream)
            .await
            .context("live withdrawal did not close stream")?;
    }
    denied(addr, &backend).await?;
    owner.command("resume\n").await?;
    let fresh = owner
        .line()
        .await?
        .strip_prefix("service ")
        .context("new service")?
        .to_string();
    assert_ne!(fresh, id);
    denied(addr, &backend).await?;
    recipient.child.kill().await?;
    println!("Pause closed both streams and resume rejected the previous service ID");

    let (mut renewed, addr) = Process::connect(&b, &away, &home, &host, &fresh).await?;
    let (mut tcp, mut app) = open(addr, &backend).await?;
    // The request side can finish before a final response larger than a stream buffer.
    tcp.shutdown().await?;
    closed(&mut app).await?;
    let body = vec![42u8; 256 * 1024];
    let mut received = Vec::new();
    tokio::try_join!(
        async {
            app.write_all(&body).await?;
            app.shutdown().await
        },
        tcp.read_to_end(&mut received)
    )?;
    assert_eq!(received, body);
    // Losing the owner terminal withdraws the live service too.
    let (mut last, mut backend_side) = open(addr, &backend).await?;
    drop(owner.child.stdin.take());
    closed(&mut backend_side).await?;
    closed(&mut last).await?;
    assert!(owner.child.wait().await?.success());
    renewed.child.kill().await?;
    ra.shutdown().await?;
    rb.shutdown().await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cross_relay_share() -> Result<()> {
    timeout(Duration::from_secs(45), scenario()).await?
}

/// Both ends must tolerate a relay-only peer. Report the selected path rather
/// than merely the availability of UDP. A pause must also end a promoted stream.
async fn exercise_paths(
    home: &str,
    away: &str,
    host_auto: bool,
    client_auto: bool,
    expect: &str,
    shutdown: Option<[iroh_relay::server::Server; 2]>,
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let a = dir.path().join("host");
    let b = dir.path().join("client");
    let host = pin(&a).await?;
    let client = pin(&b).await?;
    let backend = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = backend.local_addr()?.port().to_string();
    let mut share = vec![
        "share",
        "--relay",
        home,
        "--to",
        &client,
        "--dedicated-port",
        &port,
    ];
    if host_auto {
        share.extend(["--network", "auto"]);
    }
    let mut owner = Process::spawn(&a, &share)?;
    let offer = owner.line().await?;
    let id = offer
        .strip_prefix("service ")
        .context("missing service ID")?;
    let mut args = vec![
        "connect",
        "--relay",
        away,
        "--host-relay",
        home,
        "--from",
        &host,
        "--service",
        id,
        "--report-paths",
    ];
    if client_auto {
        args.extend(["--network", "auto"]);
    }
    let mut viewer = Process::spawn(&b, &args)?;
    let address = viewer
        .line()
        .await?
        .strip_prefix("listening ")
        .context("missing listener")?
        .parse()?;
    let (mut tcp, mut app) = open(address, &backend).await?;
    loop {
        let event = viewer.line().await?;
        println!("viewer {event}");
        let path = event
            .strip_prefix("session 1 ")
            .context("unexpected event format")?;
        if path == expect {
            break;
        }
        ensure!(
            path == "unknown" || (expect == "direct" && path == "relay"),
            "unexpected path {path}"
        );
    }
    let offline = shutdown.is_some();
    if let Some([a, b]) = shutdown {
        tokio::try_join!(a.shutdown(), b.shutdown())?;
        println!("Both local relay listeners stopped");
    }
    // Exercise application bytes after selection, then revoke the open session.
    tcp.write_all(b"still open").await?;
    let mut bytes = [0; 10];
    timeout(WAIT, app.read_exact(&mut bytes))
        .await
        .context("application bytes after path selection")??;
    assert_eq!(&bytes, b"still open");
    owner.command("pause\n").await?;
    assert_eq!(
        owner.line().await.context("no pause acknowledgement")?,
        "paused"
    );
    closed(&mut app).await.context("backend did not close")?;
    closed(&mut tcp)
        .await
        .context("viewer socket did not close")?;
    loop {
        let event = viewer.line().await.context("no terminal path event")?;
        if event == "session 1 closed" {
            break;
        }
        ensure!(
            event == "session 1 unknown" || (expect == "direct" && event == "session 1 relay"),
            "unexpected event {event}"
        );
    }
    if !offline {
        denied(address, &backend).await?;
    }
    owner.command("quit\n").await?;
    ensure!(owner.child.wait().await?.success(), "host failed to stop");
    viewer.child.kill().await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn selected_paths_and_withdrawal() -> Result<()> {
    let (ra, home) = relay().await?;
    let (rb, away) = relay().await?;
    for (host, client, expected) in [
        (false, false, "relay"),
        (true, false, "relay"),
        (false, true, "relay"),
        (true, true, "direct"),
    ] {
        println!("host auto={host}, client auto={client}");
        timeout(
            Duration::from_secs(25),
            exercise_paths(&home, &away, host, client, expected, None),
        )
        .await??;
    }
    timeout(
        Duration::from_secs(25),
        exercise_paths(&home, &away, true, true, "direct", Some([ra, rb])),
    )
    .await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires two HTTPS relays and sends disposable traffic over the Internet"]
async fn live_https_relays() -> Result<()> {
    let home = std::env::var("QUILT_TEST_HOME")?;
    let away = std::env::var("QUILT_TEST_AWAY")?;
    ensure!(
        home.starts_with("https://") && away.starts_with("https://") && home != away,
        "choose different HTTPS home relays"
    );
    let auto = std::env::var("QUILT_TEST_AUTO").as_deref() == Ok("1");
    timeout(
        Duration::from_secs(45),
        exercise_paths(
            &home,
            &away,
            auto,
            auto,
            if auto { "direct" } else { "relay" },
            None,
        ),
    )
    .await??;
    Ok(())
}
