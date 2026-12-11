## Design Goals & Core Invariants

> **Draft status.** This working draft includes proposed changes to community sharing, relay migration and application isolation. The wire protocol is provisional. See `docs/protocol-decisions.md` and `docs/community-spaces.md` for implementation details and `docs/spec-review.md` for the original review.

1. **One Permanent Overlay Per Device (Zero Network Switching):** Every node derives a stable IPv6 address from its post-quantum public key. You stay on your own Quilt overlay permanently while stitching in arbitrarily many 1:1 shares, community networks, and organizations simultaneously.
2. **Heterogeneous Relays (No Shared Relay Map):** Default `onquilt.com` relays (`https://relay.onquilt.com`) provide zero-config onboarding out of the box, while any user or community can swap to a self-hosted `quilt-edge` relay with a single config change. Callers transiently dial the callee's home relay solely to coordinate hole-punching and fallback—never forcing peers onto the same relay or network.
3. **Post-Quantum Confidentiality & Authentication Today:** Transport uses hybrid `X25519MLKEM768` (mitigating Harvest Now, Decrypt Later immediately); peer and grant authentication use `ML-DSA-65` bound to the TLS 1.3 exporter secret.
4. **Untrusted Infrastructure by Default:**
   - **PDS / Space Hosts** transport ACLs and discovery hints but never hold the user's Root Quilt Key and cannot forge access grants.
   - **Relays & DHT/Nostr Nodes** see only end-to-end encrypted payloads and blinded rotating lookup envelopes.
   - **Public Gateways (Bandwidth Providers)** default to SNI passthrough for custom domains so even paid anonymous third-party gateways cannot decrypt HTTPS traffic.
5. **Default-Deny & One-Way by Default:** Accepting a shared service never opens inbound access back to your device, and sharing a server with 20 peers never lets those peers probe each other.
6. **Composable Social & Organizational Trust:** Authorization spans 1:1 personal shares, `opensocial.group` [[OPENSOCIAL-GROUP]] communities, and trusted third-party verifiers (e.g., corporate OIDC/SAML SSO, university `.edu` SSO, GitHub orgs, and device-posture attestors).

---

## Cryptographic Identity, Key Custody & IPv6 Addressing

### Key Hierarchy

| Key | Algorithm | Storage | Responsibility |
| :--- | :--- | :--- | :--- |
| **ATProto Identity (`#atproto`)** | `secp256k1` / `P-256` | PDS / PLC / `did:web` | Owns DID, handle, ATProto repo & Space credentials. |
| **Root Quilt Key (`root_key`)** | `ML-DSA-65` | Local OS keychain + Passkey PRF encrypted backup (`com.onquilt.keyBackup`) | Signs device certificates, access grants, and ingress routes. **Never stored in plaintext on a PDS.** |
| **Device PQ Identity (`dev_pq`)** | `ML-DSA-65` | Per-device TPM / Keychain | Canonical node identity; signs TLS session exporter proofs and blinded discovery envelopes. |
| **Device Routing Handle (`iroh_id`)** | `Ed25519` | Per-device | Iroh `EndpointId` used strictly for QUIC transport bootstrapping and relay routing. Never trusted alone for authorization. |
| **Device Lookup Secret (`lookup_secret`)** | 32-byte CSPRNG | Device + shared inside authorized Spaces | Derives rotating blinded DHT/Nostr keys and AEAD keys for fallback relay discovery. Rotated on peer revocation. |

### Anchoring Root Quilt Key to an ATProto DID

Each account publishes one public anchor record in its public ATProto repository:

- **Collection:** `com.onquilt.rootKey`, **`rkey`:** `self`
- **Fields:**
  - `algorithm` (`ml-dsa-65`)
  - `pqPubKey` (multibase `ML-DSA-65` public key)
  - `rootKeyHash` (`BLAKE3("quilt-v1-root" || pqPubKey)`)
  - `didBindingSig` (`ML-DSA-65` signature over `"quilt-v1-did-bind:" || did || createdAt`)
  - `createdAt` (ISO 8601 datetime)

Because the record resides in the user's authenticated ATProto repository *and* contains a self-signature by `pqPubKey` over the DID, both directions of the binding (`DID ↔ Root Quilt Key`) are cryptographically verifiable.

### Deterministic IPv6 Addressing

Quilt uses three local IPv6 prefix conventions within the ULA range [[RFC4193]]. These prefixes have no global reservation. Reject conflicts with local routes and compare full identities before installing a route.

