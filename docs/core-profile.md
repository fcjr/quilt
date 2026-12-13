# Quilt Core experimental personal-share profile

This profile records the behavior of [the Rust CLI](../core/) for the first milestone of the [next-draft proposal](protocol-decisions.md#8-how-to-revise-the-repository). It has a separate ALPN and does not change the published v0.1 spec or Lexicons.

## Scope and trust

A share is one active host process, one approved client device, a fresh random 32-byte service ID and one configured IPv4 loopback TCP port. The grant lives only in the host process. The service ID selects the current share. Admission also requires the configured device proofs. A fresh share has a new ID even if the backend is unchanged.

Each device stores the eight bytes `QUILT01\0` followed by independent 32-byte Iroh secret and ML-DSA-65 seed values. Public pins use `q1.<endpoint>.<digest>` with the canonical Iroh endpoint ID and lowercase BLAKE3-256 hex digest of the ML-DSA-65 DER SubjectPublicKeyInfo. Verify both pins out of band. There is no root hierarchy, recovery, signed rotation or account binding in this profile. Changing a key requires pairing again.

## Connection

The initiating client knows the host relay origin and endpoint ID. Both sides use an explicit single-entry home relay map. The caller can dial the host's relay without adopting its home map. Relay-only mode is the default and clears IP transports. Both sides may opt into automatic mode for direct UDP and Iroh path selection. On HTTPS relays it enables QUIC address discovery. An HTTP loopback test relay confines direct binding to loopback. IP address disclosure can precede proof verification in automatic mode. Public address lookup, gateway port mapping, optional captive portal checks and client TLS ticket caching are disabled. The relay availability probe remains enabled so a relay-only endpoint can select its home relay. The CLI configures the peer TLS provider with only X25519MLKEM768 and uses ALPN `/quilt/lab/share/1`. It waits for connection establishment and uses one client-initiated bidirectional stream at index zero per TCP connection. It does not use early data.

Every handshake frame begins with a big-endian u32 length including the one-byte type and excluding the four-byte length, followed by the type and body. Fields are concatenated without separators. Both peers reject any unexpected type or length before allocating a body. Public keys use the local algorithm's DER length. Signatures are 3,309 bytes.

| Type | Direction | Body |
| --- | --- | --- |
| 1 | Client to host | Random 32-byte nonce, service ID |
| 2 | Host to client | Random 32-byte nonce, host public key, host proof |
| 3 | Client to host | Client public key, client proof |
| 4 | Host to client | Empty body, sent after authentication and backend dial |

Begin the transcript with ALPN bytes, client endpoint bytes, client digest, host endpoint bytes, host digest and the complete type 1 frame. Each endpoint and digest uses 32 raw bytes. Append the type 2 frame up to the signature, retaining the full length in its header. Hash this prefix with BLAKE3-256 for the host proof. Append the host signature followed by the type 3 frame up to its signature, again retaining the full header, and hash that transcript for the client proof.

Each signature covers ASCII `quilt-lab-proof-1`, the single frame type byte, the respective transcript digest and 32 bytes from the connection's [TLS exporter](https://www.rfc-editor.org/rfc/rfc8446#section-7.5) using label `EXPORTER-Quilt-lab-share-1` and that digest as context. Each side checks the remote Iroh ID, pinned signing key digest and signature. The client verifies the host before sending its public key and proof. The host checks the active service ID before signing. After type 4 the same stream carries opaque application bytes in both directions. There is no reverse open operation or peer-selected backend.

## Lifecycle and boundaries

Each process tracks at most 32 concurrent session tasks. A ten-second deadline covers connection establishment and authorization. Excess incoming host connections are refused. Each session subscribes to the lifetime of one active grant. Pausing drops the grant, blocks admission and cancels pending handshakes. Forwarding tasks drop their backend socket, reset the send stream and stop the receive stream. They retain the connection for up to one second for the reset to propagate. The host waits up to two seconds for concurrent draining before aborting and joining remaining tasks. Only then does it acknowledge local withdrawal. The host drops its backend sockets. Already delivered bytes and completed app actions cannot be recalled. The acknowledgement does not guarantee that a disconnected client has observed the close.

The connector trusts the entire backend TCP listener and assumes a trusted client machine. It cannot distinguish virtual hosts, filter HTTP operations, prevent a recipient from copying content or authenticate a local process. Relays and peers may observe routing metadata. Use this profile only with disposable test applications.

Before a social release, exercise two actual networks, pin recovery and rotation, independent wire implementations, malicious or overloaded relays, multiple grants with independent withdrawal, private ATProto delivery, and the [community acceptance gates](community-spaces.md#production-acceptance-gates). The [relay probe](../experiments/relay/) remains a separate experiment for packet transport and community models.

## Path status and failures

The [network module](../core/src/network.rs) observes Iroh’s selected path snapshots during authorized forwarding. Each observation reports unknown, relay or direct, suppresses duplicates and ends with a terminal closed state. An open candidate is insufficient for a direct report. Reporting cannot authorize a session. After connection loss the caller must open a new local TCP connection and authenticate again. The connector never automatically replays a request.

The [implementation plan](implementation-plan.md) tracks remaining state machines, tests and the native Rune client. See [live checks](../core/README.md#live-checks) for the exact test topology and the field test.
