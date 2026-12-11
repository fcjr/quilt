# Quilt loopback probe

This standalone experiment accompanies the [next-draft proposals](../../docs/protocol-decisions.md). Run these commands here with Rust 1.95 and a native build toolchain for AWS-LC. Cargo downloads dependencies on the first run.

```sh
cargo run --locked
cargo test --locked -- --nocapture
cargo clippy --locked --all-targets -- -D warnings
```

The executable creates two ephemeral HTTP relay listeners on IPv4 loopback, each with open admission for local testing. The Iroh peer transport inside them is encrypted. The endpoints have separate home maps and no direct IP transports. The caller learns only its peer's routing ID and home relay URL for transport. The program checks the remote IDs, binds independent ML-DSA-65 proofs to the exporter, checks reflected roles, transfers a synthetic packet and requires a connection with a classical-only client to fail for lack of a shared group. An outer timeout bounds the run. No TUN, external accounts, persistent secrets or public listeners are required.

The negotiated datagram budget varies. When it is at least 1,292 bytes, the probe sends the whole 1,280-byte packet with the header. It also forces a two-piece transfer. This is a lossless loopback check with one known packet. It does not implement a safe general reassembler, certificates, authorization on the transport or relay admission controls. The two peers have preconfigured test trust within a single process. Do not use this executable as a daemon.

The original tests exercise an authorization model and a deterministic, offline BEP 44 fixture. All fixture secrets and nonces are public constants. Never reuse them in a real protocol. The locator test measures the bencoded value, excluding the rest of the DHT RPC. The expected BLAKE3 digest is recorded in the proposal.

## Community proof model

Run `cargo test --locked --test community -- --nocapture` here. See the [community profile](../../docs/community-spaces.md) for the threat model and outstanding production gates.

A synthetic roster contains one million entries. One hundred thousand active devices get hashed membership leaves with real ML-DSA-65 signatures on batches. The test checks every inclusion proof, caches verified membership, removes ten thousand people and compares informed and disconnected verifiers. Smaller tests cover role demotion, identity changes, malformed proofs, session-bound signatures and renewals. The roster tests model Coaches managing Players. They check management scope, self-promotion, cross-Space edits, inactive members and loss of management rights. A signed player proof exercises admission and withdrawal without changing the game host’s rule. The renewal test checks average request volume mathematically.

The [revocation fixture](tests/community/revocations.rs) signs batches of up to 512 credential IDs. The larger test revokes 10,000 active credentials with 20 batches and checks a disconnected host at the 24-hour boundary. Smaller tests cover overlap during renewal, delayed delivery, duplicate and conflicting sequences, an incorrect Space, malformed updates and an untrusted signing key. They use a single issuer generation, a trusted starting state and fixed-width test bytes. Simulated restart copies the in-memory cache. They do not implement a persistent store or encrypted distribution. Issuer consensus, notifications, actual network sessions, catalog availability and clock synchronization are outside this model.
