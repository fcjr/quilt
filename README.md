# Quilt (`onquilt.com`)

A decentralized, post-quantum, IPv6-native social overlay network built on Iroh, ATProto Spaces (`com.onquilt.*`), Blinded Nostr/Mainline DHT fallback discovery, verifier-backed Org SSO, and zero-knowledge public gateways.

## Specification (ReSpec)

- **Markdown source:** [`docs/spec.md`](docs/spec.md)
- **ReSpec entry point:** [`docs/index.html`](docs/index.html)
- **ATProto Lexicons:** [`lexicons/com/onquilt/`](lexicons/com/onquilt/) (15 schemas)

### Local Preview

Serve the repo root over HTTP (required for ReSpec `data-include`):

```bash
python3 -m http.server 8080
```

Then open `http://localhost:8080/docs/`.

### Build Static HTML Snapshot

```bash
npm run spec:build
# writes dist/index.html
```
