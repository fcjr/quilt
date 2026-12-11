# Quilt protocol decisions for the next draft

**Proposal for discussion · 11 December 2026.** This is a companion to the [v0.1 spec](spec.md) and its [review](spec-review.md). It proposes changes to v0.1. It does not declare a new interoperable wire version. Numbers below are initial limits for testing unless a cited standard dictates them.

[Identity](#1-identity-that-survives-hosting-changes) · [Spaces and delivery](#2-private-information-on-social-infrastructure) · [Access and revocation](#3-authorization-withdrawal-and-availability) · [Services and IP](#4-service-sharing-packet-sharing-and-naming) · [Discovery](#5-discovery-without-surrendering-trust) · [Transport](#6-transport-that-can-be-implemented) · [Gateways](#7-gateways-subnets-and-paid-bandwidth) · [Roadmap](#8-how-to-revise-the-repository)

**Core requirement.** [Sharing with large communities](community-spaces.md) covers dynamic membership, catalog privacy, issuer outages, withdrawal deadlines and the million-entry experiment. Community sharing belongs in the first social release.

## The design in one share

Alice wants to give Sam the printer for the weekend. Her NAS already hosts a photo library and an admin console. Sam uses a university relay. Alice runs her own.

1. Alice chooses the printer and Sam's handle. Quilt resolves the handle, shows the pinned identity or prompts for first contact, and selects a specific device or approved device set. Alice sees **Print only · ends Sunday at 18:00 · no return access**. The UI also warns if Sam already has access through another rule.
2. Her admin device signs an update for the machine that owns the printer. The machine commits it and returns a signed receipt. Only then is the share live. A pending change can survive an offline machine.
3. Sam gets a private offer with just enough information to authenticate Alice and reach that service. His daemon can cache it. His university cannot enroll him on Alice's LAN. Alice's relay need never see the family roster.
4. Sam opens the printer. His daemon finds the host via cached state, Spaces or an encrypted hint. The peers authenticate, then the host evaluates its own current rules. A service stream terminates at a fixed print queue that permits job submission and excludes administrative operations. Raw access to the printer port could allow more. No LAN route is installed.
5. Alice taps Pause. The printer host closes the stream and acknowledges the change. If it cannot be reached, Alice sees **Pause pending** and a last possible expiry. A job already handed to the printer may still finish. Restoring access issues a new authorization.

The important division is between **finding a machine, proving who is connecting, and deciding what that connection may do**. Let many systems answer the first question. Keep the last decision on the resource owner's machine. A copied listing, stale directory, valid TLS connection or previously signed grant alone cannot authorize traffic.

## What we actually tried

The [Rust experiment](../experiments/relay/) starts two independent loopback relays with disjoint home maps. Both peers disable IP paths and public address lookup. A gets B's endpoint ID and relay URL. There is no shared registry, public infrastructure or system route change.

| Question | Result |
| --- | --- |
| Can A reach B on B's relay without adopting its home map? | Yes, with Iroh 1.4.1 and open test relays. This is a caller connecting to a foreign relay. It does not require a relay-to-relay federation. |
| Can we require hybrid key exchange? | Yes in this configuration. Both peers only offered X25519MLKEM768. An X25519-only peer failed with no common group. |
| Can the device proofs bind to QUIC? | Both sides verified 3,309-byte ML-DSA-65 signatures over role, shared context and exporter. Swapping roles failed. Keys were pre-pinned within the experiment. |
| Does 1,280 fit? | Observed payload ceilings included 1,382 and 1,414 bytes. A 1,292-byte frame passed whole. A forced 1,100-byte cap produced two pieces, sent in reverse order and reassembled byte for byte. |
| Does discovery fit? | [A deterministic locator](../experiments/relay/tests/locator.rs) measured 113 bytes raw and 117 bytes bencoded. Changed epoch, changed sequence and an incorrect signing key were rejected. No public DHT write. |
| Can we test the authorization decisions early? | [The small model](../experiments/relay/tests/authorization.rs) checks service and device isolation, mixed evidence, expiration, stale snapshots and withdrawal with another surviving rule. It assumes verified inputs. |

These results justify pursuing the design. They do not test a TUN, public NAT, relay abuse controls, a production verifier, an adversarial parser, WebAuthn recovery or two independent implementations.

## 1. Identity that survives hosting changes

### Trust on first contact and continuity

Keep the AT Protocol DID as the portable account identifier. Treat a handle like a contact lookup. Verify handle to DID and back, verify the repository proof against the DID, then verify the Quilt binding. Persist `(DID, root fingerprint, generation, verification method)`. A new handle for the same DID updates presentation. A handle changing hands never edits policy. [Handle resolution](https://atproto.com/specs/handle) · [Repository authentication](https://atproto.com/specs/repository)

- **Ordinary first contact.** Present the resolved identity and an explicit first-use approval. Label it unverified until there is an independent check. This accepts a first-contact risk if the account host is already compromised. Do not imply PQ assurance for a handle lookup.
- **Verified contact.** Scan a QR containing both identifiers and a 256-bit fingerprint, compare a fingerprint over a separate authenticated channel, or accept a binding vouched for by a previously pinned organizational issuer. Require this for admin enrollment, routes, exits and recovery. A QR served by the same untrusted PDS adds no independence.
- **Contact continuity.** Sync pins in a signed, encrypted contact book to approved devices. A clean install without trusted state is a new first contact. Do not quietly reconstruct trust from the same PDS. Transferring the contact book is part of adding a device.
- **Planned rotation.** The old and new roots sign the same transition containing DID, old and new hashes, generation + 1, prior transition digest and activation time. Check the complete chain from the pin. A higher counter alone cannot change trust. Retire old device credentials and explicitly migrate authorized devices. Freeze on conflicting successors. Retain old signed proofs to support intermittent peers.
- **Lost or stolen root.** An attacker with the old key can sign a transition too. If compromise is suspected, invalidate the lineage locally and require independent reapproval. In the first release, total loss creates a new root with the same DID and pauses old grants. Future automated recovery needs an independent authority committed before loss, explicit conflict precedence and a contest period. Do not give a PDS password reset that power.

### Keep the root off everyday devices

| Key or authority | Holds | Can do |
| --- | --- | --- |
| Root | Explicitly chosen admin vault | Certify scoped administrators, recovery policy and device issuers. Require a deliberate unlock. |
| Administrator | Approved phone or workstation | Sign policy changes within a ceiling and enroll allowed devices. Cannot change the root or mint another administrator unless expressly authorized. |
| Service host | NAS, printer bridge or headless server | Authenticate itself, publish fresh locators, apply owner policy, sign receipts. Cannot add subjects outside signed authority. |
| Client device | Individual installation | Authenticate and exercise its own grants. No right to enroll another device. |

Use separate keys for ML-DSA signatures, Iroh routing, mailbox encryption and discovery publishing. A device certificate contains issuer and generation, serial, subject DID and root fingerprint, device public key, routing ID, authorized roles, validity and signature. Keep service inventory, live IPs and lookup secrets out of it. A device can refresh its locator until certificate expiry. Certificate renewal requires fresh proof of possession and an authorized issuer. Warn well before expiry. An unattended issuer should be scoped to renew the same key and roles, with explicit revocation checks.

Enroll a headless machine with an expiring, single-use QR carrying the new key fingerprint and a high-entropy pairing secret. Bind both keys and a nonce to the authenticated enrollment transcript. Confirm the requested role on the administrator. For a short typed code use a reviewed PAKE with confirmation and limits, never the code directly as an encryption key. Lost devices require withdrawal of certificates, management roles, inbox keys and active sessions plus rotation of secrets the device could read. Previously copied plaintext is irrecoverable.

### Backups

Generate a random vault key. Encrypt a versioned backup of the root seed and recovery metadata under it. Wrap the vault key independently for each enrolled credential. Authenticate the account, root fingerprint, generation, backup ID, wrapping method and parameters as associated data. Use independent random 24-byte nonces for XChaCha20-Poly1305. The recovery kit carries the expected fingerprint and a backup identifier. Keep an export outside the PDS.

For passkeys, choose a stable HTTPS RP per deployment and exact origin allowlist. Test [WebAuthn PRF](https://www.w3.org/TR/webauthn-3/#prf-extension) on enrollment and verify a restore before relying on it. Require user verification. Derive the wrap key with [HKDF-SHA256](https://www.rfc-editor.org/rfc/rfc5869) over the PRF result, independent salt and purpose-specific context. A compromised web origin handling PRF output is trusted with recovery. Prefer trusted native handling where available. Support an independent printed random recovery key for self-hosting and RP loss. A passphrase option needs stored, bounded Argon2id parameters and a strong phrase. Start at [RFC 9106 `4](https://www.rfc-editor.org/rfc/rfc9106#section-4)'s 64 MiB, three passes, four lanes with a fresh 16-byte salt. Reject unbounded parameters before allocating memory.

If social recovery ships, split a separate random vault wrapping key. Send independent indexed shares to verified trustees over authenticated sessions or encrypted recipient mailboxes. Bind set ID, threshold, generation, recipient, backup digest and share index. Authenticate returned shares and verify the reconstructed root against an independent pin. Replace the whole set and wrapping key after use. A quorum can recover the root and colluding former trustees may still hold older backups. Rotate the root if that risk is unacceptable. Do not confuse restoring the same root with authorizing a new one.

## 2. Private information on social infrastructure

Use the [Spaces beta proposal at a pinned revision](https://github.com/bluesky-social/proposals/blob/9624615ac48b9c77ee1a37967e3dc8c13865dfc9/0016-permissioned-data/README.md) as a delivery mechanism. The host and authorized apps can read normal Space records. Authorization to read a Space and authorization to initiate network traffic are independent.

| Location | Contents |
| --- | --- |
| Public repo | Root binding, transition references and optional signed rendezvous or inbox descriptor. No personal device list, grant, ACL or lookup secret. |
| Personal Space | Encrypted policy source, admin change history, pins, signed current-state records and wrapped backups. Separate read permissions for admin and client devices. |
| Direct share | Opaque, audience-specific offers containing only the selected service, target pin, locator bundle and expiry. The resource host keeps the full rule locally. |
| Community | Opted-in catalog visible to that audience. Publish restricted service details only to qualifying members or release them after proof. Broad membership may reveal presence. |
| Gateway | Separate per-customer channel or per-customer encrypted records. Public slug availability can use a separate minimal registry. |
| Relay | Routing IDs, admission limits and transport metadata. No ACL subscription, org roster or plaintext claims. |

**Direct shares and small private groups.** During a verified session exchange random 32-byte secrets per audience and generation. For each stored object generate a fresh content key, encrypt once and wrap that key to each approved recipient device with a separate key derived from its pairwise secret. Use an explicit suite ID, HKDF-SHA256 with purpose labels, XChaCha20-Poly1305 with unique nonces and authenticated context covering issuer, generation, audience, record path, object ID, revision and expiry. Sign the inner object. Outer metadata, sizes, timing, service operators and Space membership can remain observable. Pad where it matters. Never reuse a community key for personal backups. On removal, issue new secrets only to survivors, stop using old channels and reissue still-live discovery bundles. No retrospective secrecy for recipients.

**First contact without a key.** Use an expiring random rendezvous ID and verify the owner's fingerprint. Keep sensitive details out of previews, URLs and analytics. The owner approves the verified recipient before activating a direct share. Opening or forwarding the link never confers access. An organization can distribute a reusable discovery link to a resource gated by a separate claim check.

**Private delivery by handle.** Advertise a root-signed mailbox key, supported suites and provider in an opt-in public descriptor. Until a reviewed asynchronous encryption profile is selected, send only opaque knock IDs and complete pairing online. For asynchronous sealed delivery, evaluate [hybrid HPKE](https://datatracker.ietf.org/doc/draft-ietf-hpke-pq/) with MLKEM768-X25519, a pinned draft and independent vectors. Do not silently fall back to classical encryption. Cap unknown senders, coalesce requests and support mute, block, report, withdrawal and expiry. No LAN browsing, network routes or URL opening on receipt. Nostr delivery requires a separately signed DID-to-Nostr binding. A DM is only a carrier.

**Sync.** Request concrete scopes such as `space:com.onquilt.space.personal` for self and `space:com.onquilt.space.share?authority=did:plc:abc123&action=read` for an illustrative external authority. Enumerate collections for write scopes and use separate management permissions. Authorize, enumerate writers, fetch snapshots, track per-Space and per-writer revisions, then reconcile on notifications. Repair gaps via `listWriters` and refetch affected records. Beyond the proposal's 72-hour boundary, or after migration or lost cursors, rebuild from the complete writer set. Validate inner revisions independently. An omitted record can be censorship. Never accept deletion as a signed command to grant access. No dependency on a particular Jetstream service. With no Spaces support, retain direct pairing, cached operation within freshness limits and encrypted file transfer.

## 3. Authorization, withdrawal and availability

### Make one host responsible for a decision

The target is the sole committer for its own resource. An admin signs a proposed change against an expected revision and digest. The target verifies authority and tests, writes a complete signed state and monotonic high-water mark durably, updates live enforcement, then returns a signed receipt covering request ID, target, revision, digest and result. Persist before acknowledging. Recover the latest durable state before reopening traffic. A failure mid-commit leaves affected access closed. A duplicate request returns the same result. A conflicting edit forces a rebase. Multiple administrators can propose changes without operating a consensus cluster.

Owner withdrawals identify immutable grant IDs, can be submitted independently of a stale base revision and take precedence over edits to those IDs. Keep tombstones through the lifetime of all old proofs. Restoring issues a new ID. Never reuse identifiers. Accept a replacement snapshot only from the expected authority and namespace with a later generation or revision and checked continuity. Equal revision with a different digest freezes that scope. A restored machine with no trustworthy high-water mark must rebootstrap from an independent administrator before serving old shares. Durable local storage alone cannot detect rollback of an entire disk image.

A policy targeting three machines is three commits. Report the result per target. Complete removals before activating dependent additions. A Space publication is a delivery attempt, not an acknowledgement. Queue retries both directly and via the encrypted control plane. A malicious target controlling the original data can always disclose it. The model protects honest enforcement points.

### When a service loses contact with an issuer

A direct share follows the host's last committed owner rule. It works without contacting the owner. A remote withdrawal takes effect on receipt or at the rule's expiry, whichever comes first. A persistent personal share has no bounded remote cutoff during a partition.

Issue a signed device-bound credential for a community role or organizational claim. Use a proposed lifetime of **up to 24 hours** and refresh near halfway with jitter while active. A synchronized host verifies the credential, fresh device presentation, local owner rule and durable revocation set without querying the issuer on each open. Keep earlier claim deadlines. Require owner approval to widen an older policy. SSO login duration is independent.

The issuer signs changes. Space sync, peers and mirrors can deliver the same encrypted withdrawal. Denials accumulate and never renew a credential. An issuer outage blocks new issuance. It cannot prevent already signed removals from reaching the host through other paths. A malicious carrier can withhold an update. [RFC 7662 `4](https://www.rfc-editor.org/rfc/rfc7662.html#section-4) describes the corresponding risk of stale cached authorization. [W3C status lists](https://www.w3.org/TR/vc-bitstring-status-list/#privacy-considerations) inform the privacy design. Start with bounded batches of opaque IDs to avoid allocating permanent public roster indexes. Evaluate bitmaps separately if traffic warrants them.

Use the earliest exclusive deadline among the rule, device credential, required ticket and proofs. Reject future issue times and excessive lifetimes. With clock uncertainty ±ε at each endpoint, expire conservatively by 2ε. Use a monotonic deadline covering sleep and recheck after wake, clock regression and restart. Suspend time-limited permissions if time cannot be trusted.

**Example.** A credential issued at 12:00 Monday expires by 12:00 Tuesday. A removal at 14:00 Monday can leave 22 hours of exposure if a host misses every notice. A peer delivering the signed withdrawal at 14:01 cuts that to one minute. No grace period follows expiry. Upstream sync delay precedes the authoritative commit. See [withdrawals and recovery](community-spaces.md#withdrawals-partitions-and-recovery).

### One decision engine everywhere

Compile effective access as a set of independent reasons. Check the same decision at flow creation, on every relevant revision change and at expiry. Cache with an invalidation generation and deadline. Never merge half of one allow with half of another. A local block overrides every positive grant.

```text
For each candidate grant to this exact host and resource
  verify current authority, target, direction, time and owner signature
  bind the subject to the authenticated root and certified device
  reject withdrawn credential IDs in the pinned issuer generation and audience
  require every constraint within one matching alternative
  retain the grant ID, evidence dependencies and earliest expiry

No surviving reason → deny new flows and invalidate existing ones
One or more reasons → allow only the requested operation
```

Index active streams, UDP mappings, TCP state, cached names, routes and tickets by dependency. Atomically stop accepting new packets on invalidation, discard queued and partially reassembled traffic, re-evaluate existing flows, close affected streams and withdraw local listings. Do not close unrelated traffic on a shared connection. Report **Still allowed through Family** if another reason remains. An offline recipient may keep a stale name, but the enforcing target must deny access. Make `quilt explain` show the exact rule, targets, freshness, relay path and next deadline, with sensitive details restricted to the local administrator.

### Policy language, organizations and community roles

- Use HuJSON only for authoring. Reject duplicate keys, unknown fields, cycles, ambiguous tags, missing ports, empty matches and unsupported operators. Give each rule a stable ID. Resolve names to pins at approval, tags to owned device IDs, and services to immutable resource IDs. Material changes to alias resolution or expanded scope need a new diff. Prevent accidental expansion on device rename. Test both grants and denials before staging. A failed update leaves the previous valid revision intact, with a visible error. Emergency removal remains available independently.
- Define a list of alternatives as OR and each alternative's requirements as AND. No implicit operator precedence or vacuous empty AND. Use closed discriminants in the enforcement parser even where [Lexicon](https://atproto.com/specs/lexicon) permits extensions. Require explicit TCP and UDP port sets or validated inclusive ranges from 1 to 65535. Keep all-ports, prefix exports, public ingress and administrative authority separate permissions. Mutual sharing always means two independently signed directions.
- Pin the exact issuer key and trust purpose. A Space role is usable only via a configured authority's signed membership statement. A community can choose an OpenSocial adapter, a DID roster or an organizational bridge. Define owners, who can add members, role changes, leave, bans and succession in that adapter. Joining grants discovery only. Members opt in resources individually.
- For SSO, exchange a fresh audience challenge and device signature alongside a validated login. Issue minimal claims per target audience. Check issuer key, subject DID, pinned root, issuing generation, audience, nonce or session-bound presentation, issuance and expiry, maximum lifetime and known withdrawals. Every clause refers to the same principal. Posture must name the connecting device. Never combine Alice's team with Bob's laptop. A static signed array reveals the entire array. Mint separate credentials for separate audiences. A relay receives a relay-specific ticket, never the peer credential. SCIM drives issuer withdrawal, not an assumed instantaneous disconnect.
- The owner controls direct grants. Deny recipient-issued grants, grant chains and per-share management rights. Reject obsolete `delegate`, `parentGrantUri` and `maxAgeSecs` fields in the enforcement parser even when the record validator tolerates extensions. Require fresh owner approval for migrated rules instead of dropping constraints.
- Delegate audience management only through [community roles](community-spaces.md#who-can-change-the-audience). The owner selects the role. The community controls its roster and which roles can manage it. The host authorizes the exact service and operation using current proof of the selected role. Managing a role does not imply holding it.

## 4. Service sharing, packet sharing and naming

### Make the UI's promise enforceable

**Service** is the default. **Host port**, **subnet** and **exit** are different choices with separate warnings. Keep the protocol useful to ordinary IPv6 applications while preserving the narrowest grant.

| Choice | What the receiving machine enforces | Example |
| --- | --- | --- |
| Application connector | Opaque service ID bound to a fixed isolated backend. One authenticated open per stream. No arbitrary destination or generic proxy. | Family photo app |
| Port | Exact device, protocol and port. Everything reachable on that listener is in scope. | SSH to a dedicated listener |
| Subnet | Approved router, export ID, exact destinations and ports, anti-spoof checks | One legacy LAN printer |
| Exit | Explicit user-selected Internet route and DNS policy | Travel VPN |

Give a local service alias a synthetic address mapped to the service ID in the local connector. A connect there opens `OPEN(serviceId)` on the authenticated QUIC session. Only after authorization does the host dial the configured backend. Other peers cannot reach that listener via an overlay IP without a separate port grant. A local-only SOCKS connector can provide the same lookup. For UDP services use a distinct scoped association with an idle timeout.

**Publish an application.** `quilt serve photos http://127.0.0.1:2283` creates a private service. `quilt share photos @alice.example` adds a separate rule. The daemon can suggest local candidates from listening ports, Bonjour, Docker, Kubernetes or configured proxies such as Caddy, Traefik and Nginx. Inspection requires opt-in and local read access. Never export inventory, request privileged runtime access automatically or publish a suggestion without confirmation.

Use a random stable 128-bit service ID and a signed binding to the current host and endpoint. The owner can move the service by advancing the binding revision and withdrawing the former host rule. Derive a local synthetic /128 as `fd73 || BLAKE3("quilt-service-v1" || ownerRootHash[32] || serviceId[16])[0..14]`. Resolve to the full owner and service identity before opening. Refuse collisions and stale or conflicting bindings. Never route this prefix to raw peer sockets.

**Two sites on 443.** Prefer a dedicated socket. For a shared reverse proxy, build the HTTP connector into the daemon. Terminate client HTTP(S) there, verify the expected incoming authority on every request and [HTTP/2 stream](https://www.rfc-editor.org/rfc/rfc9113.html#section-8.3.1), and forward only to a configured backend with a fixed Host, `:authority` and verified upstream TLS name for HTTPS. Reject ambiguous framing, conflicting authorities, absolute targets, CONNECT and unapproved upgrades. Strip untrusted routing and forwarding headers. Never follow redirects on the user's behalf. Isolate connection pools by service. Test an admin vhost alongside photos. If isolation cannot be verified, decline application sharing. A separately approved whole-listener grant exposes every application on the listener. Keep application authentication.

### IPv6 and one-way connections

Keep `fd71::/16` as a **Quilt convention** for compatibility with the draft. Define `nodeId = BLAKE3(ASCII("quilt-v1-node") || raw ML-DSA-65 public key)` and take the leftmost 14 bytes after `fd71`. Identity comparisons use the full key hash. Install only authorized /128 routes by default. Never claim a globally reserved prefix or full [RFC 4193 allocation](https://www.rfc-editor.org/rfc/rfc4193#section-3.2). Reject collisions with local services, other identities or host routes. Use a local alias through the connector, or explicitly rekey on collision. Device-key rotation changes the cryptographic address. Stable service names should survive via a signed migration. Never silently replace an existing route.

Check authenticated source, intended local destination, allowed protocol, lengths and peer generation before injection. Reject link-local, multicast, unspecified, loopback, portal and stub traffic from peers. Start with ordinary TCP, UDP, validated ICMPv6 errors and separately permitted echo. Default-deny other extension chains, inner fragments, routing headers and unsupported protocols. Document this subset. Only a valid initial SYN creates inbound TCP state. Bind return state to peer, direction, generation and tuple. Handle handshake, reset, FIN and idle expiry. Restrict UDP replies to the reverse tuple for a short idle window, initially 30 s. This cannot constrain what a permitted responder sends inside that window. Correlate ICMP errors to the quoted flow. Apply peer and global quotas. Per-service streams are preferable when stronger isolation is required.

### DNS and local administration

Preserve `.quilt` as a local convenience only where the OS can route it exclusively. It has no reservation in the [special-use registry](https://www.iana.org/assignments/special-use-domain-names/). Use a separate non-DNS identifier such as `quilt://service/<id>` for durable links. Do not claim `.alt` solves DNS compatibility, since [RFC 9476](https://www.rfc-editor.org/rfc/rfc9476) puts it outside DNS. Where interception cannot be guaranteed, use the app catalog or an explicit proxy. Document that applications using their own DNS may leak or fail. Never fall back to Internet DNS inside Quilt.

Reserve local labels and validate IDNA, length, schemes and service metadata. Scope answers to the current OS user, with TTL no greater than remaining access or 30 seconds. Cache negative results for five seconds. Purge on withdrawal and rename. Refuse ambiguous aliases. Restrict PTR to known peers. Never auto-broadcast received names on mDNS. LAN discovery is opt-in and uses rotating rendezvous tokens.

Serve the UI through a local authenticated app or loopback bootstrap. Keep `home.quilt` a convenience entry, with no privilege based on the name. Bind local control to an OS-user socket, enforce exact Host and Origin, single-use bootstrap, secure session handling, CSRF protection and fresh user presence for sensitive changes. No remote script, arbitrary local proxy or overlay access to the control API. Keep untrusted apps on separate origins. Avoid a system-wide CA by default. If installed, restrict issuance to approved Quilt names and validated peer bindings, isolate the key, rotate short-lived leaves and ship removal. If the platform cannot constrain trust adequately, prefer an app-specific store.

## 5. Discovery without surrendering trust

Use a verified, cached endpoint ID plus a device-signed directory of known routes and discovery keys. Separate a routing update from a change of device identity. Keep device lookups off public Iroh discovery unless explicitly requested. Use the following deterministic order. Stop when a path is authenticated.

1. Existing session and cached routes, optional private LAN discovery.
2. Refresh the encrypted Space advertisement on miss or failed dial, with a bounded deadline. Try the best live route without waiting for the refresh if a valid cached route exists.
3. Query compatible Nostr relays for the current slot and the previous slot only during the grace period.
4. Start Mainline after a 300 ms Nostr head start or immediately on failure. Race outstanding eligible hints. Bound attempts and add backoff and jitter. Never wait on an optional resolver before using an already working path.

Expose independent read and publication toggles. A privacy preset disables all LAN, Nostr and DHT publication **and** queries. Default personal desktop mode can enable both Internet backups with a clear metadata notice. Mobile can read without publishing to the DHT. Resolver operators observe requester IPs, time and sizes. Direct connectivity reveals peer addresses. Offer relay-only mode for users willing to trade performance for address privacy. Do not call rotating lookups anonymous.

### A compact BEP 44 candidate

Use a compact hint for known relays and a device-signed update for new ones. The owner authorizes the device to update its location. The reader pins its identity and can separately restrict relay operators.

For each device and disclosure audience, issue a device-signed directory binding endpoint ID, directory generation, validity, relay table, a fresh random 32-byte reader key and a calendar of public writer keys. Protect the directory inside the encrypted share. The device alone holds the independently generated Ed25519 private writers. Use distinct keys per six-hour slot. A rolling calendar of 29 slots takes 928 bytes of public keys and provides at least seven days from refresh. Refresh daily through Spaces or authenticated sessions. Servers with many readers can share a calendar within one explicit audience, at the cost of linkability and rekeying that audience on removal.

| Component | Bytes | Encoding |
| --- | ---: | --- |
| Version | 1 | 0x01 |
| Nonce | 24 | Random, never reuse under the same key |
| Encrypted body | 72 | Expiry u64, count u8, three 16-byte relay IDs, 15 bytes reserved. Zero unused bytes |
| Authentication tag | 16 | XChaCha20-Poly1305 |
| Bencoded string prefix | 4 | ASCII `113:` |
| **Bencoded value** | **117** | BEP 44 limit applies to this value, not the whole RPC |

Use big-endian fixed-width integers. Epoch is floor(Unix seconds / 21600). Sequence is positive, strictly increasing within the slot, below 2^63 and kept in the outer BEP 44 item. Do not use a BEP salt for this profile. The public writer is unique per slot. The calendar supplies the expected generation, slot and writer. Derive relay IDs from the first 16 bytes of BLAKE3 over the exact signed canonical HTTPS URL bytes. Restrict to lower-case ASCII DNS host, default HTTPS port and a trailing slash for the initial profile. Reject ID collisions when building the table.

```text
aad = ASCII("quilt-dht-1") || 0x01 || u64(generation) || u64(slot)
      || u64(seq) || writer_public_key[32]
key = BLAKE3_keyed(reader_secret, aad)
v   = 0x01 || nonce || XChaCha20Poly1305(key, nonce, body, aad)
```

Verify the [BEP 44](https://www.bittorrent.org/beps/bep_0044.html) target and item signature against the preauthorized writer, then authenticate the ciphertext. Require the right slot and generation, strictly newer sequence or identical bytes for a retry, unexpired directory, valid zero padding and one to three distinct known relay IDs. Expiry cannot exceed the slot end plus five minutes. Persist high-water marks per writer. Keep hint sequence state separate from authority state. Unknown, malformed and expired results cannot evict an authenticated path. A reader can derive the AEAD key but cannot write the mutable slot using that secret. Even compromise of the classical writer cannot mint a PQ device proof.

The [fixture](../experiments/relay/tests/locator.rs) uses public test secrets and hashes the raw value to `346d3f06b01883eb8e24fdee00a3e4da9de4161fb675d8a37158dcf489fa2cdb`. It tests the primitive and sizing, not a live DHT implementation. Publish on route changes and slot rollover. Reannounce unchanged items hourly with jitter. Never regenerate ciphertext for a reused sequence. Lost writer state requires a new directory generation. Rotating a secret cannot erase information already given to former members.

### Changing relay during a PDS outage

When a device moves to an unknown relay, publish a signed location update in the existing blinded slot. No preapproval of the new URL is needed unless the reader has set a restrictive policy. The device retains its identity and endpoint. A route update cannot enroll a new device, change grants or extend an expired certificate.

1. Sign a domain-separated manifest with the certified ML-DSA-65 device key. Include device fingerprint, endpoint ID, audience, directory generation, increasing route revision across slots, issue time, expiry and one to three canonical HTTPS relay URLs. Cap validity at directory and certificate expiry. Encrypt for that audience with a fresh nonce and a distinct derivation label. Publish through Spaces when available. Compatible Nostr relays, old relays and peers can also cache the encrypted object.
2. For Mainline, cap the encrypted object at 8,192 bytes. Split into at most ten ordered immutable items of up to 900 raw bytes each. Publish them first. Use [BEP 44](https://www.bittorrent.org/beps/bep_0044.html) SHA-1 targets of bencoded byte strings for retrieval only. Place their ordered targets, count, total length, expiry and BLAKE3 digest of the entire encrypted object in a version 2 mutable pointer. Use the same slot and sequence discipline with version 2 in the authenticated data and a separate key label. Keep each bencoded value under 1,000 bytes.
3. Verify the writer, slot, sequence, pointer authentication, size and time before fetching. Bound concurrent lookups, retries and total bytes. Check lengths, hashes, authenticated decryption, device signature, pins, generation, validity and route revision before advancing persistent state. Allow an identical retry. Reject conflicting same-revision updates. A missing chunk or invalid update cannot overwrite a working route. Keep the v2 pointer published on subsequent slots until readers have the new directory.
4. Apply local relay policy before dialing. Reject redirects, credentials in URLs and disallowed addresses including private, loopback and link-local results by default. Bind the connection to the validated resolution, check TLS, never forward old relay credentials and authenticate the expected peer before use. Record reachability separately from the latest verified revision. A compact hint cannot roll back a newer signed route.

This needs a live cached calendar, a reachable copy and valid credentials. With no surviving rendezvous, refresh the directory through an authenticated channel. A future opt-in stable recovery locator would improve long outages at the cost of linkability. A route update cannot renew an expired membership proof. The 117-byte experiment covers v1 only.

**Nostr.** Avoid depending on public reads of [NIP-78 kind 30078](https://github.com/nostr-protocol/nips/blob/master/78.md). Negotiate a supported, publicly readable [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md) addressable kind with participating relays. Leave a public kind unassigned until interoperability and registry review. Pin a different per-slot author in the directory. Query by author, kind and opaque `d` tag. Keep that tuple stable across updates within a slot. Use separate key derivation labels, fresh nonce and signed outer sequence with a bounded event lifetime. Validate event signature, time, expected author and inner expiry. An addressable relay can discard older events by timestamp, so coalesce same-second updates. The optional tier must be skippable without changing the core wire format.

## 6. Transport that can be implemented

### Canonical signed objects

Use [AT Protocol deterministic DAG-CBOR](https://atproto.com/specs/data-model) for signed bodies. Define a closed profile with byte strings for binary data, unsigned integers through 2^53−1 where shared with JSON, seconds since Unix epoch, explicit optional-field omission and no floats, nulls, duplicate keys or indefinite lengths. Reject noncanonical inputs by strict decode and byte-identical re-encode. Lists preserve order unless the schema specifies sorted unique bytes. Do not sign serialized HuJSON or reformat human-entered text after approval.

For `com.onquilt.attestation` and `com.onquilt.revocation` the draft uses the exact typed record minus `issuerSig` as the signed body. Keep the Lexicon field types, including lowercase 64-character credential IDs and whole-second UTC datetimes ending in `Z`. Use the length framing below with distinct ASCII labels `quilt-attestation-1` and `quilt-revocation-1` in place of `quilt-object-1`. Reject extra properties, unknown types and invalid ID encodings before applying. A revocation has a retention window, never an expiry that restores access. These two private records travel inside encrypted envelopes. Do not expose their contents through public Space collections.

For the general envelope, each signed object is a typed body and detached signatures. Body fields are `version, kind, issuerKeyHash, issuerGeneration, audience, objectId, revision, issuedAt, expiresAt, payload` plus an explicit namespace identifying the intended Space and author path or the peer protocol. Stable random object IDs are 16 bytes. Never allow a path change to silently transfer authority. Include previous digest for chains. Root transitions have two signers over the same body. Identity pins persist beyond expiry of discovery documents.

```text
bodyBytes = deterministic DAG-CBOR(body)
preimage  = ASCII("quilt-object-1") || u32be(len(bodyBytes)) || bodyBytes
objectIdForReferences = BLAKE3(preimage)
signature = ML-DSA-65.Sign(signingKey, preimage, empty context)
```

Use the raw 1,952-byte public key for hashes. For the public anchor retain `BLAKE3(ASCII("quilt-v1-root") || rawKey)`. The string bridge uses multibase `u` with unpadded base64url for public keys, lowercase hex for hashes and unpadded base64url without a multibase prefix for signatures. Validate exact decoded lengths. Reject noncanonical encodings. Give new records independent versioned NSIDs or a distinct versioned opaque envelope. Do not reinterpret existing signature bytes. Publish byte-for-byte vectors before freezing these choices.

### State machine

Use one proposed versioned ALPN, `/quilt/core/1`. The experiment deliberately uses a different ALPN. Only the QUIC client writes first on bidirectional stream 0. No user data, route injection, private evidence or authorization via 0-RTT. Require a fresh hybrid handshake, no fallback to classical groups or older profiles. Treat transport authentication as establishment of an Iroh routing identity only. [QUIC streams](https://www.rfc-editor.org/rfc/rfc9000#section-2.1) · [Hybrid TLS groups](https://datatracker.ietf.org/doc/draft-ietf-tls-ecdhe-mlkem/)

| Order | Message | Verification |
| --- | --- | --- |
| 1 | ClientHello carrying random nonce, version, offered features, required features and opaque rendezvous ID | Enforce caps and rendezvous eligibility. No DID, grant or claims needed yet. |
| 2 | ServerHello with fresh nonce, selected features, minimal target certificate and responder proof | Client checks target pin, validity, endpoint binding, required features, role and proof before disclosing credentials. A discovery key can identify a cached certificate by digest. |
| 3 | ClientAuth with client certificate and initiator proof | Server checks pinned or permitted credential chain, freshness, endpoint binding and proof. No implied reverse grant. |
| 4 | Authenticated Open for a service or packet association, with fresh audience-bound evidence if requested | Host evaluates the local policy and replies with a scoped accept and deadline or generic denial. Bind any further proof to this request ID and session. |
| 5 | Active, reauthorize, drain and close | Keep the control stream alive. Closing it ends dependent traffic. A resumed or replacement connection reauthenticates. A path change on the same authenticated connection only requires capacity and path-policy checks. |

For the candidate framing use `u32be length | u8 type | deterministic body` with length including type. Cap hello at 16 KiB, control messages at 64 KiB and cumulative preauthorization input at 128 KiB. Ten-second handshake deadline. Bound pending handshakes, signature work, proof count and streams. Reject out-of-order, duplicate, unsupported mandatory or oversized messages before expensive processing. For simultaneous connections retain the authenticated one initiated by the lexicographically smaller endpoint ID once both succeed. Do not retry side-effecting operations automatically.

Construct the server transcript from the exact framed client hello and unsigned server hello, ALPN, ordered Iroh IDs and feature selection. Include the complete server flight and unsigned client-auth body for the client proof. For each role use its own transcript digest as [TLS exporter context](https://www.rfc-editor.org/rfc/rfc8446#section-7.5), label `EXPORTER-Quilt-core-1` and 32 output bytes. Sign the fixed domain, role byte, digest and exporter output. Keep exporters out of logs. Bind subsequent openings to a fresh server challenge, resource and requested operation. The experiment proves the underlying primitive with preconfigured keys, not this complete transcript.

### Packet framing and the relay boundary

Set TUN MTU to 1,280. Send a packet whole when the current [Iroh DATAGRAM budget](https://docs.rs/iroh/latest/iroh/endpoint/struct.Connection.html#method.max_datagram_size) permits. Use the same 12-byte prefix for every packet, `packetId:u64 | total:u16 | offset:u16` in network order, followed by data. Use one packet association per authenticated connection for the base profile. Never reuse IDs within a direction. The receiver knows the connection and direction. A 1,280-byte packet needs 1,292 usable bytes to fit whole. [IPv6 MTU](https://www.rfc-editor.org/rfc/rfc8200#section-5) · [DATAGRAM limits](https://www.rfc-editor.org/rfc/rfc9221#section-5)

For shorter paths use at most two pieces, non-final length rounded down to an eight-byte multiple. Require at least 652 bytes of usable budget or decline packet mode and offer service streams. Recheck on migration. If capacity drops mid-send, abandon the incomplete ID. Key reassembly by authenticated session, direction and ID. Require total 40–1,280, nonempty in-bounds data, matching totals and aligned offsets. Drop conflicting overlaps or duplicates with different bytes. Ignore exact duplicates. Keep a replay window, 64 incomplete packets per peer, 8 MiB globally and a one-second timeout. Recheck authorization after complete reconstruction. Never inject partial data. Return appropriate local Packet Too Big feedback for oversize inner traffic. No retransmission at the overlay layer. Loss of either piece loses that packet.

**Relay admission.** First prove the two-home case with ordinary rate-limited relays. For a private relay, have the destination provision a destination-specific admission rule on its home edge. The guest presents a one-time challenge proof bound to its routing key and that destination, directly to the edge's HTTPS admission service. The edge installs a short-lived mapping of guest ID to allowed destination, quotas and expiry. A verifier can issue a similarly scoped assertion with a relay-specific audience. No private tunnel or full org attestation is needed to get admitted. Require TLS for external edges and keep secrets out of URLs. Tickets authorize forwarding only.

[Iroh's access callbacks](https://docs.rs/iroh-relay/latest/iroh_relay/server/trait.AccessControl.html) gate connection admission. In the inspected 1.4.1 source, `Clients::send_packet` is internal. Extend or upstream a check at forwarding time for both directions of an allowed pair, including expiry and quotas. Recheck on reconnect. Disconnect only affected connections. Until that exists, advertise ordinary admission and bandwidth controls, never destination isolation. The application firewall must remain correct on an open relay and after paths turn direct.

## 7. Gateways, subnets and paid bandwidth

### Public ingress

Expose trust directly in product language. A user turning on a public route should see who operates it, who can read HTTP, what certificate policy is enforced, what becomes public, when the lease ends and the maximum charge.

| Mode | Sensible default | What the operator can do |
| --- | --- | --- |
| Temporary provider name | One random 128-bit label, explicit TLS termination consent, short renewable lease | Read and modify HTTP. The provider controls the name and public certificate. |
| Persistent provider name | Flat slug or one opaque owner-scoped label, registered lease | Same trust boundary. Users needing portability should own their domain. |
| Custom domain | Origin TLS, DNS-controlled validation and explicit issuer policy | Observe routing metadata, drop or misroute traffic. Certificate misissuance remains a risk. |
| Authenticated Quilt client | Pin the expected service key through a verified share | A gateway cannot silently replace that key. Ordinary browsers do not enforce Quilt pins. |

1. **Register.** Normalize IDNA to lower-case ASCII, strip the final dot once, validate every label and total length, reserve administrative labels, reject wildcard claims and bind host, external port, mode, origin service key, provider DID and owner lineage. Issue a random claim challenge. Verify authoritative DNS TXT containing a digest of this exact signed request and challenge, and matching A/AAAA or CNAME routing. Treat a TXT match as domain authorization evidence for the cooperating gateway. Do not grant a raw private-network route.
2. **Lease.** Use an atomic create-if-absent operation on canonical hostname and port with a monotonically increasing fencing number. The PDS mirrors the signed receipt. A lower number can never rebind a live route. Sign issuance, expiry, renewal nonce and origin. Retain tombstones, require fresh proof on transfer, and quarantine old labels. Never recycle random names. A persistently bookmarked user-facing name should be retired rather than reassigned across owners. Separate untrusted tenants from provider dashboards, block shared parent cookies through a registrable-domain strategy or public suffix registration, and never depend on cookie isolation before it exists.
3. **Route.** The origin opens an outbound authenticated provider session and registers an opaque route bound to exactly one local listener. Permit ingress streams for live routes only. Preserve raw TLS bytes. Reject missing SNI, unknown routes and mismatching authority. Use dedicated IP/port assignments for raw TCP. Send PROXY headers only to listeners explicitly configured to parse them. Publish no HTTP/3 support until UDP routing works. [Encrypted Client Hello](https://www.rfc-editor.org/rfc/rfc9849) can hide the target name. Use a dedicated route or an explicitly supported ECH design. Never silently switch to HTTP termination.
4. **Renew or retire.** Start with a 15-minute custom-domain routing lease and five-minute validation refresh. Distinguish definite loss of authorization from a temporary DNS outage. Withdraw immediately on verified transfer, explicit revocation or mismatch. Do not renew on ambiguous state. Stop forwarding at expiry, including existing streams. Providers in a multi-edge setup must each validate independently. The owner signs a new authorized provider set and updates DNS. Overlap for planned moves and test retirement before removing old infrastructure.

A gateway that handles validation traffic might obtain another valid public certificate. Keeping the origin key local is useful but insufficient. Use owner-controlled DNS-01 with narrowly scoped credentials, restrictive CAA for authorized issuers and wildcard handling, and [account and validation-method restrictions](https://www.rfc-editor.org/rfc/rfc8657) where verified supported. Audit effective CAA after CNAME processing. If the provider can change the effective issuance policy, flag this explicitly. DNS-01 use by the owner alone does not stop another party using [TLS-ALPN-01](https://www.rfc-editor.org/rfc/rfc8737). Monitor certificate transparency and route changes. Treat ordinary termination as a different security mode. A [wildcard covers one label](https://www.rfc-editor.org/rfc/rfc9525#section-6.3), so use `app--owner.gw.example` or provision a separate certificate for `app.owner.gw.example`.

### Exported networks and exit nodes

Assign each IPv4 export a signed random 80-bit export ID. A proposed address is `0xfd72 || exportId[10] || IPv4[4]`. This deliberately replaces the draft's /80 layout with /96 per export. A /24 becomes a /120 route. The same home subnet can have different IDs for different owners. Install only explicitly accepted prefixes. Reject ID collisions and conflicting local routes. Match export ID, router identity, original CIDR, source, protocol and ports at both ends. Use a stateful translator at the export boundary with reverse mappings, checksums, ICMP translation, timeout limits and no unsolicited return mapping. Do not imply native IPv6 LAN prefixes fit this embedding. Require a separate approved IPv6 prefix route and return-path policy.

An exit is a new trust decision. Require explicit per-device opt-in, distinguish full-device and proxy coverage, make the selected resolver visible and bind its packets to the exit. Preserve a minimal underlay path for the actual tunnel, peer relay and bootstrap resolution. Never recursively send the overlay through itself. Use a fail-closed OS rule before replacing default routes, exclude other Quilt peers from exit forwarding, deny access to the provider's LAN and control services, then enable forwarding. Test both IP families, DNS, wake and crashes. Native IPv4 applications require actual local translation or a proxy. If unavailable, clearly mark partial coverage or block IPv4 in full-tunnel mode. A crash must not silently restore unprotected traffic. Clean up routes and DNS atomically on an intentional local disconnect. Offer an authenticated local recovery path.

Start with macOS and Linux TUN plus local proxy. Document separately which clients support managed DNS, full-tunnel enforcement, background refresh, per-user routing and secure key storage. A browser or mobile app proxy covers participating applications only.

### Payments

Ship the same routing contract for free, cooperative and commercial providers. A paid listing is an advertisement. Verify a root-signed provider manifest binding DID, Nostr key, endpoint, region, service, currency, supported mints, expiry and quote key. Before payment obtain a signed quote for one session with a random ID, unit, byte direction, duration, rounding, free allowance and limits.

- Start with integer sats, decimal GB and **inner payload bytes actually forwarded**, excluding headers, retries below the metering point and payment messages. State whether both directions count. Compute the price from cumulative counters using checked integer arithmetic, never by rounding each tick. Specify lease pricing separately. Refuse ambiguous currency units.
- Use a durable client budget ledger with a provider cap, per-session cap and total spending cap. Reserve funds including fees before sending. Automatic top-up is opt-in with an absolute stop time. A 50-sat slice and 200-sat budget permit at most four full fee-free slices across all concurrent streams. Treat an uncertain payment as spent until reconciled.
- Bind each payment to quote ID, session ID, monotonically increasing payment number and request digest. Persist intent before transfer. The provider deduplicates, swaps proofs using [NUT-03](https://github.com/cashubtc/nuts/blob/main/03.md) or verifies a settled invoice, then durably credits once and returns a signed cumulative receipt. [NUT-04](https://github.com/cashubtc/nuts/blob/main/04.md) is minting. Duplicate IDs with changed bytes fail. Retry by querying the original ID. If a crash separates settlement from credit, recover against mint or invoice state or stop for reconciliation. Do not send a second payment blindly.
- Bind signed usage reports to the previous receipt, counters and available balance. Compare local totals, pause on mismatch, exhausted funds, price change or missing receipt. Define refund method, residual balance, dispute evidence and retention in the quote. A malicious provider can still lie about service or refuse refunds. Small prepayment limits loss while hard caps limit total exposure. No guaranteed latency, anonymity, regulatory status or external fee schedule.

## 8. How to revise the repository

### Records and compatibility

These are breaking draft schema edits. Never reuse a signature after dropping fields or filling in new ones. Keep the [15 draft definitions](../lexicons/com/onquilt/) as a readable inventory during design. Do not silently change the semantics of signed v0.1 data. Publish a new profile with explicit version and capability bits. Unknown required features terminate negotiation. Unknown authorization semantics always deny. Permit ignorable annotations solely in an explicitly non-authoritative extension area.

| Existing surface | Proposed change |
| --- | --- |
| `rootKey` and `keyBackup` | Include required `algorithm`, root generation and transition digest. Add a typed transition object and method-specific backup requirements with wrapped keys, KDF parameters and authenticated context. |
| `device` | Separate public/minimal certificate, encrypted service offer and signed locator directory. Distinguish device, issuer and routing generations. Do not transmit `lookupSecret` in a certificate. |
| `policy` and `grant` | Preserve authoring source privately. Add versioned compiled resources, immutable rule IDs, principal pins, operations, revision and receipts. |
| Four Space types | Deliver encrypted listings to named recipients or eligible role holders. Keep roster management in the community, personal policy with the owner and admission decisions on the host. |
| `attestation`, `revocation` and `verifier` | Define audience, issuer generation, device binding, expiry and per-purpose keys. Posture requires a device. |
| `gateway`, `subdomainLease`, `ingress` | Bind provider and owner identity, external port, challenge, generation, route mode, selected service and mandatory validity. Include `createdAt`. Separate billing quotes, receipts and settlement state. |
| README, ReSpec, landing and CI | Replace unconditional secrecy, collision, deployment and instant revocation claims. Align ACL samples and URI syntax. Require strict JSON records and label HuJSON separately. Validate definitions, example instances, signed vectors and semantic rejection cases on every change. |

### Order of work

1. **Authenticated personal share.** Two independent implementations agree on canonical identity, device certificate, proof transcript and service IDs. QR bootstrap, independent relays, one dedicated backend, no PDS or gateway dependency. Test shared-listener refusal, wrong root, replay, denied reverse access, live pause and alternate grants.
2. **Social delivery and communities.** Add DID lookup, contact verification, encrypted Space records, admin receipts, private listings and the community profile. Require the [community acceptance gates](community-spaces.md#production-acceptance-gates) before claiming large-scale support. Run misdelivery, migration, handle transfer, root loss, concurrent edit, missed notification, offline restart and stale snapshot cases. A PDS dump should contain no service inventory or reusable discovery key in plaintext.
3. **Packet mode and discovery.** Validate TUN on macOS and Linux, packet filtering, path migration and two unrelated networks with UDP blocked. Implement the private relay forwarding hook before promising destination restrictions. Verify a PDS outage with a warm calendar, expired calendar, hostile hint, removed reader and relay change. Keep the service path usable independently.
4. **Separate profiles.** Add the SSO bridge and application gateways. Test expired claims, domain transfer and tenant isolation. Gate routed subnets, exits and payments independently on operating-system, privacy and accounting tests. Never require public ingress, an exit or a mint to join a personal share.

### Remaining choices for the project owner

My proposed defaults are first-use approval for ordinary contacts with an optional verified channel, verified pairing for elevated privileges, explicit reapproval after total root loss, target-managed personal shares, portable credentials with distributed revocation and a service connector as the first product experience.
