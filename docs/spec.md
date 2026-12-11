# Quilt Protocol Specification (v0.1 Draft)

> **Product:** Quilt (`https://onquilt.com`)  
> **Lexicon Namespace:** `com.onquilt.*`  
> **Status:** v0.1 Locked Design Spec  
> **Target v1 Platforms:** macOS & Linux (`tun-rs` TUN + MagicDNS) + `quilt-edge` (Relay, Public Gateway & Cashu/Lightning Bandwidth Provider)  
> **Core Thesis:** A decentralized, post-quantum, IPv6-native social overlay network with zero tailnet silos, independent self-hosted relays, Tailscale-simple declarative ACLs compiled to ATProto Spaces, verifier-backed Org SSO delegation, built-in one-way isolation, `.quilt` MagicDNS + service discovery, and zero-knowledge public gateways (social co-op & Nostr/Cashu paid).

---

## 1. Design Goals & Core Invariants

1. **One Permanent Overlay Per Device (Zero Tailnet Switching):** Every node derives a globally unique, collision-free IPv6 address from its post-quantum public key. You stay on your own Quilt overlay permanently while stitching in arbitrarily many 1:1 shares, community networks, and organizations simultaneously.
2. **Heterogeneous Relays (No Shared DERP Map):** Default `onquilt.com` relays (`https://relay.onquilt.com`) provide zero-config onboarding out of the box, while any user or community can swap to a self-hosted `quilt-edge` relay with a single config change. Callers transiently dial the callee's home relay solely to coordinate hole-punching and fallback—never forcing peers onto the same relay or network.
3. **Post-Quantum Confidentiality & Authentication Today:** Transport uses hybrid `X25519MLKEM768` (mitigating Harvest Now, Decrypt Later immediately); peer and grant authentication use `ML-DSA-65` bound to the TLS 1.3 exporter secret.
4. **Untrusted Infrastructure by Default:**
   - **PDS / Space Hosts** transport ACLs and discovery hints but never hold the user's Root Quilt Key and cannot forge access grants.
   - **Relays & DHT/Nostr Nodes** see only end-to-end encrypted payloads and blinded rotating lookup envelopes.
   - **Public Gateways (Bandwidth Providers)** default to SNI passthrough for custom domains so even paid anonymous third-party gateways cannot decrypt HTTPS traffic.
5. **Default-Deny & One-Way by Default:** Accepting a shared service never opens inbound access back to your device, and sharing a server with 20 peers never lets those peers probe each other.
6. **Composable Social & Organizational Trust:** Authorization spans 1:1 personal shares, `opensocial.group` communities, and delegated third-party verifiers (e.g., corporate OIDC/SAML SSO, university `.edu` SSO, GitHub orgs, and device-posture attestors).

---

## 2. Cryptographic Identity, Key Custody & IPv6 Addressing

### 2.1 Key Hierarchy

| Key | Algorithm | Storage | Responsibility |
| :--- | :--- | :--- | :--- |
| **ATProto Identity (`#atproto`)** | `secp256k1` / `P-256` | PDS / PLC / `did:web` | Owns DID, handle, ATProto repo & Space credentials. |
| **Root Quilt Key (`root_key`)** | `ML-DSA-65` | Local OS keychain + Passkey PRF encrypted backup (`com.onquilt.keyBackup`) | Signs device certificates, access grants, delegation rules, and ingress routes. **Never stored in plaintext on a PDS.** |
| **Device PQ Identity (`dev_pq`)** | `ML-DSA-65` | Per-device TPM / Keychain | Canonical node identity; signs TLS session exporter proofs and blinded discovery envelopes. |
| **Device Routing Handle (`iroh_id`)** | `Ed25519` | Per-device | Iroh `EndpointId` used strictly for QUIC transport bootstrapping and relay routing. Never trusted alone for authorization. |
| **Device Lookup Secret (`lookup_secret`)** | 32-byte CSPRNG | Device + shared inside authorized Spaces | Derives rotating blinded DHT/Nostr keys and AEAD keys for fallback relay discovery. Rotated on peer revocation. |

### 2.2 Anchoring Root Quilt Key to an ATProto DID

Each account publishes one public anchor record in its public ATProto repository:

- **Collection:** `com.onquilt.rootKey`, **`rkey`:** `self`
- **Fields:**
  - `pqPubKey` (multibase `ML-DSA-65` public key)
  - `rootKeyHash` (`BLAKE3("quilt-v1-root" || pqPubKey)`)
  - `didBindingSig` (`ML-DSA-65` signature over `"quilt-v1-did-bind:" || did || createdAt`)
  - `createdAt` (ISO 8601 datetime)

Because the record resides in the user's authenticated ATProto repository *and* contains a self-signature by `pqPubKey` over the DID, both directions of the binding (`DID ↔ Root Quilt Key`) are cryptographically verifiable.

### 2.3 Deterministic IPv6 Addressing

All overlay traffic uses RFC 4193 Unique Local Addresses (ULA) under two reserved `/16` prefixes (`0x71` = ASCII `'q'`):

- **Host Addresses (`fd71::/16`, `/128` per device):**
  ```text
  node_id = BLAKE3("quilt-v1-node" || dev_pq_pubkey)        # 32 bytes
  ipv6    = 0xfd71 || node_id[0..14]                        # 112 bits of entropy
  ```
  112 bits of hash entropy provides a birthday collision bound of $2^{56}$ (~$7.2 \times 10^{16}$ nodes), eliminating centralized IPAM.