- **Host Addresses (`fd71::/16`, `/128` per device):**
  ```text
  node_id = BLAKE3("quilt-v1-node" || dev_pq_pubkey)        # 32 bytes
  ipv6    = 0xfd71 || node_id[0..14]                        # 112 bits of entropy
  ```
  112 bits of hash entropy provides a birthday collision bound of 2<sup>56</sup> (~7.2 × 10<sup>16</sup> nodes), eliminating centralized IPAM.
- **Reserved Local Service Addresses:**
  - `fd71::1` — Local daemon portal (`http://home.quilt`)
  - `fd71::53` — Local `.quilt` DNS stub resolver
- **Exported Subnets & `4via6` (`fd72::/16`):**
  ```text
  subnet_prefix = 0xfd72 || node_id[0..6] || subnet_id[0..2]   # /80 per exported subnet
  ```
  Map overlapping LANs into separate routes, checking for collisions before installation.
- **Local application addresses (`fd73::/16`).** A synthetic /128 identifies an owner and service in the local connector. An owner-signed binding selects the current host. Never forward this prefix as raw network traffic.

### Root Key Custody & Recovery (`com.onquilt.keyBackup`)

To preserve strict Untrusted-PDS security without forcing seed phrases on everyday users:

1. **Primary Sync & Recovery — WebAuthn Passkey PRF:**
   - On first device setup, `quilt` generates a 32-byte master seed for the `ML-DSA-65` Root Quilt Key, derives a wrapping key via **WebAuthn Passkey PRF** (`HKDF-SHA256(prf_output, prfSalt)`), encrypts the seed with `XChaCha20-Poly1305`, and stores the ciphertext in `com.onquilt.keyBackup` inside the user's Personal Space (`com.onquilt.space.personal/self`).
   - Adding a new laptop simply signs in with ATProto OAuth + taps the user's synced Passkey (iCloud Keychain / 1Password / YubiKey) to unwrap the Root Key locally.
2. **Optional Friend Social Recovery (Shamir Threshold):**
   - Users can opt into `k`-of-`n` (default 2-of-3) Shamir secret-sharing of the Root Key seed, encrypting each share to a chosen friend's PQ key and storing it in that friend's Share Space—allowing full recovery even if all devices and passkeys are lost.
3. **Headless Server Enrollment:**
   - Headless Linux servers do **not** receive the Root Quilt Key; an existing logged-in device signs the server's `com.onquilt.device` cert over a short-lived QR/CLI PAKE enrollment token (limiting blast radius if a server is compromised).

---

## ATProto Spaces Control Plane, Declarative ACLs & One-Way Isolation

Control-plane state lives in non-public **ATProto Spaces** ([[ATPROTO-SPACES]], `at:space/{spaceDid}/{spaceType}/{skey}`) synced via `jetstream-spaces`. Nothing about private devices, shares, or ACLs is broadcast to the public firehose. Formal Lexicon JSON files live under [`lexicons/com/onquilt/`](../lexicons/com/onquilt/).

### Space Modalities

| Modality | Space URI Pattern | `skey` | Purpose |
| :--- | :--- | :--- | :--- |
| **Personal Quilt** | `at:space/{myDid}/com.onquilt.space.personal/self` | `literal:self` | Syncs your own devices, HuJSON policy, Passkey PRF `keyBackup`, and home relays. |
| **1:1 Friend Share** | `at:space/{ownerDid}/com.onquilt.space.share/{tid}` | `tid` | Isolated per-recipient Space so Alice and Carol never learn about each other's access to Bob's machines. |
| **Community / Org LAN** | `at:space/{groupDid}/com.onquilt.space.community/{skey}` | `any` | Paired with `opensocial.group` (or an Org DID). Members opt in individual services. Access follows an owner-approved role and issuer. |
| **Gateway Space** | `at:space/{gwDid}/com.onquilt.space.gateway/self` | `literal:self` | Coordinates public ingress routes and subdomain leases with a Bandwidth Provider. |

### Large community sharing (proposed core profile)

A service owner can grant a role access once, including future members, without publishing a grant per person. The host binds the rule to a specific Space instance, pinned membership authority, immutable role ID, target service and allowed operation. A Space URI, writer listing, catalog entry or sync credential alone never grants network access. Require a new instance and owner approval if a deleted Space is recreated at the same URI.

Communities and organizations issue signed, device-bound credentials lasting up to 24 hours. Refresh active credentials around halfway through their lifetime. Resource hosts verify them locally on each new session and check signed revocations arriving through independent paths. Close affected flows on withdrawal or expiry, even on a direct connection. Local blocks override all grants. Preserve independent valid access.

