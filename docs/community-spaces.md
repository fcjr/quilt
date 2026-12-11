# Community sharing at scale

**Proposed core profile for Quilt · 11 December 2026.** This specifies the behavior to build and test. The [executable experiment](../experiments/relay/tests/community.rs) exercises a subset using real signatures and a simulated roster. No production capacity claim is implied.

## What sharing with a Space should mean

Alice runs a game server and a private admin console. She chooses **Share game with Makers · current and future members**. Her machine stores one rule. A new member can join tomorrow without Alice's laptop waking up. A departing member loses the game permission without changing the other players' permissions. Membership never grants access to the admin console, an exit node or another member's LAN.

The share screen shows the Space, exact role, who can admit people, what the service exposes, whether new members qualify automatically and the latest possible cutoff if every removal notice is lost. Make these audiences distinct:

- **Current and future members** follows a pinned membership authority. Default for ordinary community services.
- **A specific role** follows an immutable role ID. A moderator label can be renamed. Deleting and recreating the role creates a new ID.
- **Approved people only** freezes eligibility to an owner-approved set and optionally requires continuing membership. Useful for sensitive resources. A changed roster never silently widens a fixed share.

Sharing into a Space is opt-in for each service. A Space administrator can remove a listing or change a member's role. Only the resource owner can publish the service, widen its operations, or turn it into a subnet or exit. Show **Delivered**, **Enforced**, **Expires by** and **Still allowed through…** separately. Make a personal block override all matching access paths on that owner's host.

### Who can change the audience?

The owner can share directly with a person or with a community role. A direct share gives the named person access only. To let others manage an audience, the owner chooses a Space and a role. The community manages that role through its existing membership system. Quilt checks the result. There is no second list of people to maintain.

Alice shares her game with **Players** and her console with **Operators**. In the community, **Coaches** can add or remove **Players**. Sam is a coach. When Sam assigns Lee the Players role, Lee qualifies for the game and everything else shared with Players. Lee cannot use the console or manage the roster. If Alice wants a smaller audience for this game, she can choose a dedicated role.

- **Owner.** Confirm the exact Space, role, service and operation. Show who manages the role and that future role holders qualify automatically. Owners can withdraw a service without changing membership.
- **Community.** Manage membership under the Space's own policy. Scope each manager role to the roles it can assign or remove. Check current authority and eligibility at commit. Reject self-promotion, blocked or inactive subjects, cross-Space changes and attempts to assign management rights through an access role. Removing a manager stops future edits. Previously assigned roles remain until changed.
- **Resource host.** Require a valid credential and a fresh presentation for the pinned Space instance, issuer and role. Managers and moderators get no implicit service access. A role change cannot rewrite an owner rule, open a different service or change a personal grant. Removing a role invalidates that reason for access under the normal withdrawal rule.

## Four separate responsibilities

| Component | Responsibility | State and load |
| --- | --- | --- |
| Community authority | Decide membership and roles, vouch for approved device bindings, record bans | Roster and ordered membership changes. Co-commit live credential IDs with issuance and queue signed withdrawals on change |
| AT Protocol Space and catalog replicas | Distribute approved listings and changes | Service listings, indexes and cursors. Clients request pages and subscribe to topics |
| Resource host | Decide every open and renewal, enforce limits, close live access | Durable owner rules, issuer pins, revocations and active session indexes |
| Member device | Prove possession of an eligible identity and connect to a chosen service | Its own proofs, approved subscriptions and active peers |

No complete roster on members' machines, no pairwise grants for the whole group, no background connections to every peer and no group-wide traffic key. An ordinary join costs one membership update. A removal touches the affected authorization dependencies. Propagating changes and serving traffic still cost bandwidth. A busy service needs its own capacity plan.

### Integrate with real Spaces