- **Reserved Local Service Addresses:**
  - `fd71::1` — Local daemon portal (`http://home.quilt`)
  - `fd71::53` — Local MagicDNS stub resolver
- **Exported Subnets & `4via6` (`fd72::/16`):**
  ```text
  subnet_prefix = 0xfd72 || node_id[0..6] || subnet_id[0..2]   # /80 per exported subnet
  ```
  Allows any node to advertise local LANs or overlapping RFC 1918 IPv4 CIDRs (`192.168.1.0/24`) without global subnet collisions across peers.

### 2.4 Root Key Custody & Recovery (`com.onquilt.keyBackup`)

To preserve strict Untrusted-PDS security without forcing seed phrases on everyday users:

1. **Primary Sync & Recovery — WebAuthn Passkey PRF:**
   - On first device setup, `quilt` generates a 32-byte master seed for the `ML-DSA-65` Root Quilt Key, derives a wrapping key via **WebAuthn Passkey PRF** (`HKDF-SHA256(prf_output, prfSalt)`), encrypts the seed with `XChaCha20-Poly1305`, and stores the ciphertext in `com.onquilt.keyBackup` inside the user's Personal Space (`com.onquilt.space.personal/self`).
   - Adding a new laptop simply signs in with ATProto OAuth + taps the user's synced Passkey (iCloud Keychain / 1Password / YubiKey) to unwrap the Root Key locally.
2. **Optional Friend Social Recovery (Shamir Threshold):**
   - Users can opt into `k`-of-`n` (default 2-of-3) Shamir secret-sharing of the Root Key seed, encrypting each share to a chosen friend's PQ key and storing it in that friend's Share Space—allowing full recovery even if all devices and passkeys are lost.
3. **Headless Server Enrollment:**
   - Headless Linux servers do **not** receive the Root Quilt Key; an existing logged-in device signs the server's `com.onquilt.device` cert over a short-lived QR/CLI PAKE enrollment token (limiting blast radius if a server is compromised).

---

## 3. ATProto Spaces Control Plane, Declarative ACLs & One-Way Isolation

Control-plane state lives in non-public **ATProto Spaces** (Proposal 0016, `at:space/{spaceDid}/{spaceType}/{skey}`) synced via `jetstream-spaces`. Nothing about private devices, shares, or ACLs is broadcast to the public firehose. Formal Lexicon JSON files live under [`lexicons/com/onquilt/`](../lexicons/com/onquilt/).

### 3.1 Space Modalities

| Modality | Space URI Pattern | `skey` | Purpose |
| :--- | :--- | :--- | :--- |
| **Personal Quilt** | `at:space/{myDid}/com.onquilt.space.personal/self` | `literal:self` | Syncs your own devices, HuJSON policy, Passkey PRF `keyBackup`, and home relays. |
| **1:1 Friend Share** | `at:space/{ownerDid}/com.onquilt.space.share/{tid}` | `tid` | Isolated per-recipient Space so Alice and Carol never learn about each other's access to Bob's machines. |
| **Community / Org LAN** | `at:space/{groupDid}/com.onquilt.space.community/{skey}` | `any` | Paired with `opensocial.group` (or an Org DID). Members publish opted-in devices to their own PDS within the Space. |
| **Gateway Space** | `at:space/{gwDid}/com.onquilt.space.gateway/self` | `literal:self` | Coordinates public ingress routes and subdomain leases with a Bandwidth Provider. |

### 3.2 Core Wire Record Schemas

#### `com.onquilt.device` (Authored by Device Owner)
Published inside each Space where the device should be reachable. **Never includes live NAT/public IP addresses**—only stable `homeRelays` and rich service descriptors for discovery.

```jsonc
{
  "$type": "com.onquilt.device",
  "name": "nas",
  "pqPubKey": "<multibase ML-DSA-65>",
  "irohEndpointId": "<32-byte hex Ed25519>",
  "ipv6": "fd71:7f3b:...",
  "homeRelays": ["https://relay.bob.dev"],
  "lookupSecret": "<base64 32-byte secret>",
  "nostrRelays": ["wss://relay.damus.io", "wss://nos.lol"],
  "services": [
    {
      "name": "photos",
      "label": "Immich Photos",
      "proto": "tcp",
      "port": 443,
      "scheme": "https",
      "path": "/"
    },
    {
      "name": "ssh",
      "label": "Admin SSH",
      "proto": "tcp",
      "port": 22,
      "scheme": "ssh"
    }
  ],
  "epoch": 4,
  "expiresAt": "2026-12-18T00:00:00Z",
  "rootSig": "<ML-DSA-65 sig over canonical DAG-CBOR>"
}
```

#### `com.onquilt.grant` (Compiled & Signed Per-Space Capability)
Grants inbound network access on a target device to a direct DID, a Space, or a **verifier-backed claim predicate**.

