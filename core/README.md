# Quilt Core

This experimental Rust CLI connects a client to one dedicated TCP application. It runs in the foreground. Each device picks its own Iroh home relay and manually pins the other device. The host decides which listener the client can reach. The client cannot supply a destination port.

## Try the local demo

Use Rust 1.95 with Cargo, CMake and a native C/C++ toolchain. From the repository root run

```sh
cd core
cargo build --locked
cargo run --locked --example demo
```

Open the printed loopback URL or curl it. You should see the Family album test response. Press Enter in the demo terminal and reload. The connection should fail. Press Enter again and try the **new** URL. Type `q` and press Enter to exit.

The demo launches the built `quilt` binary twice, creates temporary device keys, and runs a disposable HTTP application and two separate relay listeners on 127.0.0.1. Run the build command again after changing the CLI. The demo uses synthetic content and needs no external accounts. Both relay listeners accept unauthenticated connections on loopback.

## Choose how devices connect

Both `share` and `connect` default to `--network relay-only`. This disables direct UDP transports and QUIC address discovery. Set `--network auto` on **both** ends to let Iroh try a direct path and retain a relay path when available. If either peer is relay-only, the connection uses the relay. Automatic mode can expose local and public IP addresses during transport setup, before Quilt verifies the application-level proofs. Use it only when that disclosure is acceptable.

For HTTPS, automatic mode enables IPv4 and IPv6 and uses the relay's default QUIC address discovery port (UDP 7842). The HTTP test configuration binds UDP only to 127.0.0.1 and skips external discovery. Neither mode enables router port mapping or public identity lookup. The connector still binds the application to loopback. A new session still needs a reachable home relay and a reachable host relay.

Add `--report-paths` to either command to see lines like `session 1 relay`, `session 1 direct` and `session 1 closed`. Session numbers are process-local. `unknown` means the transport has no recognized selected path in that snapshot. Only admitted sessions produce path reports. Reports omit addresses, device pins and service IDs. A direct path might already be selected by the first report. A change of path does not create a new grant.

## Run the CLI separately

Use disposable data on trusted test machines. This profile exposes **everything on the specified loopback port**. Only use a dedicated service. A reverse proxy can accept requests for multiple applications, and a replacement process can take over the port. Keep app authentication enabled. Any local process that can reach the client's loopback listener can use the share.

1. Build the binary on each machine. Inside `core/`, run the following on each device using its own key path.

   ```sh
   mkdir -p "$HOME/.quilt-lab"
   KEY="$HOME/.quilt-lab/device.key"
   ./target/debug/quilt --identity "$KEY" init
   ./target/debug/quilt --identity "$KEY" id
   ```

   Exchange the printed public pins over a trusted channel and verify the entire values independently. Keep the raw key files private. One process can use a device key at a time. Keys are unencrypted on disk. On Unix the CLI rejects group or world permissions.

2. On the host, set `CLIENT_PIN` to the verified viewer pin and `HOST_RELAY` to your Iroh relay origin. For a dedicated test app listening on 127.0.0.1 port 3000, run

   ```sh
   ./target/debug/quilt --identity "$KEY" share \
     --relay "$HOST_RELAY" --to "$CLIENT_PIN" --dedicated-port 3000
   ```

   Send the value after `service` to the client along with the host relay origin. Keep this terminal open. Relay origins must use HTTPS, except for local experiments on `http://127.0.0.1:PORT`. Both peers need access to the host's relay.

3. On the client, set `HOST_PIN` to the verified host pin, `SERVICE` to the service ID, and `CLIENT_RELAY` and `HOST_RELAY` to the respective relay origins. Run

   ```sh
   ./target/debug/quilt --identity "$KEY" connect \
     --relay "$CLIENT_RELAY" --host-relay "$HOST_RELAY" \
     --from "$HOST_PIN" --service "$SERVICE" --listen 8080
   ```

   For an HTTP app, run `curl http://127.0.0.1:8080/` in a second terminal. Each local TCP connection triggers a fresh handshake. The listening message confirms the local bind only.

4. Type `pause` in the host terminal. After `paused`, try again. The request should fail. Type `resume` and restart the client using the new service ID. The previous ID stays invalid. Type `quit` or close host stdin to end the share. Ctrl-C ends either process. A new host process always starts with a fresh share ID.

## Verify changes

The [Lean share model](proofs/README.md) checks admission, pause and non-revival of retired local grants. Run `./proofs/check.sh` with Lean 4.35.0 to check the proofs and the fixture. The Rust suite compares runtime transitions against that fixture without requiring Lean.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -- --nocapture
```

The [integration test](tests/share.rs) exercises the CLI across independent local relay listeners, wrong pins, an unapproved client, simultaneous streams, live withdrawal, stale share IDs, half-close, a 256 KiB response and loss of host stdin. Rejected connections produce expected messages on stderr.

See the [wire profile](../docs/core-profile.md) for the trust model and limitations. This is a local research milestone. Separate physical networks, independent relay operators, independent implementations, platform key storage and production security remain unverified.


## Live checks

Ordinary tests start no external relay connections. The ignored live test uses temporary device keys and a synthetic HTTP exchange. Run it explicitly from `core/` using two trusted HTTPS relay origins. The following example uses two regional relays from Iroh 1.4.1’s [default configuration](https://docs.rs/iroh/1.4.1/src/iroh/defaults.rs.html). Both are operated by n0. See [Iroh’s privacy notes](https://docs.iroh.computer/deployment/security-privacy).

```sh
export QUILT_TEST_HOME=https://use1-1.relay.n0.iroh.link.
export QUILT_TEST_AWAY=https://usw1-1.relay.n0.iroh.link.
QUILT_TEST_AUTO=0 cargo test --locked --test share live_https_relays -- --ignored --nocapture
QUILT_TEST_AUTO=1 cargo test --locked --test share live_https_relays -- --ignored --nocapture
```

The first run requires a selected relay path. The second enables UDP, requires a selected direct path, and can fail on restrictive networks even when relay service works. Both transfer more data on the selected path and check live pause and denial. The local suite also stops both fixture relays after direct selection and verifies data transfer and withdrawal.

On 13 December 2026 both live checks passed with two processes on one Mac. The direct leg could stay on that machine. The relay-only case contacted real HTTPS relays, with the viewer dialing the host’s relay. This is separate from a two-device NAT traversal test.

For the next field test, follow the manual instructions above on different networks. Use disposable pins and a dedicated synthetic backend that streams data. Record only the path transitions, elapsed times, byte counts, and pass or fail. Check a relay-only peer first, then enable automatic mode on both ends. Repeat with UDP blocked, switch the viewer between Wi-Fi and a hotspot, and pause while data is flowing. Verify backend closure, client closure and denial of a fresh open with the old ID. During a complete partition measure each side separately. A local pause acknowledgement confirms only the host-side withdrawal.