Use the [AT Protocol Spaces beta, pinned revision](https://github.com/bluesky-social/proposals/blob/9624615ac48b9c77ee1a37967e3dc8c13865dfc9/0016-permissioned-data/README.md#baseline-policies). Use the same community URI for social discovery while keeping ordinary Space sync credentials separate from Quilt network admission.

1. **New, large communities.** Recommend `com.atproto.managedspace.policy`. A community-run managing app answers `checkAccess` from the same durable membership state that drives Quilt proof issuance. The Space authority still controls the data boundary. The managing app's read/write result alone never conveys a network role. Run the issuer on infrastructure the community chooses. No global Quilt membership server.
2. **Existing member-list Spaces.** Accept `com.atproto.memberspace.policy` through an explicitly trusted bridge. Read membership from authorized administrative interfaces. Neither `listWriters`, a public reader, a Space URL, a stale published list nor an old sync credential proves current membership. Support read-only people who never post. Disable roster publication by default. Reading the writer set can still reveal authors.
3. **Membership sources.** An OpenSocial group, SSO bridge or other external organization can supply role facts. Define the trusted source, freshness contract and mapping to stable role IDs before admission. If the bridge trusts PDS-managed membership, the PDS can affect eligibility. Show that trust in the share UI. A deployment requiring independence from the PDS needs an independent membership authority.
4. **Lifecycle.** Bind to `spaceInstance = H(canonicalSpaceURI, randomCreationNonce, foundingGovernanceKeyHash)` using a domain-separated, length-delimited encoding. Require a signed founding descriptor pinned by the owner. Spaces may be recreated at the same URI and old records may reappear. Require a new instance on recreation. Reject old listings, roles, proofs and cached approvals there. An unexpected instance or management-policy change suspends automatic admission. PDS migration with proved continuity retains the instance, reauthorizes sync, rebuilds cursors and restores revocation state independently. A URI alone never transfers trust.

### Local policy and explicit authority

Illustrative compiled policy, separate from the v0.1 Lexicon. The owner signs the full object, including its target and validity. A display name is never a policy key.

```json
{
  "profile": "community-v1",
  "ruleId": "play-01",
  "subject": {
    "space": "at:space/did:web:makers.example/com.onquilt.space.community/main",
    "instanceHash": "<pinned founding descriptor digest>",
    "issuerLineage": "<pinned membership authority>",
    "roleId": "<immutable member role>"
  },
  "target": { "hostKeyHash": "<owner's server>", "serviceId": "afa2e196828f4c1680a56918bb7a47e4" },
  "operation": "connect",
  "direction": "one-way",
  "expiresAt": "2027-03-01T00:00:00Z"
}
```

The community can change membership within an authorized audience. Only the owner can change the resource rule. Pin the issuer and role when sharing, suspend on conflicting histories and require owner approval for a replacement authority. Let the owner suspend a Space, user or device locally.

## From join to a live connection

1. Join through the community's policy. Verify DID and root continuity, then prove control of a currently certified device. The issuer checks bans, source freshness and the exact role at issuance. A service link cannot establish membership.
2. Browse a bounded page of service offers. No peer dials, DNS installation or route changes on join. Resolve one selected offer and authenticate the destination against its owner-signed service binding. The host can use a different relay from the member.
3. Obtain a signed, device-bound credential on first use and store it privately. Reuse it within the same instance and role until renewal. The issuer need not learn the selected service. Presentations of the same credential are linkable. Issue a separate credential for a narrower audience when needed.
4. After verifying the host, present the proof and a fresh device signature over the assertion digest, authenticated session exporter, server challenge, target identity, service ID and requested operation. The target verifies both signatures, the requesting device certificate, local exact rule, time, local revocation set, current generation floor if known, blocks and resource quotas. Consume the challenge exactly once in the authenticated session. Reject duplicate opens, including concurrent copies, before any backend side effect. The membership assertion may be presented again with a fresh signature. A captured presentation must fail on any other device, service or session. Bind additional posture or team claims to the same principal and device. A community assertion is never an issuer of further grants.
5. Register an expiring access reason against the live stream or packet association. Index it by instance, holder, device, role, local rule and credential. No signature verification per packet. Renew before expiry and repeat the decision. Re-evaluate every surviving alternative after invalidation. Closing one reason does not close a connection that still has an independent valid grant.
6. Joining or renewing never requires the owner's personal device to be online. The service host must be reachable. Existing authenticated paths and cached listings can survive Space sync failures within the signed deadlines.

## Withdrawals, partitions and recovery

**Use signed credentials locally and distribute removals.** A community membership survives credential expiry. A credential lets one device prove one role. A fresh presentation proves possession on each open. A revocation can only take authority away. No peer can issue, extend or restore access by relaying state.

### Issuance and renewal

- The authority signs `com.onquilt.attestation`. Bind the pinned issuer and key generation, audience (Space instance), exact immutable role ID, subject DID, root and device key hashes, issued and expiry times, and a random 32-byte credential ID (`jti`). Represent the role as a single `role:<roleId>` claim. Scope other issuer claims to the exact relying party. A role label, a login cookie and a catalog entry convey no network access.
- Use **24 hours as the proposed maximum** from the eligibility check. Cap at any earlier device, source, claim or signer deadline. New credentials for active devices refresh near half their actual lifetime, with jitter to spread requests. Do not wake every dormant member. Retry failures with backoff and keep the existing deadline. No grace period. Direct personal grants keep the owner's terms.
- Serialize issuance with removals. Recheck the authoritative role and bans before signing, including queued batches. Never sign from stale state or preissue future credentials. Persist the unique ID against the precise holder, role, device, audience, signer generation and expiry before release. Every renewal has a new ID. Keep **all** unexpired IDs, including the previous credential until its original deadline. A lost renewal response or a handoff between devices must not create an untracked credential.

### Removing a member

1. **Commit once.** Stop affected issuance, advance membership state and durably queue the affected IDs together. On demotion revoke all live IDs for that role. For a stolen device revoke all its bindings. On departure revoke every affected device, role and overlapping renewal across all still-trusted signing generations. Retrying publication must not roll back removal. Track delay from the upstream directory to the authority separately.
2. **Sign once per batch.** The pinned authority signs `com.onquilt.revocation` over the issuer, key generation, audience, positive sequence, commit time and 1–512 sorted unique credential IDs. Number batches consecutively within each issuer generation and audience. Use an independent signature domain. Never include a roster, DID of the removed member, role name or reason. A host can apply a batch before ever seeing the affected credential.
3. **Distribute many ways.** Push privately to subscribed hosts over existing Quilt connections and encrypted Space sync. Let peers and mirrors relay the same signed content. Optional Nostr transport carries encrypted updates or pointers. A blinded DHT hint can locate encrypted data. Never publish cleartext credentials or revocation lists on public transports. Fetch by audience and cursor, avoiding lookups by individual ID. Size, timing and reuse can still correlate activity. Limit requests, verify signatures before forwarding and deduplicate per scope and sequence.
4. **Apply locally.** Verify the pinned key, generation, scope, canonical encoding, signature, time and limits before any state change. Persist the union of revoked IDs and recheck live streams, packet flows, listings and tickets before forwarding again. Reject an affected credential on every path, including a direct reconnect. Preserve independent grants unless a local block applies. Rejoining requires new credentials. Deletion, rollback, expiry of a cache entry or an older status message cannot clear a learned denial.
5. **Repair missed deliveries.** Track the highest contiguous sequence and verified batches above it. Continue checking unaffected credentials against local state while repairing gaps. An omitted last batch is indistinguishable from no new changes until the host contacts another source. Apply later denials immediately, fetch missing batches and never skip holes by advancing to the largest number seen. Duplicate deliveries are harmless. A verified conflicting body at one sequence freezes that scope. Bound pending state and resync on overflow. On reconnect, reconcile against the authority's authenticated latest sequence and retained batches. Retain each denial through commit time plus the maximum credential lifetime and clock margin. Older history may then be compacted. No periodic signature or per-member status query is required for a warm host to serve traffic.

### What continues during an outage?

A previously synchronized host keeps the signed owner rule, issuer pins, revocation set and sync state locally. With trustworthy time and intact state it can accept a valid credential for the first time, reauthenticate a returning device or continue a live session. Check local blocks and every required dependency. A host that has lost its state must recover a trusted baseline before reopening that audience. On initial enrollment or recovery, authenticate the current sequence and complete retained revocation window with the authority. An empty mirror response proves nothing.

An outage cannot authorize a new member, role, device or renewal. An already signed withdrawal still works through a peer when the issuer is unavailable. If all delivery paths fail, a removed member can retain access until the original credential expires, **up to 24 hours after authoritative removal**. A connected host applies a verified withdrawal immediately. Missing updates and outages cannot be reliably distinguished. A shorter signed credential or an earlier owner deadline wins. Do not silently migrate an existing five-minute policy to a longer exposure window. Require explicit owner approval.

Show the last successful sync, local cutoff and any known gaps. For example, a device received a credential Monday at 09:00. If the issuer fails before its planned 21:00 renewal, the device can still reconnect at 23:00. A signed withdrawal received at 23:02 stops that access immediately. If the host hears nothing, it stops by Tuesday at 09:00. Apply [clock and recovery checks](protocol-decisions.md#3-authorization-withdrawal-and-availability) before resuming after sleep or restart. A compromised issuer can lie until trust is withdrawn. An authenticated Space deletion or issuer compromise suspends the affected rules.

## Catalog privacy, scale and abuse

A common failure would be turning a large Space into one huge encrypted address book. Instead, choose discovery visibility per service.

- **Community listing.** Publish a signed, expiring summary with an opaque service ID, owner pin, revision, audience and category. Tell the owner which operators can see the summary. Never embed a general-purpose device certificate, full ACL, reusable lookup secret or list of other services.
- **Role-restricted listing.** Publish only an opaque rendezvous handle in the broad Space, or keep even its existence in a separate restricted catalog. An authorized directory or owner-controlled responder returns the current encrypted offer after verifying a role proof. A directory serving plaintext titles or access-filtered searches is a trusted metadata reader. For host-private details, retrieve directly over an authenticated channel. A cached offer never authorizes a connection.
- **Unlisted.** Distribute an opaque link through a separate channel. Require both explicit eligibility and the normal handshake. Keep the resource out of search, DNS and local broadcasts until accepted.

Use redundant catalog syncers rather than requiring each phone to contact every publishing PDS. Query by topic, role and cursor. Start with at most 50 entries and 256 KiB per page. Pin a catalog revision for pagination. De-duplicate by instance, owner and service ID. Prefer signed higher revisions, retain removal markers and quarantine conflicting versions. Reject arbitrary redirects and unapproved relay destinations. Use best-effort notifications as hints, recover gaps via writer enumeration and rebuild after migration or long outages. A malicious index can censor discovery but cannot sign a resource on someone else's behalf.

No community-wide decryption secret is required for network access. For a broad listing, the host can disclose a connection-specific route after membership proof. A restricted relay must offer a reachable admission endpoint so that proving eligibility does not first require the private tunnel. Present a distinct short-lived relay ticket. Keep lookup calendar secrets scoped to approved recipients, or use an authorized rendezvous directory for large audiences. Never distribute a device's personal lookup secret to the whole Space.

**Where MLS fits.** [RFC 9420](https://www.rfc-editor.org/rfc/rfc9420) describes encrypted groups from two to thousands. Consider it for smaller confidential channels after evaluating enrollment, device count, epoch recovery and the required cryptographic suite. The [MLS architecture](https://www.rfc-editor.org/rfc/rfc9750) also discusses delivery metadata. A single million-member MLS group is unnecessary for this profile. Removing network permission cannot erase previously read listings, downloaded files or submitted work.

**Protect the actual service.** A membership proof answers whether someone qualifies. It does not create capacity. Publish optional capacity information and enforce per-owner, per-principal and per-device limits on handshakes, connections, outstanding requests, bandwidth and catalog writes. Reserve a control lane for withdrawals and administration. Deduplicate pending requests. Apply backpressure, bounded queues and randomized retry. Use a local block list, report flow, listing quarantine and emergency stop. Avoid unbounded negative caches keyed by unauthenticated input. Moderator actions need an audit trail and appeal path. Do not retain browsing histories by default.

## Issuance and the scale experiment

The default is an individually signed credential. Batching is a compatible implementation option **only after explicit format negotiation**. It reduces issuer signature count when multiple eligible requests arrive together. It does not eliminate user authentication, membership checks, delivery bandwidth or target verification.

The [Rust test](../experiments/relay/tests/community.rs) builds an in-memory roster with 1,000,000 entries. It generates 100,000 synthetic active identities, hashes the device-bound assertions into batches of at most 1,024 leaves, signs each root with ML-DSA-65, checks every inclusion path and models 10,000 simultaneous removals. One modeled verifier caches each batch signature. Different hosts may each have to verify it. There are no million-member lists on the client side.

| Scenario | Observed or calculated result |
| --- | --- |
| 100,000 active assertions queued together | 98 signed batches, including the final partial batch |
| Largest inclusion path | 10 digests × 32 bytes = 320 bytes. This excludes the leaf, header, issuer signature and device proof |
| Online verifier after 10,000 withdrawals | 20 signed revocation batches left exactly 90,000 authorizations. Rejoining with a new credential did not restore the old one |
| Verifier missing every withdrawal | Original credentials still worked at age 86,399 s. All expired at 86,400 s, including those of unchanged users without renewal |
| Changed role, wrong device, recreated Space, substituted key, changed leaf, malformed path and copied presentations with altered request context | Rejected by the model. A newly issued eligible proof after rejoin succeeded |
| Uniform 100,000 renewals over 12 hours | About 2.31 requests/s before jitter and retries. This is a calculated average, not measured throughput |

At 1,000,000 **active** devices with one full-day credential each, refreshing halfway averages about 23.15 requests/s versus 5,556 at the former 180-second interval. Extra devices, roles, shorter lifetimes, retries and join bursts add work. Cold starts still need capacity. Flush queued batches within 50 ms even at low occupancy. Budget separately for revocation storage, fan-out, catch-up and signature checks. Removing 10,000 unexpired IDs in one scope takes 20 signed batches at 512 IDs each, potentially more with overlapping renewals.

The [offline withdrawal tests](../experiments/relay/tests/community/revocations.rs) use real issuer signatures with an in-memory host. After the signing key is dropped, the host can check a credential, apply a relayed withdrawal covering the original and its renewal, and repair a missing earlier batch. A forged or modified batch cannot move the cursor. The model assumes a trusted baseline. It does not measure propagation or exercise disk recovery.

### Batch implementation constraints

Use a distinct hash domain for leaves, internal pairs and padding. Include fresh random salts to limit guessing of sibling leaves. Bind a signed header to instance, trusted signer generation, profile version, time window, leaf count and root. Each leaf binds the authenticated principal and device, stable role, unique credential ID and principal generation. Include per-leaf validity when it differs or group together only leaves sharing a safe deadline. The experiment uses one signing key, one common lifetime and deterministic fixture salts. Its test encoding is not a production signature format.

Issue a proof containing the leaf, index, ordered siblings and signed header. Pad to the next power of two. Reject out-of-range indices, implausible counts, noncanonical lengths, excessive depth and unknown profiles before allocation. Check the pinned issuer signature and inclusion path, then the device's fresh session-bound presentation. Cache validated headers under their full digest and signer generation with bounded eviction. Never cache an unconditional allow. Two people in the same batch remain independently revocable.

### Production acceptance gates

Treat the current model as evidence about authorization logic and payload size. Before advertising scale or reliability, require all of the following:

1. **Real network.** Run a membership issuer, Space hosts, multiple service hosts and real clients. Measure cold joins, steady renewals and reconnect storms at 100,000 active devices. Report p50/p95/p99, CPU, memory, bytes, queue depth and error rate separately. Target p99 under one second for warm proof issuance at the declared load. Measure the same service with individual signatures.
2. **Withdrawal correctness.** Remove 10,000 active members, including users with multiple devices, roles and unrelated grants. Target p99 connected enforcement under five seconds from commit. Require zero access past signed deadlines under lost, duplicate or reordered events, stalled consumers, clock skew and restart. Verify with real traffic, including already open streams. Check overlapping renewals and revocation before first presentation. Verify out-of-order repair, forged batches, replay and independent access. Keep unrelated users connected.
3. **Failure injection.** Stop the issuer, disconnect the membership source, delay upstream removal, roll back a database, lose a region, rotate a signer, restore a backup and migrate a PDS. Require zero renewals from stale state, explicit degraded states, bounded recovery and no privilege restoration from old records.
4. **Privacy and interoperability.** Verify a new member cannot enumerate other members' devices or access unlisted services. Check issuer and index logs against the disclosure policy. Exercise tampered listings, copied presentations, cross-Space substitution and invalid role mappings against a second implementation. Independently review the cryptographic profile and parsers.
5. **Service overload.** Flood one popular listing in a controlled load environment. Confirm that quotas protect other services, withdrawals and administrative controls. Publish service capacity separately from Space membership size.
6. **Role boundaries.** Race a manager losing authority with a pending roster edit. Test self-promotion, inactive subjects, wrong Space, role recreation and stale proofs. Verify a manager can change only the designated audience. Check that the host keeps the original service rule and preserves independent access.