Clients page through approved listings and connect only to selected services. Do not distribute a complete device inventory, a community-wide traffic key or a separate copy of every grant to every member. See `docs/community-spaces.md` for trust assumptions, scaling experiments and acceptance criteria. Reject legacy clauses missing the pinned instance, issuer lineage or role ID. Never upgrade a previous Space URI into a dynamic audience without owner approval.

### Core Wire Record Schemas

Examples illustrate record structure. Abbreviated keys, addresses and signatures are placeholders, unsuitable for cryptographic tests.

#### `com.onquilt.device` (Authored by Device Owner)
Deliver the descriptor privately to authorized readers. Separate discovery keys and application listings from the minimal certificate used for peer authentication. Home relays are initial routes that a certified device can update.

```json
{
  "$type": "com.onquilt.device",
  "name": "nas",
  "pqPubKey": "<multibase ML-DSA-65>",
  "irohEndpointId": "<32-byte hex Ed25519>",
  "ipv6": "fd71:7f3b:...",
  "homeRelays": ["https://relay.bob.dev"],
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

```json
{
  "$type": "com.onquilt.grant",
  "targetDevice": "fd71:7f3b:...",
  "subject": {
    "$type": "com.onquilt.grant#subjectPredicate",
    "mode": "all",
    "clauses": [
      {
        "$type": "com.onquilt.grant#verifiedClause",
        "issuer": "did:web:acme.com",
        "claim": "team:eng"
      },
      {
        "$type": "com.onquilt.grant#verifiedClause",
        "issuer": "did:web:mdm.acme.com",
        "claim": "posture:disk-encrypted"
      }
    ]
  },
  "allow": [
    { "proto": "tcp", "ports": [5432, 443] },
    { "proto": "icmpv6" }
  ],
  "direction": "one-way",
  "epoch": 12,
  "expiresAt": "2026-12-12T00:00:00Z",
  "rootSig": "<ML-DSA-65 sig by resource owner's Root Quilt Key>"
}
```

The predicate mode `all` requires every clause. The mode `any` requires at least one.

Supported subject clause types:
- `com.onquilt.grant#didClause` — `{ "did": "did:plc:alice..." }` (1:1 user)
- `com.onquilt.grant#spaceClause` — require `space`, `instanceHash`, `issuerLineage` and `roleId`. Resolve and confirm the pins at policy compilation. A display label cannot identify a role.
- `com.onquilt.grant#verifiedClause` — `{ "issuer": "did:web:acme.com", "claim": "org.member" }` (verifier / SSO claim)

### Declarative HuJSON ACL Policy (`com.onquilt.policy`)

Users never need to hand-edit raw `com.onquilt.grant` records. Instead, each user maintains a single human-readable **HuJSON (JSON with comments & trailing commas)** policy file in their Personal Space (`com.onquilt.policy`, editable via CLI, `http://home.quilt`, or GitOps). The local daemon **compiles** this policy—using the user's Root Quilt Key—into isolated, least-privilege `com.onquilt.grant` records published only to the relevant per-peer, community, or gateway Spaces.

```hujson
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

  // Default-deny, one-way-by-default `grants` rules
  "grants": [
    // Your own devices can reach all of your own devices
    { "src": ["me:*"],             "dst": ["me:*"],        "ip": ["*"] },

    // One-way: Family can reach every site on the media HTTPS listener
    { "src": ["group:family"],     "dst": ["tag:media"],   "ip": ["tcp:443"] },

    // One-way: Anyone verified as Acme Eng can reach staging Postgres
    { "src": ["group:acme-eng"],   "dst": ["tag:work"],    "ip": ["tcp:5432"] },

    // One-way: Co-op members can reach the game server over UDP
    { "src": ["group:coop"],       "dst": ["tag:lan-box"], "ip": ["udp:25565"] },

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

### Built-In One-Way Sharing & Stateful Firewall Semantics

**One-way access is the strict default** at both the ACL and packet layers:

1. **Asymmetric Policy Evaluation:** When Bob grants Alice `nas:443`, only Bob's NAS authorizes new inbound flows from Alice. Alice's laptop holds **zero** inbound grants for Bob.
2. **Stateful IPv6 `conntrack` on Every Daemon:** Although the underlying QUIC tunnel carries IPv6 datagrams in both directions once established, every daemon maintains a lightweight 5-tuple connection tracker (`src_ip, dst_ip, proto, src_port, dst_port`):
   - **Outbound flows** initiated by Alice to `nas.bob.quilt:443` insert a stateful entry allowing return packets (`SYN-ACK`, established `TCP`/`UDP` replies, `ICMPv6` errors) back into Alice's TUN.
   - **Unsolicited inbound packets** from `nas.bob.quilt` (e.g., if Bob's NAS is compromised and tries to open `TCP:22` or scan Alice's laptop) match neither `conntrack` nor an inbound grant on Alice—and are **silently dropped before reaching Alice's OS**.
3. **Peer-to-Peer Isolation:** Sharing `nas` with 20 friends in separate Share Spaces (or with `direction: "one-way"` in a Community Space) gives none of those 20 peers routes or grants to each other.
4. **Opt-In Mutual / Bidirectional Mesh.** Each owner signs and enforces their own inbound grant. A `mutual` label can describe a pair of independent grants. One signature can never authorize both directions.

---

## Verifiers & Org SSO

This layer decouples **identity verification** (who belongs to an organization, team, university, or passes device posture) from **resource ownership** (who controls a server's firewall), enabling zero-roster group sharing and cross-org B2B access without merging networks.

### Verifier Issuers (`did:web` / `did:plc`)

Any organization or trust provider can act as a Verifier by publishing a `#quilt_verifier` **ML-DSA-65** verification method in its DID Document (e.g., `https://acme.com/.well-known/did.json`) plus an optional `com.onquilt.verifier` service record:

