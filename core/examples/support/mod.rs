use anyhow::{Context, Result, ensure};
use iroh_relay::server::{RelayConfig, Server, ServerConfig};
use std::{
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdout, Command},
    time::timeout,
};

pub const WAIT: Duration = Duration::from_secs(6);

pub async fn relay() -> Result<(Server, String)> {
    let mut config = ServerConfig::default();
    config.relay = Some(RelayConfig::new((Ipv4Addr::LOCALHOST, 0)));
    let server = Server::spawn(config).await?;
    let url = format!(
        "http://{}",
        server.http_addr().context("relay did not bind")?
    );
    Ok((server, url))
}

fn quilt(key: &Path) -> Command {
    let mut cmd = Command::new(super::binary());
    cmd.arg("--identity").arg(key).kill_on_drop(true);
    cmd
}

pub async fn pin(key: &Path) -> Result<String> {
    let out = quilt(key).arg("init").output().await?;
    ensure!(
        out.status.success(),
        "init: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let again = quilt(key).arg("id").output().await?;
    assert_eq!(again.stdout, out.stdout);
    Ok(String::from_utf8(out.stdout)?.trim().to_string())
}

pub struct Process {
    pub child: Child,
    lines: Lines<BufReader<ChildStdout>>,
}

impl Process {
    pub fn spawn(key: &Path, args: &[&str]) -> Result<Self> {
        let mut child = quilt(key)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        Ok(Self { child, lines })
    }

    pub async fn line(&mut self) -> Result<String> {
        timeout(Duration::from_secs(12), self.lines.next_line())
            .await
            .context("timed out waiting for CLI output")??
            .context("process exited unexpectedly")
    }

    pub async fn command(&mut self, line: &str) -> Result<()> {
        self.child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(line.as_bytes())
            .await?;
        Ok(())
    }

    pub async fn connect(
        key: &Path,
        relay: &str,
        host_relay: &str,
        from: &str,
        service: &str,
    ) -> Result<(Self, SocketAddr)> {
        let mut p = Self::spawn(
            key,
            &[
                "connect",
                "--relay",
                relay,
                "--host-relay",
                host_relay,
                "--from",
                from,
                "--service",
                service,
            ],
        )?;
        let addr: SocketAddr = p
            .line()
            .await?
            .strip_prefix("listening ")
            .context("listener")?
            .parse()?;
        assert_eq!(addr.ip(), Ipv4Addr::LOCALHOST);
        Ok((p, addr))
    }
}
