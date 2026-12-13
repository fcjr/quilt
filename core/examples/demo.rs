//! Local demonstration. Two isolated relay listeners and a disposable sample HTTP server.
mod support;
use anyhow::{Context, Result, ensure};
use std::{net::Ipv4Addr, path::PathBuf};
use support::{Process, pin, relay};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

fn binary() -> PathBuf {
    let mut path = std::env::current_exe().expect("path to demo");
    path.pop();
    path.pop();
    path.join(format!("quilt{}", std::env::consts::EXE_SUFFIX))
}

async fn photos(listener: TcpListener) -> Result<()> {
    loop {
        let (mut stream, _) = listener.accept().await?;
        tokio::spawn(async move {
            let mut request = [0; 4096];
            if let Ok(Ok(1..)) =
                tokio::time::timeout(support::WAIT, stream.read(&mut request)).await
            {
                let _ = stream.write_all(b"HTTP/1.0 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nQuilt | Family album\nYour request reached the demo app through Quilt.\n").await;
            }
        });
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    ensure!(binary().exists(), "run cargo build --locked first");
    let dir = tempfile::tempdir()?;
    let a = dir.path().join("album.key");
    let b = dir.path().join("viewer.key");
    let owner_pin = pin(&a).await?;
    let viewer_pin = pin(&b).await?;
    let (ra, home) = relay().await?;
    let (rb, away) = relay().await?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = listener.local_addr()?.port().to_string();
    tokio::spawn(photos(listener));
    let mut owner = Process::spawn(
        &a,
        &[
            "share",
            "--relay",
            &home,
            "--to",
            &viewer_pin,
            "--dedicated-port",
            &port,
        ],
    )?;
    println!("Album relay {home}\nViewer relay {away}");
    loop {
        let line = owner.line().await?;
        let id = line.strip_prefix("service ").context("expected service")?;
        let (mut viewer, addr) = Process::connect(&b, &away, &home, &owner_pin, id).await?;
        println!("Open http://{addr}/ or run curl http://{addr}/");
        println!("Press Enter to pause sharing, or q then Enter to quit.");
        if quit()? {
            viewer.child.kill().await?;
            break;
        }
        owner.command("pause\n").await?;
        ensure!(
            owner.line().await? == "paused",
            "pause was not acknowledged"
        );
        println!("Paused. Try reloading. Press Enter for a new share or q then Enter to quit.");
        let stop = quit()?;
        viewer.child.kill().await?;
        if stop {
            break;
        }
        owner.command("resume\n").await?;
    }
    owner.command("quit\n").await?;
    owner.child.wait().await?;
    ra.shutdown().await?;
    rb.shutdown().await?;
    Ok(())
}

fn quit() -> Result<bool> {
    let mut line = String::new();
    Ok(std::io::stdin().read_line(&mut line)? == 0 || line.trim() == "q")
}