```json
{
  "$type": "com.onquilt.verifier",
  "issuer": "did:web:acme.com",
  "issuerGeneration": 3,
  "pqVerifyKey": "<multibase ML-DSA-65>",
  "authEndpoint": "https://quilt-sso.acme.com/oidc/start",
  "supportedClaims": ["org.member", "team:*", "dept:*"]
}
```

Resolve `did:web:acme.com` through DNS and HTTPS on first contact. Pin the approved signing key and generation. A manifest alone cannot replace a pin. On rotation, keep accepting withdrawals for any trusted prior generation until its last credential expires. If the issuer can no longer revoke that generation, suspend its credentials. Require explicit reapproval after compromise.

Examples of verifiers:
- **Enterprise SSO Bridge:** Bridges Okta, Microsoft Entra ID, Google Workspace, or SAML/OIDC groups to private `com.onquilt.attestation` credentials.
- **University / Community SSO:** Shibboleth/OIDC `.edu` or GitHub Org membership verifiers.
- **Device Posture Attestor:** Local MDM / TPM agent asserting `posture:disk-encrypted`, `posture:os-current`, or `posture:hardware-key`.
- **Public Verification Adapters:** Optional compatibility bridge allowing policies to honor public `app.bsky.graph.verification` records (from chosen trusted verifier DIDs) or `badge.blue` CID-first attestations for non-sensitive public groups.

### Verifiable Attestation Format (`com.onquilt.attestation`)

When Alice authenticates with Acme's SSO Bridge (proving both her Okta session *and* possession of her ATProto DID / `rootKeyHash`), Acme mints a signed, device-bound attestation:

```json
{
  "$type": "com.onquilt.attestation",
  "jti": "341c9938b540a090d8da79abe956bb306927240a768852007df214aa87fa386d",
  "issuerGeneration": 3,
  "issuer": "did:web:acme.com",
  "subjectDid": "did:plc:alice...",
  "subjectRootKeyHash": "<BLAKE3 hash of Alice's Root Quilt Key>",
  "subjectDeviceIpv6": "fd71:7f3b::1",
  "subjectDeviceKeyHash": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
  "audience": "did:web:staging.example",
  "claims": ["team:eng"],
  "issuedAt": "2026-12-11T14:00:00Z",
  "expiresAt": "2026-12-12T14:00:00Z",
  "issuerSig": "<ML-DSA-65 sig by did:web:acme.com #quilt_verifier>"
}
```

Verify the pinned issuer and generation, identity, certified key hashes, audience, claims and signature. A community credential carries a single `role:<roleId>` claim for an immutable role and uses the Space instance digest as its audience. Require a fresh device signature over the credential digest, authenticated session, challenge, target, service and operation. Reject future issue times, nonpositive lifetimes, lifetimes above 86,400 seconds and known revocations. Respect earlier device, policy, issuer and upstream deadlines. Keep sensitive posture claims on their own shorter deadline.

Use a fresh random 32-byte `jti` per issuance, encoded as lowercase hexadecimal. Register all unexpired IDs before releasing their credentials. Recheck current eligibility before renewing. Never extend validity from cache reads, a reconnect or a failed renewal. The credential expiry does not end membership.