```jsonc
{
  "$type": "com.onquilt.grant",
  "targetDevice": "fd71:7f3b:...",
  "subject": {
    "$type": "com.onquilt.grant#subjectPredicate",
    "mode": "all",                          // "all" (AND) | "any" (OR)
    "clauses": [
      {
        "$type": "com.onquilt.grant#verifiedClause",
        "issuer": "did:web:acme.com",
        "claim": "team:eng",
        "maxAgeSecs": 14400
      },
      {
        "$type": "com.onquilt.grant#verifiedClause",
        "issuer": "did:web:mdm.acme.com",
        "claim": "posture:disk-encrypted",
        "maxAgeSecs": 86400
      }
    ]
  },
  "allow": [
    { "proto": "tcp", "ports": [5432, 443] },
    { "proto": "icmpv6" }
  ],
  "direction": "one-way",                   // "one-way" (default) | "mutual"
  "delegate": {
    "allowed": false,
    "maxDepth": 0
  },
  "epoch": 12,
  "expiresAt": "2026-12-12T00:00:00Z",
  "rootSig": "<ML-DSA-65 sig by resource owner's Root Quilt Key>"
}
```

Supported subject clause types:
- `com.onquilt.grant#didClause` — `{ "did": "did:plc:alice..." }` (1:1 user)
- `com.onquilt.grant#spaceClause` — `{ "space": "at:space/did:plc:group/...", "role": "member" }` (any current Space / `opensocial.group` member)
- `com.onquilt.grant#verifiedClause` — `{ "issuer": "did:web:acme.com", "claim": "org.member", "maxAgeSecs": 14400 }` (delegated verifier / SSO claim)

### 3.3 Tailscale-Style Declarative ACL Policy (`com.onquilt.policy`)

Users never need to hand-edit raw `com.onquilt.grant` records. Instead, each user maintains a single human-readable **HuJSON (JSON with comments & trailing commas)** policy file in their Personal Space (`com.onquilt.policy`, editable via CLI, `http://home.quilt`, or GitOps). The local daemon **compiles** this policy—using the user's Root Quilt Key—into isolated, least-privilege `com.onquilt.grant` records published only to the relevant per-peer, community, or gateway Spaces.

```jsonc
{
  // Named aliases for users, Spaces, and verifier-backed org claims
  "groups": {
    "group:family":   ["@mom.bsky.social", "@brother.example.com"],
    "group:coop":     ["space:at:space/did:plc:coop/com.onquilt.space.community/lan"],
    "group:acme-eng": ["verified:did:web:acme.com#team:eng"],
    "group:acme-sre": [
      "verified:did:web:acme.com#team:sre & verified:did:web:mdm.acme.com#posture:disk-encrypted"
    ]
  },

  // Tags applied to your own devices (evaluated locally)
  "tags": {
    "tag:media":   ["nas", "jellyfin"],
    "tag:work":    ["staging-db"],
    "tag:lan-box": ["gaming-pc"]
  },

  // Default-deny, one-way-by-default rules (Tailscale `grants` style)
  "grants": [
    // Your own devices can reach all of your own devices
    { "src": ["me:*"],             "dst": ["me:*"],        "ip": ["*"] },

    // One-way: Family can reach media HTTPS only (server cannot initiate back to family)
    { "src": ["group:family"],     "dst": ["tag:media"],   "ip": ["tcp:443"] },

    // One-way: Anyone verified as Acme Eng can reach staging Postgres
    { "src": ["group:acme-eng"],   "dst": ["tag:work"],    "ip": ["tcp:5432"] },

    // One-way: Co-op LAN members can reach game server UDP + SSH
    { "src": ["group:coop"],       "dst": ["tag:lan-box"], "ip": ["tcp:22", "udp:25565"] },

    // Public Gateway ingress rule (zero-knowledge SNI passthrough)
    {
      "src": ["gateway:@gw.onquilt.com"],
      "dst": ["nas:443"],
      "expose": ["https://photos.alice.com (tls-passthrough)"]
    }
  ],

  // Built-in unit tests validated by `quilt policy check` before compiling & publishing
  "tests": [
    { "src": "@mom.bsky.social", "accept": ["nas:443"], "deny": ["nas:22", "staging-db:5432"] },
    { "src": "verified:did:web:acme.com#team:eng", "accept": ["staging-db:5432"], "deny": ["nas:443"] }
  ]
}
```

**Privacy win of compilation:** Because the full `com.onquilt.policy` stays in Bob's Personal Space and only the compiled slice for each recipient is written to that recipient's Share Space, `@mom.bsky.social` never sees Bob's work rules or Acme grants.

### 3.4 Built-In One-Way Sharing & Stateful Firewall Semantics

**One-way access is the strict default** at both the ACL and packet layers:

1. **Asymmetric Policy Evaluation:** When Bob grants Alice `nas:443`, only Bob's NAS authorizes new inbound flows from Alice. Alice's laptop holds **zero** inbound grants for Bob.
2. **Stateful IPv6 `conntrack` on Every Daemon:** Although the underlying QUIC tunnel carries IPv6 datagrams in both directions once established, every daemon maintains a lightweight 5-tuple connection tracker (`src_ip, dst_ip, proto, src_port, dst_port`):
   - **Outbound flows** initiated by Alice to `nas.bob.quilt:443` insert a stateful entry allowing return packets (`SYN-ACK`, established `TCP`/`UDP` replies, `ICMPv6` errors) back into Alice's TUN.
   - **Unsolicited inbound packets** from `nas.bob.quilt` (e.g., if Bob's NAS is compromised and tries to open `TCP:22` or scan Alice's laptop) match neither `conntrack` nor an inbound grant on Alice—and are **silently dropped before reaching Alice's OS**.
