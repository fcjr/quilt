mod identity;
mod network;
mod protocol;
mod share;
use share::Share;

use std::{
    io::{BufRead, IsTerminal},
    net::Ipv4Addr,
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use iroh::{Endpoint, EndpointAddr, RelayUrl, endpoint::Connection};
use network::{Network, relay_url};
use tokio::{
    io::{copy_bidirectional, join},
    net::{TcpListener, TcpStream},
    sync::mpsc,
    task::JoinSet,
    time::timeout,
};

use identity::{Device, Pin};
use protocol::{ALPN, Channel, Service};

const DEADLINE: Duration = Duration::from_secs(10);
const LIMIT: usize = 32;

#[derive(Parser)]
#[command(
    name = "quilt",
    about = "Experimental single-service connector for trusted test devices"
)]
struct Args {
    /// Path to a private device key file
    #[arg(long)]
    identity: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a device and print its public pin
    Init,
    /// Show the existing public pin
    Id,
    /// Expose one entire dedicated loopback TCP listener to one pinned device
    Share {
        #[command(flatten)]
        network: Network,
        #[arg(long)]
        to: Pin,
        /// All applications on 127.0.0.1:PORT become reachable. Never use a shared proxy.
        #[arg(long, value_parser = clap::value_parser!(u16).range(1..))]
        dedicated_port: u16,
    },
    /// Bind a local loopback listener for a pinned service
    Connect {
        #[command(flatten)]
        network: Network,
        #[arg(long, value_parser = relay_url)]
        host_relay: RelayUrl,
        #[arg(long)]
        from: Pin,
        #[arg(long, value_parser = service_id)]
        service: Service,
        /// Local port on 127.0.0.1 (zero selects an unused port)
        #[arg(long, default_value_t = 0)]
        listen: u16,
    },
}

fn service_id(s: &str) -> Result<Service> {
    let mut id = [0; 32];
    hex::decode_to_slice(s, &mut id)?;
    Ok(id)
}

type Sessions = JoinSet<Result<()>>;
fn report(result: Option<Result<Result<()>, tokio::task::JoinError>>) {
    match result {
        Some(Ok(Err(err))) => eprintln!("connection closed: {err}"),
        Some(Err(err)) => eprintln!("session stopped: {err}"),
        _ => {}
    }
}

async fn forward(
    conn: Connection,
    channel: Channel,
    mut tcp: TcpStream,
    report_paths: bool,
    withdrawn: impl Future<Output = ()>,
) -> Result<()> {
    let mut stream = join(channel.rx, channel.tx);
    tokio::select! {
        biased;
        _ = withdrawn => {
            // A QUIC connection close can be lost with a failed relay. Reset both
            // stream directions over the active path before retiring the connection.
            drop(tcp);
            let (mut rx, mut tx) = stream.into_inner();
            let _ = tx.reset(1u32.into());
            let _ = rx.stop(1u32.into());
            let _ = timeout(Duration::from_secs(1),conn.closed()).await;
            return Ok(());
        }
        _ = network::observe(&conn), if report_paths => return Ok(()),
        result = copy_bidirectional(&mut tcp, &mut stream) => { result?; }
        _ = conn.closed() => return Ok(()),
    }
    // Do not drop the last connection handle while the final bytes are in flight.
    let (_, tx) = stream.into_inner();
    timeout(DEADLINE, tx.stopped()).await??;
    Ok(())
}

fn commands() -> mpsc::Receiver<String> {
    // A blocking terminal read must not hold up runtime shutdown on Ctrl-C.
    let (send, recv) = mpsc::channel(8);
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if send.blocking_send(line).is_err() {
                break;
            }
        }
    });
    recv
}

fn start_share() -> Result<Share> {
    let service = identity::random()?;
    let share = Share::start(service);
    println!("service {}", hex::encode(service));
    Ok(share)
}