#### Privacy-Preserving Storage & Presentation
- **Private Mode (Default for Org SSO):** Attestations are **never written to the public ATProto repo**. They are stored locally on Alice's device (or synced encrypted inside her Personal Space) and presented *selectively* inside the encrypted `/quilt/v1` QUIC control stream only to peers whose grants require them. This keeps org charts, employee rosters, and team memberships completely off public infrastructure.
- **Public affiliations.** A public badge can inform a trusted bridge. It cannot substitute for a private, audience-bound network proof.

### Distributed revocation (`com.onquilt.revocation`)

When a role is lost or a device is withdrawn, stop affected issuance and queue every affected live ID in the same commit, including overlapping renewals. The authority signs batches in a separate signature domain. The following example withdraws Alice's credential above.

```json
{
  "$type": "com.onquilt.revocation",
  "issuer": "did:web:acme.com",
  "issuerGeneration": 3,
  "audience": "did:web:staging.example",
  "sequence": 42,
  "issuedAt": "2026-12-11T19:00:00Z",
  "revokedIds": ["341c9938b540a090d8da79abe956bb306927240a768852007df214aa87fa386d"],
  "issuerSig": "<ML-DSA-65 signature by the pinned issuer>"
}
```

Sign the canonical unsigned record, including its type. Scope sequences to issuer, key generation and audience. Verify all fields and the signature before applying the 1–512 sorted, unique IDs. Treat both credentials and revocations as private inner records. Encrypt before Space, peer or mirror delivery. Nostr can carry encrypted copies and blinded DHT references can point to them. Only the issuer can authorize a withdrawal. A carrier can neither sign nor reverse one.

A synchronized host stores the owner rules, issuer pins, revoked IDs and sync cursor durably. Merge verified withdrawals even out of order, recheck live access on receipt, repair gaps and never erase a denial on replay. Retain denials for the full maximum lifetime after removal plus clock margin. Rebuild from a trusted baseline if state is lost. See `docs/community-spaces.md` for recovery and acceptance tests.

**Outage behavior.** Existing members with a valid credential can open, reconnect or keep using services on a synchronized host without an issuer round trip. A fully isolated host can miss a removal until credential expiry, at most 24 hours after authoritative removal. Local revocation still works. Never widen old five-minute authorizations silently. A longer window requires owner approval.

### Discovery & Admission for Organization-Wide Shares

Two patterns cover both internal corporate networks and external B2B sharing:

1. **Internal Org Network (Org Space + SCIM Sync):**
   - Acme operates a private Org Space (`at:space/did:web:acme.com/com.onquilt.space.community/org`).
   - Acme’s SSO/SCIM bridge updates the membership authority. Track upstream synchronization delay separately from the issuer’s withdrawal deadline.
   - A service owner publishes a scoped listing and authorizes a role such as `team:eng` locally. Clients query relevant listings on demand. The target checks the current role and grants only the requested service.
2. **External / Cross-Org Sharing (Verifier-Gated Share Space):**
   - Bob can publish a discovery link for his staging service to Acme employees. The URL conveys no authority. Require a valid Acme claim with the correct audience for each relying party. Use separate proofs for the catalog and the target.

### Direct sharing and community roles

A direct grant belongs to the named recipient. Only the resource owner can change its audience. Reject recipient-issued grants and unsupported authorization fields even if a generic record validator accepts them.

**Community roles are the only way to delegate audience management.** The owner shares a service once with a pinned Space role. The community's existing membership system decides who can add or remove holders of that role. Quilt verifies current role proofs. Changing the roster changes who qualifies for every service shared with that role. It cannot change an owner's service, operations or expiry.

For example, a coach may manage Players while only Players can open the game. Coaches need their own access to play. Removing a coach's management role stops future edits without removing existing players. See `docs/community-spaces.md` for enforcement and withdrawal rules.

---

## Discovery Waterfall & Blinded Updates

Prefer authenticated sessions and cached routes, then authorized Space updates. Optional private LAN lookup, blinded Nostr and Mainline DHT provide alternate paths. Start Mainline after a short Nostr head start or immediately on failure. Allow independent controls for publishing and reading. Disabling public discovery must also suppress public lookups. Explain that operators can observe timing and network metadata.

Distribute a device-signed directory privately, including pinned device and endpoint, audience, relay table, reader secret and rotating public writer keys. Only the device holds the private writers. A compact encrypted BEP 44 hint selects known relays.

**New relay during a PDS outage.** Authorize the certified device to sign a new location. Publish a versioned, encrypted ML-DSA-65 manifest binding the endpoint, device, audience, generation, increasing revision, URLs and validity. Nostr or peer caches can carry the complete ciphertext. Mainline uses a small authenticated pointer to bounded immutable chunks. Check the complete digest and device signature before adopting any new route. Enforce local destination policy and verify the peer again after dialing. Never change identity or permissions from a location hint.

