use crate::{DEADLINE, identity::Device, protocol::ALPN};
use anyhow::{Context, Result, ensure};
use clap::{Args, ValueEnum};
use futures_util::StreamExt;
use iroh::{
    Endpoint, RelayConfig, RelayMode, RelayUrl,
    endpoint::{Connection, NetReportConfig, PathList, PortmapperConfig, presets},
};
use rustls::crypto::aws_lc_rs::{default_provider, kx_group};
use std::{
    io::Write,
    net::Ipv4Addr,
    sync::atomic::{AtomicU64, Ordering},
};
use tokio::time::timeout;

#[derive(Args)]
pub struct Network {
    /// Home relay origin. HTTP is restricted to the loopback test setup.
    #[arg(long, value_parser = relay_url)]
    relay: RelayUrl,
    /// Auto enables UDP hole punching and may disclose local and public IPs to peers.
    #[arg(long = "network", value_enum, default_value_t)]
    mode: Mode,
    /// Report selected paths for authenticated sessions on stdout.
    #[arg(long)]
    pub report_paths: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
enum Mode {
    #[default]
    RelayOnly,
    Auto,
}

impl Mode {
    fn relay_config(self, relay: RelayUrl) -> RelayConfig {
        match self {
            Self::Auto if relay.scheme() == "https" => RelayConfig::from(relay),
            _ => RelayConfig::new(relay, None),
        }
    }
}

pub fn relay_url(s: &str) -> Result<RelayUrl> {
    let url: RelayUrl = s.parse()?;
    ensure!(
        url.scheme() == "https" || (url.scheme() == "http" && url.host_str() == Some("127.0.0.1")),
        "use HTTPS (HTTP permitted only for 127.0.0.1 test relays)"
    );
    ensure!(
        url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && url.path() == "/",
        "specify a relay origin without credentials or path"
    );
    Ok(url)
}

impl Network {
    pub async fn endpoint(&self, device: &Device, serving: bool) -> Result<Endpoint> {
        let mut provider = default_provider();
        provider.kx_groups = vec![kx_group::X25519MLKEM768];
        let builder = Endpoint::builder(presets::Empty)
            .secret_key(device.routing.clone())
            .crypto_provider(provider.into())
            .max_tls_tickets(0)
            .clear_address_lookup()
            .portmapper_config(PortmapperConfig::Disabled)
            .net_report_config({
                let mut config = NetReportConfig::minimal();
                // Without UDP, Iroh needs the relay probe to choose a home relay.
                config.https_probes = true;
                config
            })
            .relay_mode(RelayMode::Custom(
                self.mode.relay_config(self.relay.clone()).into(),
            ));
        let mut builder = match self.mode {
            Mode::RelayOnly => builder.clear_ip_transports(),
            // The fixture must never open a UDP listener on a LAN interface.
            Mode::Auto if self.relay.scheme() == "http" => builder
                .clear_ip_transports()
                .bind_addr((Ipv4Addr::LOCALHOST, 0))?,
            Mode::Auto => builder,
        };
        if serving {
            builder = builder.alpns(vec![ALPN.to_vec()]);
        }
        let ep = builder.bind().await?;
        timeout(DEADLINE, ep.online())
            .await
            .context("home relay unavailable")?;
        Ok(ep)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PathState {
    Starting,
    Unknown,
    Relay,
    Direct,
    Closed,
}

impl PathState {
    fn selected(paths: &PathList<'_>) -> Self {
        match paths.iter().find(|p| p.is_selected()) {
            Some(p) if p.is_ip() => Self::Direct,
            Some(p) if p.is_relay() => Self::Relay,
            _ => Self::Unknown,
        }
    }

    fn transition(&mut self, next: Self) -> bool {
        if *self == Self::Closed || *self == next || next == Self::Starting {
            return false;
        }
        *self = next;
        true
    }
}

struct Reporter {
    session: u64,
    state: PathState,
}

impl Reporter {
    fn update(&mut self, next: PathState) {
        if self.state.transition(next) {
            let label = match next {
                PathState::Starting => unreachable!(),
                PathState::Unknown => "unknown",
                PathState::Relay => "relay",
                PathState::Direct => "direct",
                PathState::Closed => "closed",
            };
            let _ = writeln!(std::io::stdout(), "session {} {label}", self.session);
        }
    }
}

impl Drop for Reporter {
    fn drop(&mut self) {
        self.update(PathState::Closed);
    }
}

/// Owned by the forwarding task, so cancellation also ends reporting.
/// Only path categories cross the CLI boundary. Never emit either address.
pub async fn observe(conn: &Connection) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut reporter = Reporter {
        session: NEXT.fetch_add(1, Ordering::Relaxed),
        state: PathState::Starting,
    };
    let mut paths = conn.paths_stream();
    while let Some(paths) = paths.next().await {
        reporter.update(PathState::selected(&paths));
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_changes_are_deduplicated_and_close_is_terminal() {
        use PathState::*;
        let mut current = Starting;
        for (next, changed) in [
            (Unknown, true),
            (Relay, true),
            (Direct, true),
            (Direct, false),
            (Relay, true),
            (Unknown, true),
            (Direct, true),
            (Closed, true),
            (Closed, false),
            (Relay, false),
        ] {
            assert_eq!(current.transition(next), changed);
        }
        assert_eq!(current, Closed);
    }

    #[test]
    fn default_disables_both_udp_and_address_discovery() {
        let relay = relay_url("https://relay.example.org").unwrap();
        let policy = Mode::default();
        assert_eq!(policy, Mode::RelayOnly);
        assert!(policy.relay_config(relay.clone()).quic.is_none());
        assert!(Mode::Auto.relay_config(relay).quic.is_some());
    }
}