async fn share(
    ep: &Endpoint,
    me: Arc<Device>,
    peer: Pin,
    port: u16,
    report_paths: bool,
) -> Result<()> {
    let mut sessions = Sessions::new();
    let mut input = commands();
    let mut active = start_share()?;
    if std::io::stdin().is_terminal() {
        eprintln!(
            "Sharing all of 127.0.0.1:{port}. Type pause, resume or quit. EOF stops sharing."
        );
    }
    loop {
        tokio::select! {
            biased;
            _ = tokio::signal::ctrl_c() => break,
            command = input.recv() => match command.as_deref().map(str::trim) {
                None | Some("quit") => break,
                Some("pause") => {
                    active.pause(&mut sessions).await;
                    println!("paused");
                }
                Some("resume") => {
                    let service = identity::random()?;
                    if active.resume(service) {
                        println!("service {}", hex::encode(service));
                    } else {
                        eprintln!("already sharing");
                    }
                }
                _ => eprintln!("expected pause, resume (while paused) or quit"),
            },
            result = sessions.join_next(), if !sessions.is_empty() => report(result),
            incoming = ep.accept() => {
                let incoming = incoming.context("endpoint closed")?;
                let Some(mut grant) = active.admit(sessions.len()) else {
                    incoming.refuse();
                    continue;
                };
                let device = me.clone();
                sessions.spawn(async move {
                    let service = grant.service;
                    let handshake = timeout(DEADLINE, async {
                        let conn = incoming.await?;
                        let mut stream = protocol::host(&conn, &device, peer, service).await?;
                        let backend = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
                        stream.accept().await?;
                        anyhow::Ok((conn, stream, backend))
                    });
                    let (conn, stream, backend) = tokio::select! {
                        biased;
                        _ = grant.withdrawn() => return Ok(()),
                        result = handshake => result??,
                    };
                    forward(conn, stream, backend, report_paths, grant.withdrawn()).await
                });
            }
        }
    }
    active.pause(&mut sessions).await;
    Ok(())
}

async fn connect(
    ep: &Endpoint,
    me: Arc<Device>,
    peer: Pin,
    relay: RelayUrl,
    service: Service,
    port: u16,
    report_paths: bool,
) -> Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!("listening {}", listener.local_addr()?);
    let target = EndpointAddr::new(peer.endpoint).with_relay_url(relay);
    let mut sessions = Sessions::new();
    loop {
        tokio::select! {
            biased;
            _ = tokio::signal::ctrl_c() => break,
            result = sessions.join_next(), if !sessions.is_empty() => report(result),
            incoming = listener.accept(), if sessions.len() < LIMIT => {
                let (tcp, _) = incoming?;
                let (ep, device, target) = (ep.clone(), me.clone(), target.clone());
                sessions.spawn(async move {
                    let (conn, stream) = timeout(DEADLINE, async {
                        let conn = ep.connect(target, ALPN).await?;
                        let stream = protocol::client(&conn, &device, peer, service).await?;
                        anyhow::Ok((conn, stream))
                    }).await??;
                    forward(conn, stream, tcp, report_paths, std::future::pending()).await
                });
            }
        }
    }
    sessions.shutdown().await;
    Ok(())
}

#[tokio::main(worker_threads = 2)]
async fn main() -> Result<()> {
    let Args { identity, command } = Args::parse();
    let (network, peer) = match &command {
        Command::Init => {
            println!("{}", Device::init(&identity)?);
            return Ok(());
        }
        Command::Id => {
            println!("{}", Device::read(&identity, false)?.pin());
            return Ok(());
        }
        Command::Share { network, to, .. } => (network, to),
        Command::Connect { network, from, .. } => (network, from),
    };
    let me = Arc::new(Device::read(&identity, true)?);
    ensure!(
        me.pin().endpoint != peer.endpoint,
        "choose a different device"
    );
    let ep = network
        .endpoint(&me, matches!(command, Command::Share { .. }))
        .await?;
    let report_paths = network.report_paths;
    let result = match command {
        Command::Share {
            to, dedicated_port, ..
        } => share(&ep, me, to, dedicated_port, report_paths).await,
        Command::Connect {
            from,
            host_relay,
            service,
            listen,
            ..
        } => connect(&ep, me, from, host_relay, service, listen, report_paths).await,
        _ => unreachable!(),
    };
    ep.close().await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_origins_only() {
        assert!(relay_url("http://127.0.0.1:8000").is_ok());
        assert!(relay_url("https://relay.example.org").is_ok());
        for bad in [
            "http://relay.example.org",
            "https://user@example.com",
            "https://relay.example.org/extra",
            "file:///tmp",
        ] {
            assert!(relay_url(bad).is_err());
        }
    }
}