3. **Peer-to-Peer Isolation:** Sharing `nas` with 20 friends in separate Share Spaces (or with `direction: "one-way"` in a Community Space) gives none of those 20 peers routes or grants to each other.
4. **Opt-In Mutual / Bidirectional Mesh:** Mutual access happens naturally whenever both peers grant each other (or both opt devices into a Community Space rule with `"direction": "mutual"`).

---

## 4. Delegated Authorization, Verifiers & Org SSO

This layer decouples **identity verification** (who belongs to an organization, team, university, or passes device posture) from **resource ownership** (who controls a server's firewall), enabling zero-roster group sharing and cross-org B2B access without merging networks.

### 4.1 Verifier Issuers (`did:web` / `did:plc`)

Any organization or trust provider can act as a Verifier by publishing a `#quilt_verifier` **ML-DSA-65** verification method in its DID Document (e.g., `https://acme.com/.well-known/did.json`) plus an optional `com.onquilt.verifier` service record:

```jsonc
{
  "$type": "com.onquilt.verifier",
  "issuer": "did:web:acme.com",
  "pqVerifyKey": "<multibase ML-DSA-65>",
  "authEndpoint": "https://quilt-sso.acme.com/oidc/start",
  "statusListUrl": "https://quilt-sso.acme.com/revocations.cbor",
  "supportedClaims": ["org.member", "team:*", "dept:*"],
  "defaultTtlSecs": 14400
}
```

Using `did:web:acme.com` anchors trust directly to DNS/TLS ownership of `acme.com`. Examples of verifiers:
- **Enterprise SSO Bridge:** Bridges Okta, Microsoft Entra ID, Google Workspace, or SAML/OIDC groups to short-lived `com.onquilt.attestation` credentials.
- **University / Community SSO:** Shibboleth/OIDC `.edu` or GitHub Org membership verifiers.
- **Device Posture Attestor:** Local MDM / TPM agent asserting `posture:disk-encrypted`, `posture:os-current`, or `posture:hardware-key`.
- **Public Verification Adapters:** Optional compatibility bridge allowing policies to honor public `app.bsky.graph.verification` records (from chosen trusted verifier DIDs) or `badge.blue` CID-first attestations for non-sensitive public groups.

### 4.2 Verifiable Attestation Format (`com.onquilt.attestation`)

When Alice authenticates with Acme's SSO Bridge (proving both her Okta session *and* possession of her ATProto DID / `rootKeyHash`), Acme mints a short-lived, holder-bound PQ attestation:

```jsonc
{
  "$type": "com.onquilt.attestation",
  "jti": "019b1e3a-...",                    // unique ID for instant revocation
  "issuer": "did:web:acme.com",
  "subjectDid": "did:plc:alice...",
  "subjectRootKeyHash": "<BLAKE3 hash of Alice's Root Quilt Key>",
  "subjectDeviceIpv6": null,                // optional: bind to one specific device (for posture)
  "claims": ["org.member", "team:eng", "team:sre"],
  "issuedAt": "2026-12-11T14:00:00Z",
  "expiresAt": "2026-12-11T18:00:00Z",      // short TTL (1–8h) auto-renewed by daemon
  "issuerSig": "<ML-DSA-65 sig by did:web:acme.com #quilt_verifier>"
}
```

#### Privacy-Preserving Storage & Presentation
- **Private Mode (Default for Org SSO):** Attestations are **never written to the public ATProto repo**. They are stored locally on Alice's device (or synced encrypted inside her Personal Space) and presented *selectively* inside the encrypted `/quilt/v1` QUIC control stream only to peers whose grants require them. This keeps org charts, employee rosters, and team memberships completely off public infrastructure.
- **Public Mode (Opt-In):** For public affiliations (e.g. OSS maintainers), issuers may also publish attestations to a public repo or inline via `badge.blue`-style signatures.

### 4.3 Discovery & Admission for Organization-Wide Shares

Two patterns cover both internal corporate networks and external B2B sharing:

1. **Internal Org Network (Org Space + SCIM Sync):**
   - Acme operates a private Org Space (`at:space/did:web:acme.com/com.onquilt.space.community/org`).
   - Acme's SSO/SCIM Bridge automatically admits active employees' DIDs to the Space and removes departed employees immediately.
   - Any employee shares internal services by writing a `com.onquilt.device` + `com.onquilt.grant` (e.g., `claim: "team:eng"`) into the Org Space. Every employee's daemon discovers the machine via `jetstream-spaces`, and the target machine enforces the exact claim locally.
2. **External / Cross-Org Sharing (Verifier-Gated Share Space):**
   - A contractor (`did:plc:bob`) who is **not** in Acme's Org Space can share `staging.bob.quilt` with *anyone at Acme* by creating a Space (`at:space/{bobDid}/com.onquilt.space.share/{tid}`) whose admission rule accepts any DID presenting a valid `did:web:acme.com` (`org.member`) attestation—distributed via an invite link (`quilt://share/...`) or public discovery stub.
   - When an Acme engineer opens the link, their daemon presents the Acme attestation to Bob's Space host to fetch `staging.bob.quilt`'s device metadata, then presents the same attestation end-to-end during the QUIC handshake.

### 4.4 Sub-Delegation & Anti-Escalation Rules (UCAN-Style)

When a grant sets `delegate.allowed = true` (e.g., a server owner delegates access administration to a team lead or automated IT bot):
1. **Strict Attenuation:** Every child grant MUST specify a subset of the parent grant's `(ports, protocols, targetDevice)` and an `expiresAt <= parent.expiresAt`. Any widening invalidates the chain.
2. **Chain Presentation:** The connecting peer presents the full ordered chain `[owner_grant → delegate_grant → attestation(s)]` on Stream 0; the target machine verifies every signature back to its own `root_key`.
3. **Bounded Depth:** Default `maxDepth = 0` (no sub-delegation); maximum protocol-permitted depth is `3`.
4. **Revocation:**
   - **Short TTLs** (1–8h for SSO attestations) bound offline exposure.
   - **Immediate Online Revocation:** Issuers publish a compact signed **Status List** (bitstring/bloom + `jti` revocations over HTTPS or Space stream) cached every 60s by daemons, and SCIM hooks immediately drop Space membership + terminate active QUIC sessions.

---

## 5. Discovery Waterfall & Shared Blinded Envelope

To eliminate single points of failure while keeping the happy path instantaneous, daemons resolve peers in strict waterfall order using **one unified blinded format** across backup resolvers.

### 5.1 Built-In Resolution Order

| Tier | Resolver | Trigger | Typical Latency | Notes |
| :--- | :--- | :--- | :--- | :--- |
| **0** | **Local Cache + LAN mDNS** | Always | `0–5 ms` | Zero internet required on same LAN; reuses active/cached relays. |
| **1** | **ATProto Space Cache** | In-memory (`jetstream-spaces`), HTTPS refresh on miss | `0–150 ms` | Primary global truth; zero extra traffic on happy path. |
| **2** | **Blinded Nostr (WSS 443)** | Only if Tier 0/1 relay fails or PDS is unreachable | `150–400 ms` | Pierces strict hotel/corporate firewalls (TCP 443); survives PDS outages. |
| **3** | **Blinded Mainline DHT (BEP 44)** | Parallel with Tier 2 or after Nostr timeout | `1–4 s` | Zero-server last resort; works if both PDS and Nostr relays are dead. |

### 5.2 Unified Blinded Envelope (DHT & Nostr)

Every device shares its 32-byte `lookup_secret` only inside authorized Spaces and publishes the same ~120-byte encrypted blob to backup resolvers:

```text
epoch      = floor(unix_time / 21600)                     # 6-hour rotating epochs (query epoch & epoch-1)
enc_key    = BLAKE3("quilt-enc-v1"  || lookup_secret || epoch)
plaintext  = CBOR({ relay_urls, seq, issued_at, dev_pq_sig })
ciphertext = XChaCha20-Poly1305(enc_key, nonce, plaintext)
```

- **Mainline DHT (BEP 44):** Derive epoch Ed25519 keypair from `BLAKE3("quilt-dht-v1" || lookup_secret || epoch)`; publish `ciphertext` as mutable item. DHT peers observe only opaque bytes under rotating random keys.
- **Nostr (`kind: 30078`):** Publish replaceable event signed by an ephemeral key with tag `["d", hex(BLAKE3("quilt-nostr-v1" || lookup_secret || epoch))]` and `content = base64(ciphertext)` to 2–3 default WSS relays.
- **Freshness & Revocation:** Monotonic `seq` prevents rollback/replay across tiers. Rotating `lookup_secret` on revocation blinds removed peers from tracking future relay migrations.

### 5.3 Default Publishing Policy

- **All Devices (Desktop, Server, Mobile):** Publish to **ATProto Spaces** (on home relay change only) + **Blinded Nostr** (every 6h or on relay change).
- **Desktops / Servers (Default On); Mobile / Corporate `stealth_mode` (Default Off):** Also republish to **Blinded Mainline DHT** every ~60 min (respecting BEP 44's ~2h TTL while avoiding mobile battery drain and corporate UDP BitTorrent IDS alerts).

---

## 6. Transport, PQ Handshake & Self-Hosted Relay Auth

### 6.1 Wire Protocol (`/quilt/v1` over Iroh QUIC)

1. **QUIC Connection:** Dial peer's `(irohEndpointId, homeRelay)` via Iroh with **`X25519MLKEM768`** (`tls-aws-lc-rs`) enabled and preferred. Iroh transiently dials the callee's home relay (even if not in the caller's `RelayMap`), coordinates NAT hole-punching, upgrades to direct UDP, and drops unused foreign relay connections after 60s.
2. **Stream 0 — Mutual PQ Auth & Capability Exchange:** Before forwarding any IPv6 packets to/from TUN, both peers open a bidirectional control stream and exchange:
   - `com.onquilt.device` certificate (root-signed)
   - Authorization bundle: `com.onquilt.grant` chain and/or `com.onquilt.attestation` credential(s)
   - `ML-DSA-65` signature by `dev_pq` over the 32-byte TLS 1.3 exporter value (`export_keying_material("quilt-pq-auth-v1", 32)`)
3. **Local Policy Evaluation:** Each endpoint verifies:
   - `BLAKE3("quilt-v1-node" || peer.pqPubKey)` matches the peer's `fd71::/16` IPv6 address.
   - `dev_pq` signature binds this exact `X25519MLKEM768` session.
   - `rootSig` chains to the peer DID's anchored `com.onquilt.rootKey`.
   - Grant / Space membership / Verifier attestation predicates pass locally.
4. **Data Plane:** Verified IPv6 packets flow over **QUIC Unreliable Datagrams (RFC 9221)** (MTU ~1240 bytes) to avoid TCP-over-TCP congestion collapse. Stream 0 stays open for live lease renewals, attestation refreshes, and instant disconnect notices.

### 6.2 Default `onquilt.com` Relays & Self-Hosted `quilt-edge` Access Control

- **Zero-Config Default:** Fresh installs default to `https://relay.onquilt.com` (multi-region managed `quilt-edge` relays) so users get instant connectivity without provisioning a server.
- **1-Command Self-Hosting (`quilt-edge`):** Any user or org can switch to their own VPS relay (`quilt relay set https://relay.bob.dev`), propagating the new home relay to all authorized Spaces automatically.
- **Abuse-Free Cross-User Relay Auth:** `quilt-edge` embeds `iroh-relay` (`--features server`) with a custom `AccessControl` implementation:
  1. **Space-Driven Admission:** Subscribes to the owner's Spaces via `jetstream-spaces` and caches all authorized peers' `irohEndpointId`s.
  2. **Verifier Pre-Auth:** Exposes `POST /quilt/relay-admit`: callers matching a verifier-backed grant (e.g., any of 500 Acme engineers) present their `com.onquilt.attestation` and are whitelisted for its remaining TTL.
  3. **Destination Pinning:** Enforces at packet forwarding that **at least one of `{src, dst}` is a registered home endpoint of this relay**, preventing guests from bouncing traffic to third parties.
  4. **Instant Revocation:** Space removal triggers `Clients::disconnect(conn_id)` immediately.

---

## 7. Bandwidth Providers & Public Gateways (Funnels & Exit Nodes)

Any Quilt node with a public IPv4/IPv6 can act as a **Bandwidth Provider**, offering **Public Ingress (Funnel)** and/or **Egress (Exit Node)** services. Quilt ships with a default `gw.onquilt.com` gateway out of the box alongside full self-hosted, co-op, and permissionless paid providers in v1.

### 7.1 Gateway Manifest & Route Records

- **`com.onquilt.gateway` (on Gateway's PDS):** Advertises base domain (`gw.onquilt.com` or `gw.coop.net`), regions, supported modes (`ephemeral`, `scoped-subdomain`, `flat-subdomain`, `custom-domain`, `raw-tcp`, `exit-node`), TLS policies, admission model, and Cashu/Lightning pricing.
- **`com.onquilt.subdomainLease` (on Gateway's PDS, `rkey = <slug>`):** Authoritative, collision-free flat subdomain lease (`photos.gw.onquilt.com` → `{ ownerDid, expiresAt }`).
- **`com.onquilt.ingress` (on User's PDS inside Gateway Space):**
  ```jsonc
  {
    "$type": "com.onquilt.ingress",
    "hostname": "blog.alice.com",
    "gatewayDid": "did:plc:gw...",
    "targetDevice": "fd71:7f3b:...",
    "targetPort": 443,
    "mode": "tls-passthrough",              // "tls-passthrough" | "http-terminate" | "raw-tcp"
    "proxyProtocol": "v2",
    "rootSig": "<ML-DSA-65 sig by Alice's Root Quilt Key>"
  }
  ```

### 7.2 Three Hostname Modes

1. **Ephemeral Random Subdomain (`otter-9f2a.gw.onquilt.com`):** Allocated over `/quilt/gateway/v1` control stream using the gateway's wildcard cert; no PDS write required; expires when tunnel closes.
2. **Persistent PDS-Registered Subdomain:**
   - *User-scoped (`app.alice.gw.onquilt.com`):* Collision-free; claimed directly by writing `com.onquilt.ingress`.
   - *Flat (`photos.gw.onquilt.com`):* Claimed via unique `rkey` `com.onquilt.subdomainLease` on the gateway's PDS.
3. **Custom Domain (`https://blog.alice.com`) with DNS Anti-Hijacking:**
   - User points `CNAME`/`A`/`AAAA` to one or more gateways (enabling multi-provider HA failover).
   - User publishes `TXT _quilt-ingress.blog.alice.com` = `"v=1 did=did:plc:alice... gw=did:plc:gw1,did:plc:gw2"`. Gateways reject any `com.onquilt.ingress` whose signer DID does not match the DNS TXT record.

### 7.3 Zero-Knowledge TLS (`TLS-ALPN-01` SNI Passthrough)

- **`tls-passthrough` (Default for Custom Domains):** Gateway inspects only TLS SNI and forwards raw encrypted bytes over PQ Iroh to the origin device. The origin daemon completes Let's Encrypt **`TLS-ALPN-01`** directly through port 443 (and optionally `HTTP-01` forwarded on port 80), keeping the TLS private key exclusively on the user's machine. Untrusted or paid gateways cannot inspect or tamper with HTTPS traffic.
- **`http-terminate` (Default for Wildcard Subdomains / Opt-In):** Gateway terminates TLS and reverse-proxies HTTP over the encrypted Quilt tunnel to a plain local HTTP port (e.g. `localhost:3000`).

### 7.4 v1 Gateway Tiers & Nostr + Cashu/Lightning Bandwidth Marketplace

All three operator tiers speak the same `/quilt/gateway/v1` control protocol in v1:

1. **Default (`gw.onquilt.com`) & Self-Hosted / Co-op Gateways:**
   - Restricted via invite-only or `opensocial.group` Spaces; social accountability handles abuse with zero billing overhead.
2. **Permissionless Paid Bandwidth Providers (Nostr + Cashu / Lightning — Built Into v1):**
   - **Discovery (Nostr NIP-99 `kind: 30402`):** Operators publish signed classified listings tagged `["t", "quilt-gateway"]` containing their `com.onquilt.gateway` manifest, regions, `satsPerGb`, `satsPerSubdomainDay`, `freeTierMb`, and accepted `cashuMints`. `quilt gateways` browses live providers by latency, region, and price.
   - **Streaming Micropayment Protocol (`/quilt/gateway/v1`):**
     1. Client dials provider over PQ Iroh—zero signup, zero KYC, zero credit card.
     2. Client attaches a **Cashu ecash token** (NUT-00/NUT-04 bearer-blinded) or requests a **BOLT11 Lightning invoice** for a small prepaid slice (`minSliceSats`, e.g., 50–100 sats).
     3. Provider swaps/redeems the Cashu token immediately at its mint (~50ms, zero on-chain fees), opens the requested ingress funnel or exit-node session, and streams live `UsageTick { bytes_in, bytes_out, sats_remaining }` frames.
     4. Client automatically streams top-up Cashu slices before balance hits zero—capping counterparty risk on both sides to a few cents at any instant.
- **Unified `quilt-edge` Binary:** Bundles **(1) Self-Hosted Iroh Relay**, **(2) Public Ingress Gateway (all 3 domain modes + TLS passthrough)**, **(3) Exit Node**, and **(4) Cashu/Lightning metering** into one container deployable on any $4 VPS or alongside an independent PDS.

---

## 8. MagicDNS, Service Discovery & OS Integration

### 8.1 MagicDNS (`.quilt`)

Every daemon (`quiltd`) runs a local split-DNS stub resolver on `fd71::53` (registered with macOS `/etc/resolver/quilt`, Linux `systemd-resolved`, and Windows NRPT) supporting **`AAAA`**, **`SRV`**, **`TXT`**, and reverse **`PTR`** (`ip6.arpa`) records—with zero central DNS server.

#### Naming Hierarchy & Short Aliases

| Scope | Canonical FQDN | Short Alias / Search Domain | Example |
| :--- | :--- | :--- | :--- |
| **Own Devices** | `<device>.me.quilt` | Bare `<device>` (OS search domain `me.quilt`) | `ssh nas` → `nas.me.quilt` |
| **1:1 Friend Shares** | `<device>.<handle>.quilt` | `<device>.<short-handle>.quilt` (when unambiguous locally) | `jellyfin.bob.quilt` |
| **Service Subdomains** | `<service>.<device>.<scope>.quilt` | `AAAA` + `_<scheme>._<proto>` `SRV` + `TXT` metadata | `photos.nas.bob.quilt` |
| **Community / Org Spaces** | `<device>.<slug>.group.quilt` | Bare `<device>` for pinned Spaces (e.g. work org) | `staging.acme.group.quilt` |
| **Canonical Crypto Name** | `<base32-node-id>.id.quilt` | Immutable (survives handle or group renames) | `k7q3...m2a.id.quilt` |
| **Local Portal** | `home.quilt` | Resolves to `fd71::1` (local-only daemon UI) | `http://home.quilt` |

#### Collision Handling & Browser HTTPS
- **No Silent Hijacking:** If two friends share a short alias (`bob.bsky.social` and `bob.dev`), `quiltd` refuses to guess `nas.bob.quilt`, requires the full handle (`nas.bob.bsky.social.quilt`) or user-pinned nickname, and flags the collision in `quilt ls`.
- **Reverse DNS (`PTR`):** Every known `fd71::/16` address resolves back to its primary `.quilt` name so `traceroute6`, `ss`, logs, and `tcpdump` display human-readable peers.
- **Zero-Warning Browser TLS (`quilt trust-ca`, Opt-In):** Users can optionally trust a per-device local root CA (`quilt trust-ca`). `quiltd` acts as a transparent TLS frontend for `https://<service>.quilt` and mints short-lived leaf certs **only after verifying the remote peer's `ML-DSA-65` identity over PQ Iroh**—giving browsers a clean HTTPS lock without leaking private hostnames to public Certificate Transparency logs.

### 8.2 Share Inbox & "What Can I Access?" Discovery

1. **Share Inbox & Invites (`com.onquilt.shareInvite`):**
   - When Bob compiles a grant for Alice, Bob's daemon sends a lightweight Space invite (via ATProto Spaces membership notification, or an encrypted Nostr NIP-59 DM for stealth shares) containing the Space URI, sharer DID, device name, and service summary.
   - Alice's daemon surfaces pending shares in the tray/CLI (`quilt inbox`) with configurable auto-accept rules: auto-accept inside joined Community/Org Spaces; prompt (`Accept / Mute / Block`) for new 1:1 shares (with optional "Auto-accept mutuals").
2. **Unified Live Service Catalog:**
   - **`quilt ls` / `quilt services` (CLI):** Lists reachable devices and services grouped by `Me`, `Friends`, `Communities`, and `Orgs`, showing FQDN, IPv6, allowed ports, direction (`one-way` / `mutual`), live connectivity (`direct UDP 14ms` / `relayed` / `offline`), and clickable URLs.
   - **`http://home.quilt` (Built-In Local Web Portal on `fd71::1`):** Zero-setup local dashboard built into `quiltd` with tabs for **Shared With Me**, **My Devices**, **Policy & Sharing** (HuJSON editor + `quilt policy check`), and **Public Funnels & Bandwidth Providers**.
   - **Local OS Service Browsing (DNS-SD):** Optionally re-advertises discovered `.quilt` services locally over Bonjour/Avahi (`_quilt._tcp.local`, `_smb._tcp`, `_http._tcp`).

### 8.3 Target Platforms, Pure-IPv6 Wire & Local IPv4 Bridge

- **v1 Primary Targets (macOS & Linux):** Native `tun-rs` IPv6 interface (`fd71::/16`, `fd72::/16`) + MagicDNS stub resolver on `fd71::53`.
- **Pure IPv6 on the Wire + Local-Only Legacy IPv4 Bridge:** Quilt carries **zero IPv4 packets or global IPv4 IPAM on the overlay**. For legacy IPv4-only apps or Docker containers, `quiltd` offers an opt-in local-only IPv4/SOCKS5 bridge (mapping local `127.x.y.z` / SOCKS5 targets to remote `.quilt` IPv6 peers cleanly on the local machine).
- **Rootless / Mobile Ready (Post-v1):** The exact same local SOCKS5/HTTP proxy + embeddable Rust/WASM connector lets iOS/Android apps and unprivileged containers join Quilt without fighting the OS single-VPN-slot limit.

---

## 9. Security Threat Model Summary

| Threat | Mitigation |
| :--- | :--- |
| **Harvest Now, Decrypt Later (Quantum)** | Hybrid `X25519MLKEM768` QUIC key exchange on all connections, even over untrusted relays. |
| **Quantum Impersonation / MITM** | `ML-DSA-65` Root Key + Device Key + TLS exporter binding; Ed25519/DHT never trusted for auth. |
| **Compromised Shared Server Probing Clients** | One-way-by-default stateful IPv6 `conntrack` drops all unsolicited inbound flows from shared peers. |
| **Compromised or Malicious PDS / Space Host** | Cannot forge `rootSig` on grants/devices; Passkey PRF wraps `keyBackup`; short TTLs bound revocation suppression. |
| **Malicious / Curious Paid Bandwidth Gateway** | `tls-passthrough` + `TLS-ALPN-01` keeps HTTPS E2EE to origin; `TXT _quilt-ingress` prevents domain hijacking; streaming Cashu slices cap financial risk to cents. |
| **Compromised / Fired Org Employee** | SCIM removes from Org Space immediately + short SSO attestation TTL (1–8h) + signed Status List revocations. |
| **DHT / Nostr Metadata Scraping** | 6-hour rotating blinded keys + AEAD-encrypted payloads using private `lookup_secret`; PDS Space is primary so backups only fire on failure. |
| **Self-Hosted Relay Abuse** | Space-driven `AccessControl` + verifier pre-auth + strict `{src or dst == home_node}` forwarding filter. |

---

## 10. v1 Reference Implementation Milestones (Rust)

- **Milestone 1 — PQ Cross-Relay IPv6 Core (`quilt-core`, `quiltd`, `quilt-edge`, `quilt`):**
  - `ML-DSA-65` Root & Device keys + `BLAKE3` → `fd71::/16` derivation.
  - Iroh `X25519MLKEM768` + `/quilt/v1` Stream 0 PQ exporter handshake.
  - macOS & Linux `tun-rs` IPv6 datagram forwarding + stateful one-way `conntrack` + local SOCKS5/IPv4 bridge.
  - Cross-relay dialing between two independent `quilt-edge` relays (default `relay.onquilt.com` + self-hosted).
- **Milestone 2 — ATProto Spaces, HuJSON ACLs, Blinded Fallback & MagicDNS:**
  - ATProto OAuth (`space:com.onquilt.*`), `jetstream-spaces` sync, Passkey PRF `com.onquilt.keyBackup`.
  - Tailscale-style HuJSON `com.onquilt.policy` compiler + `quilt policy check`.
  - Built-in waterfall resolver (`mDNS → Space → Blinded Nostr → Blinded Mainline DHT`).
  - MagicDNS (`fd71::53`), `quilt ls`, `quilt inbox`, and `http://home.quilt` local portal.
- **Milestone 3 — Delegated Org SSO & Public Gateways (Co-op + Nostr/Cashu):**
  - `com.onquilt.attestation` verification + sample `did:web` OIDC SSO Bridge + UCAN-style grant chains.
  - `quilt-edge` Public Gateway: ephemeral subdomains, PDS-registered subdomains (`com.onquilt.subdomainLease`), DNS-validated custom domains (`TXT _quilt-ingress` + zero-knowledge `TLS-ALPN-01` SNI passthrough).
  - Nostr `kind: 30402` provider discovery + Cashu/Lightning streaming micropayments over `/quilt/gateway/v1` (ingress funnels + exit nodes).