A valid cached lookup slot and some reachable copy are still required. If the calendar expires, recover through an authenticated channel. See `docs/protocol-decisions.md` for encoding, replay protection, refresh intervals and the limits of the tested fixture.

---

## Transport, PQ Handshake & Self-Hosted Relay Auth

### Wire Protocol (`/quilt/v1` over Iroh QUIC)

1. Require `X25519MLKEM768`. The caller may reach the destination through a different home relay. Refuse fallback to a classical-only session.
2. The initiator opens bidirectional Stream 0. Verify both root-certified devices, routing keys and role-specific ML-DSA-65 proofs over the session exporter and handshake transcript before forwarding traffic.
3. The target checks the exact requested operation against its current owner rule. Bind claim presentations to this session, challenge, resource and requesting device. Authentication alone grants no reverse access.
4. Use authenticated streams for applications. For packet mode use a 1,280-byte TUN MTU and QUIC DATAGRAMs [[RFC9221]] with a 12-byte header. Respect the negotiated budget. Use the bounded two-piece format from `docs/protocol-decisions.md` or decline packet mode. Keep Stream 0 open for proof renewal and withdrawals.

### Default and self-hosted relays

The proposed default relay can be replaced using `quilt relay set https://relay.bob.dev`. Publish the new location to authorized readers. For private relays use a short-lived ticket bound to the guest routing key and exact destination. Enforce destination, quotas and expiry at forwarding time. A connection admission hook alone cannot enforce that restriction. The service host remains responsible for access on every path, including direct connections.

---

## Bandwidth Providers & Public Gateways (Funnels & Exit Nodes)

Any Quilt node with a public IPv4/IPv6 can act as a **Bandwidth Provider**, offering **Public Ingress (Funnel)** and/or **Egress (Exit Node)** services. Quilt ships with a default `gw.onquilt.com` gateway out of the box alongside full self-hosted, co-op, and permissionless paid providers in v1.

### Gateway Manifest & Route Records

