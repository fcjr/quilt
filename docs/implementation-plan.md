# Quilt implementation plan

## First outcome

Two people on separate networks can use one dedicated test application, choose different home relays, see how traffic is moving, and withdraw access during an open request. Preserve device pins, hybrid-only peer TLS, the per-connection proof and local admission checks across every transport change.

## Delivery order

1. **Network paths.** Keep relay-only as the default. Offer automatic routing explicitly on both peers. Report the selected path on each authenticated session. Test two home relays, direct promotion, a relay-only peer, peer rejection and live withdrawal. Exercise two externally operated HTTPS relay endpoints with ephemeral test identities. Record the topology honestly.
2. **Network failures.** Repeat with two physical devices on unrelated networks. Test a blocked UDP network, Wi-Fi to hotspot handoff, loss and return of the home relay, and withdrawal during each transition. Require new authorization after session loss. Never replay application writes. Measure setup, handoff, time to close both ends, and failure frequency. Test independently administered HTTPS relays before claiming operator independence.
3. **Daemon and local control.** Extract domain types and effects into a Rust library. Let one per-user daemon own device keys, transport and policy. Start with a private Unix socket and peer credentials on macOS. Require equivalent OS access checks on other platforms. Version and bound IPC frames. Use request IDs, expected revisions, durable transactions, idempotent commands and a fresh snapshot after reconnect. Test simultaneous changes, stale snapshots, cancellation, process death and recovery. Keep a withdrawn grant withdrawn across a crash. Replace plaintext test key files with platform-protected storage before using real accounts.
4. **Native apps with Rune.** Build macOS first, including keyboard navigation, accessibility and menu-bar control. Reuse the Rust view model on subsequent platforms. Verify system tray, window lifecycle, OS background limits and entitlement requirements separately on each. No private keys in the UI, renderer, telemetry or crash output. Start against a fake daemon and run the same contract suite against the real one.
5. **Social identity and Spaces.** Add verified handle resolution, pinned DID continuity, encrypted service delivery and role credentials. Keep delegated management scoped to community roles. Exercise the [community production gates](community-spaces.md#production-acceptance-gates) before claiming large community support.

## State ownership

Model these separately. Use Rust enums with data carried only in the states where it is valid. Derive presentation from snapshots. Keep the transitions deterministic and perform I/O in the owning task. The names below describe planned behavior, including work beyond the current CLI.

| Owner | States and events | Invariant to test |
| --- | --- | --- |
| Device | Uninitialized → locked → ready → rotating or recovery | An unavailable key never causes a silent replacement |
| Endpoint | Starting → online ↔ degraded → stopping → stopped | A live local listener says nothing about remote reachability |
| Connection | Dialing → transport established → proofs verified → admitted → forwarding → closed | No backend dial before admission. A new connection needs fresh proofs |
| Path per admitted session | Unknown ↔ relay ↔ direct → closed | A path change never grants access, restarts a request or revives a closed session |
| Share | Pending → active → draining → paused or revoked | Stop admission first. Confirm withdrawal only after local sessions drain. Resume uses a fresh authorization |
| Membership | Unverified → valid → expired or withdrawn | A stale source cannot extend validity. Independent valid grants remain effective |
| App and daemon | Disconnected → syncing → ready ↔ stale | Missing events require a new snapshot. Never display stale data as confirmed |
| Rune interaction | Editing → confirming → submitting → confirmed or failed | One intent per submission. Ignore late replies to a replaced request. Show pending until the host confirms |

## Working agreement

- For every behavior change, write the smallest failing test, observe the intended failure, implement enough to pass, then refactor. Include denial, cancellation and stale-event cases. Prefer explicit events and controlled clocks to sleeps.
- Keep network tests hermetic by default. Live checks require an explicit command, test-only data and disposable keys. Never run them in ordinary CI. CI runs formatting, Clippy with warnings denied, a locked build and the local suite.
- [Rune](https://github.com/anomalyco/rune) is pre-release. Start with its [hello example](https://github.com/anomalyco/rune/tree/3a88408c53692c80773c8a86c712906de25b1796/examples/hello). Candidate dev revision at planning time is `3a88408c53692c80773c8a86c712906de25b1796`. Review and pin the framework and its required Cargo patches to one revision in an isolated UI workspace. Keep the Core build independent of renderer dependencies.
- Test each Rune flow first as pure state transitions, then with scripted headless input, element-tree assertions, accessibility roles, reduced motion and image comparisons. Cover partial failures, offline mode and out-of-order replies. Use OS tests for native integration and real device sleep/wake.
- Treat network-derived labels as untrusted data. Cap messages and queues, limit retries, redact identifiers and addresses from diagnostics, and avoid logging service IDs, proofs or secrets. Review the threat model and wire changes before a compatibility release.

## Formal verification priorities

Use proofs on policy decisions where an error could grant access. The [first Lean model](../core/proofs/README.md) checks local grant retirement over arbitrary event sequences. Keep the Rust observations and end-to-end withdrawal tests alongside it. CI checks the model and executable behavior separately.

As these features land, prioritize the following Lean proofs and evaluate [Anneal](../core/proofs/README.md#anneal-decision) for the corresponding Rust functions.

- [ ] **Credential expiration and replay prevention** — Reject credentials at or beyond their deadline and reject proofs replayed in a different session.
- [ ] **Revocation ordering** — Ensure delayed, duplicate or reordered updates cannot restore revoked access.
- [ ] **Community role boundaries** — Ensure managers can change membership only for authorized roles in the correct Space.
- [ ] **Independent and overlapping grants** — Withdrawing one grant preserves access covered by another valid grant and removes access unique to the withdrawn grant.
- [ ] **Permission evaluation** — Allow a request only when a complete, valid rule covers the principal, device, service and operation. Never combine partial matches across rules.

For each property, write an independent safety claim and a positive case, demonstrate a failing mutation, review assumptions, and state whether the evidence covers a model or compiled Rust. Evaluate Anneal for small dependency-free Rust decisions. Keep transport failures and Rune interaction behavior in integration tests.
