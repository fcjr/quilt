# Quilt — A private internet for people you trust

Share your home photo library, studio printer, or personal server with family and friends—like lending a spare key, not configuring a router.

**Quilt** ([onquilt.com](https://onquilt.com)) is an open, peer-to-peer network built around portable social identity and post-quantum IPv6.

---

## Try Quilt Core locally

Run `cd core && cargo build --locked && cargo run --locked --example demo` to send a real HTTP request through two local relay listeners. Pause the share from your terminal and reload to see the effect. The [CLI guide](core/README.md) covers installation, pairing and test commands. The [experimental wire profile](docs/core-profile.md) describes the limits of this single-service prototype.

See the [implementation plan](docs/implementation-plan.md) for networking milestones, state machines, test-driven development and the native Rune apps. The [networking guide](core/README.md#choose-how-devices-connect) describes optional direct UDP, the relay-only default and [live checks](core/README.md#live-checks).

## Why Quilt

Sharing something you run at home usually means either uploading your private files to a third-party cloud or managing VPN configs, IP addresses, and firewall rules. Quilt keeps it simple:

- **Spare keys, not master keys.** Share a single app or device—like a family photo library or a weekend guest key for your studio printer. Recipients can reach only what you share.
- **Names you already know.** Grant access by handle (`@mom.bsky.social`) or group instead of IP numbers. Devices connect directly over Wi-Fi, 5G, and café networks with zero port forwarding.
- **No landlord in the middle.** No single company owns your network or holds your keys. Run your own relay, connect peer-to-peer, or publish a site from home through community gateways with explicit TLS handling.

---

## Community sharing

Share directly with a person or choose a [community role](docs/community-spaces.md#who-can-change-the-audience). A direct recipient cannot pass access along. To let others manage access, share the service with a role such as **Players**. The community decides who manages Players. Adding someone to that role qualifies them for every service shared with it. The owner keeps control of each service.

A synchronized host can verify a member’s device and signed role credential locally, even when the issuer is offline. Peers, Spaces and mirrors can carry signed removals. Active devices renew around halfway through a credential’s proposed 24-hour maximum. A host that misses every removal may keep allowing access until the original deadline. [How revocation works](docs/community-spaces.md#withdrawals-partitions-and-recovery).

The [Rust model](experiments/relay/tests/community.rs) exercises membership changes against a synthetic million-entry roster. It does not establish production throughput.

## Protocol Architecture

Quilt is a research draft. Start with the [review](docs/spec-review.md), [proposed design decisions](docs/protocol-decisions.md) and [reproducible loopback experiment](experiments/relay/). The draft describes intended features. Published services, independent interoperability and production security remain unverified.

Quilt is defined by an open, auditable specification ([**Protocol Spec v0.1**](docs/spec.md), Lexicon namespace `com.onquilt.*`):

| Layer | Primitive | What it does |
| --- | --- | --- |
| **L1 · Identity & Addressing** | `ML-DSA-65` (FIPS 204) → `fd71::/16` | Devices derive IPv6 addresses from their public keys. The proposed design checks for collisions before installing routes. |
| **L2 · Mesh Transport** | Iroh QUIC + `X25519MLKEM768` (FIPS 203) | Hybrid post-quantum QUIC datagrams traverse NATs peer-to-peer and fall back to user-chosen or default relays, with Blinded Nostr / Mainline DHT discovery fallback. |
| **L3 · Social Control Plane** | ATProto Spaces (`com.onquilt.*`) + Org SSO | 15 draft definitions describe Spaces and records for devices, access rules and verifiers. Confidential records require application-layer encryption. |
| **L4 · Default Isolation** | One-way 5-tuple stateful `conntrack` | Cross-owner shares allow recipients to initiate connections only to explicitly granted ports; unsolicited reverse traffic is dropped at the TUN boundary. |
| **L5 · Public Ingress** | `quilt-edge` + `TLS-ALPN-01` + Cashu | Expose self-hosted HTTPS services through friends or Cashu/Lightning bandwidth providers using SNI passthrough—passthrough keeps the origin key local, while termination exposes HTTP to the provider. |

---

## Workspace Layout (`pnpm`)

- [`apps/landing`](apps/landing) (`@quilt/landing`) — Vite + React 19 + TanStack Router + Tailwind CSS v4 + `@cloudflare/vite-plugin` + Wrangler site for `onquilt.com`, including the interactive `home.quilt` demo and embedded W3C ReSpec at `/spec/`.
- [`docs/spec.md`](docs/spec.md) & [`docs/index.html`](docs/index.html) — Single-source-of-truth v0.1 Quilt Protocol Specification (W3C ReSpec).
- [`lexicons/com/onquilt/`](lexicons/com/onquilt/) — 15 validated ATProto Lexicon 1 schemas.
- [`docs/branding.pen`](docs/branding.pen) — Brand and UI exploration file.

## Commands

```bash
pnpm install

# Develop landing + live /spec/ ReSpec + /lexicons/
pnpm dev

# Typecheck & production build (bundles docs/spec.md + lexicons/ into dist/)
pnpm typecheck
pnpm build

# Preview production bundle in the Cloudflare Workers runtime (workerd)
pnpm preview

# Deploy to Cloudflare Workers Static Assets via Wrangler
pnpm deploy

# Run any Wrangler command directly
pnpm wrangler deploy --dry-run
```

## How `onquilt.com/spec/` Works

[`apps/landing/vite.config.ts`](apps/landing/vite.config.ts) mounts `quiltSpecPlugin()` so [`docs/index.html`](docs/index.html), [`docs/spec.md`](docs/spec.md), and [`lexicons/`](lexicons/) stay the single source of truth with zero file duplication in git:

- `/spec/` — TanStack Router route with a top nav bar, bidirectional URL `#hash` sync, and a full-viewport W3C ReSpec embed.
- `/spec/document.html` — Served (dev) and bundled (build) directly from `docs/index.html`.
- `/spec/spec.md` — Served and bundled directly from `docs/spec.md`.
- `/lexicons/com/onquilt/` — Auto-indexed directory + raw JSON schemas from `lexicons/com/onquilt/`.

### Standalone ReSpec Snapshot

```bash
pnpm spec:serve   # serves repo root at http://localhost:8080/docs/
pnpm spec:build   # builds static ReSpec HTML snapshot to dist/index.html
```