- **`com.onquilt.gateway` (on Gateway's PDS):** Advertises base domain (`gw.onquilt.com` or `gw.coop.net`), regions, supported modes (`ephemeral`, `scoped-subdomain`, `flat-subdomain`, `custom-domain`, `raw-tcp`, `exit-node`), TLS policies, admission model, and Cashu/Lightning pricing.
- **`com.onquilt.subdomainLease` (on Gateway's PDS, `rkey = <slug>`):** Authoritative, collision-free flat subdomain lease (`photos.gw.onquilt.com` → `{ ownerDid, expiresAt }`).
- **`com.onquilt.ingress` (on User's PDS inside Gateway Space):**
  ```json
  {
    "$type": "com.onquilt.ingress",
    "hostname": "blog.alice.com",
    "gatewayDid": "did:plc:gw...",
    "targetDevice": "fd71:7f3b:...",
    "targetPort": 443,
    "mode": "tls-passthrough",
    "proxyProtocol": "none",
    "createdAt": "2026-12-11T14:00:00Z",
    "rootSig": "<ML-DSA-65 sig by Alice's Root Quilt Key>"
  }
  ```

### Three Hostname Modes

1. **Ephemeral Random Subdomain (`otter-9f2a.gw.onquilt.com`):** Allocated over `/quilt/gateway/v1` control stream using the gateway's wildcard cert; no PDS write required; expires when tunnel closes.
2. **Persistent PDS-Registered Subdomain:**
   - *User-scoped (`app.alice.gw.onquilt.com`):* Collision-free; claimed directly by writing `com.onquilt.ingress`.
   - *Flat (`photos.gw.onquilt.com`):* Claimed via unique `rkey` `com.onquilt.subdomainLease` on the gateway's PDS.
3. **Custom Domain (`https://blog.alice.com`) with DNS Anti-Hijacking:**
   - User points `CNAME`/`A`/`AAAA` to one or more gateways (enabling multi-provider HA failover).
   - User publishes `TXT _quilt-ingress.blog.alice.com` = `"v=1 did=did:plc:alice... gw=did:plc:gw1,did:plc:gw2"`. Gateways reject any `com.onquilt.ingress` whose signer DID does not match the DNS TXT record.

### Zero-Knowledge TLS (`TLS-ALPN-01` SNI Passthrough)

- **`tls-passthrough` (Default for Custom Domains):** Gateway inspects only TLS SNI and forwards raw encrypted bytes over PQ Iroh to the origin device. The origin daemon completes Let's Encrypt **`TLS-ALPN-01`** directly through port 443 (and optionally `HTTP-01` forwarded on port 80), keeping the TLS private key exclusively on the user's machine. Untrusted or paid gateways cannot inspect or tamper with HTTPS traffic.
- **`http-terminate` (Default for Wildcard Subdomains / Opt-In):** Gateway terminates TLS and reverse-proxies HTTP over the encrypted Quilt tunnel to a plain local HTTP port (e.g. `localhost:3000`).

### v1 Gateway Tiers & Nostr + Cashu/Lightning Bandwidth Marketplace

All three operator tiers speak the same `/quilt/gateway/v1` control protocol in v1:

1. **Default (`gw.onquilt.com`) & Self-Hosted / Co-op Gateways:**
   - The provider can approve peers directly or grant access to a pinned community role. The same audience rules apply to a private gateway.
2. **Permissionless Paid Bandwidth Providers (Nostr + Cashu / Lightning — Built Into v1):**
   - **Discovery (Nostr [[NIP-99]] `kind: 30402`):** Operators publish signed classified listings tagged `["t", "quilt-gateway"]` containing their `com.onquilt.gateway` manifest, regions, `satsPerGb`, `satsPerSubdomainDay`, `freeTierMb`, and accepted `cashuMints`. `quilt gateways` browses live providers by latency, region, and price.
   - **Streaming Micropayment Protocol (`/quilt/gateway/v1`):**
     1. Client dials provider over PQ Iroh—zero signup, zero KYC, zero credit card.
     2. Client attaches a **Cashu ecash token** (NUT-00/NUT-04 bearer-blinded) or requests a **BOLT11 Lightning invoice** for a small prepaid slice (`minSliceSats`, e.g., 50–100 sats).
     3. Provider swaps/redeems the Cashu token immediately at its mint (~50ms, zero on-chain fees), opens the requested ingress funnel or exit-node session, and streams live `UsageTick { bytes_in, bytes_out, sats_remaining }` frames.
     4. Client automatically streams top-up Cashu slices before balance hits zero—capping counterparty risk on both sides to a few cents at any instant.
- **Unified `quilt-edge` Binary:** Bundles **(1) Self-Hosted Iroh Relay**, **(2) Public Ingress Gateway (all 3 domain modes + TLS passthrough)**, **(3) Exit Node**, and **(4) Cashu/Lightning metering** into one container deployable on any $4 VPS or alongside an independent PDS.

---

## Quilt DNS, Service Discovery & OS Integration

### Quilt DNS (`.quilt`)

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

### Sharing an application

`quilt serve photos http://127.0.0.1:2283` privately registers one application. `quilt share photos @alice.example` authorizes a recipient. Local service suggestions require opt-in. Resolve the service alias to a local `fd73` address and open only the signed service ID on its current host. Require authorization before dialing the backend.

Use an isolated socket or the built-in HTTP connector with a fixed backend, authority and verified upstream TLS identity for HTTPS. Check every request and HTTP/2 stream. Reject conflicting routing headers, arbitrary destinations, tunnels and unapproved upgrades. Decline unsafe configurations. Explicitly sharing a raw `fd71` TCP or UDP port exposes the entire listener, including other virtual hosts.

### Discovering available services

1. **Private catalog.** The owner delivers an encrypted listing to the named recipient or publishes it to the authorized Space audience. Clients display matching services without joining a new network or installing routes. The host checks its own grant and any required role proof on every open. Copying a listing conveys no access.
2. **Unified Live Service Catalog:**
   - **`quilt ls` / `quilt services` (CLI):** Lists reachable devices and services grouped by `Me`, `Friends`, `Communities`, and `Orgs`, showing FQDN, IPv6, allowed ports, direction (`one-way` / `mutual`), live connectivity (`direct UDP 14ms` / `relayed` / `offline`), and clickable URLs.
   - **`http://home.quilt` (Built-In Local Web Portal on `fd71::1`):** Zero-setup local dashboard built into `quiltd` with tabs for **Shared With Me**, **My Devices**, **Policy & Sharing** (HuJSON editor + `quilt policy check`), and **Public Funnels & Bandwidth Providers**.
   - **Local OS Service Browsing (DNS-SD):** Optionally re-advertises discovered `.quilt` services locally over Bonjour/Avahi (`_quilt._tcp.local`, `_smb._tcp`, `_http._tcp`).

### Target Platforms, Pure-IPv6 Wire & Local IPv4 Bridge

- **v1 Primary Targets (macOS & Linux):** Native `tun-rs` IPv6 interface (`fd71::/16`, `fd72::/16`) + `.quilt` DNS stub resolver on `fd71::53`.
- **Pure IPv6 on the Wire + Local-Only Legacy IPv4 Bridge:** Quilt carries **zero IPv4 packets or global IPv4 IPAM on the overlay**. For legacy IPv4-only apps or Docker containers, `quiltd` offers an opt-in local-only IPv4/SOCKS5 bridge (mapping local `127.x.y.z` / SOCKS5 targets to remote `.quilt` IPv6 peers cleanly on the local machine).
- **Rootless / Mobile Ready (Post-v1):** The exact same local SOCKS5/HTTP proxy + embeddable Rust/WASM connector lets iOS/Android apps and unprivileged containers join Quilt without fighting the OS single-VPN-slot limit.

---

## Security Threat Model Summary

| Threat | Mitigation |
| :--- | :--- |
| **Harvest Now, Decrypt Later (Quantum)** | Hybrid `X25519MLKEM768` QUIC key exchange on all connections, even over untrusted relays. |
| **Quantum Impersonation / MITM** | `ML-DSA-65` Root Key + Device Key + TLS exporter binding; Ed25519/DHT never trusted for auth. |
| **Compromised Shared Server Probing Clients** | One-way-by-default stateful IPv6 `conntrack` drops all unsolicited inbound flows from shared peers. |
| **Compromised or Malicious PDS / Space Host** | Cannot forge `rootSig` on grants/devices; Passkey PRF wraps `keyBackup`; independent signed withdrawal paths reduce suppression risk. Isolation can delay enforcement until expiry. |
| **Malicious / Curious Paid Bandwidth Gateway** | `tls-passthrough` + `TLS-ALPN-01` keeps HTTPS E2EE to origin; `TXT _quilt-ingress` prevents domain hijacking; streaming Cashu slices cap financial risk to cents. |
| **Removed organization member** | Stop renewal at authoritative removal. Apply signed withdrawals on receipt or stop at the original credential deadline, at most 24 hours later. Track upstream sync lag separately. |
| **DHT / Nostr Metadata Scraping** | 6-hour rotating blinded keys + AEAD-encrypted payloads using private `lookup_secret`; PDS Space is primary so backups only fire on failure. |
| **Self-Hosted Relay Abuse** | Space-driven `AccessControl` + verifier pre-auth + strict `{src or dst == home_node}` forwarding filter. |

---

## v1 Reference Implementation Milestones (Rust)

- **Milestone 1 — PQ Cross-Relay IPv6 Core (`quilt-core`, `quiltd`, `quilt-edge`, `quilt`):**
  - `ML-DSA-65` Root & Device keys + `BLAKE3` → `fd71::/16` derivation.
  - Iroh `X25519MLKEM768` + `/quilt/v1` Stream 0 PQ exporter handshake.
  - macOS & Linux `tun-rs` IPv6 datagram forwarding + stateful one-way `conntrack` + local SOCKS5/IPv4 bridge.
  - Cross-relay dialing between two independent `quilt-edge` relays (default `relay.onquilt.com` + self-hosted).
- **Milestone 2 — ATProto Spaces, HuJSON ACLs, Blinded Fallback & Quilt DNS:**
  - ATProto OAuth (`space:com.onquilt.*`), `jetstream-spaces` sync, Passkey PRF `com.onquilt.keyBackup`.
  - Declarative HuJSON `com.onquilt.policy` compiler + `quilt policy check`.
  - Community role grants, community-managed role assignments, paginated discovery, device-bound membership proofs and live withdrawal. Test mass removals, issuer outage and Space recreation.
  - Built-in waterfall resolver (`mDNS → Space → Blinded Nostr → Blinded Mainline DHT`).
  - Quilt DNS (`fd71::53`), `quilt ls`, `quilt services`, and `http://home.quilt` local portal.
- **Milestone 3 — Org SSO & Public Gateways (Co-op + Nostr/Cashu):**
  - `com.onquilt.attestation` verification + sample `did:web` OIDC SSO Bridge + distributed credential revocation and offline verification.
  - `quilt-edge` Public Gateway: ephemeral subdomains, PDS-registered subdomains (`com.onquilt.subdomainLease`), DNS-validated custom domains (`TXT _quilt-ingress` + zero-knowledge `TLS-ALPN-01` SNI passthrough).
  - Nostr `kind: 30402` provider discovery + Cashu/Lightning streaming micropayments over `/quilt/gateway/v1` (ingress funnels + exit nodes).
