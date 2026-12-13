# Checking local share withdrawal

[Share.lean](Share.lean) models the host's decision to start a pending handshake and the lifetime of its local grant. It uses Lean 4.35.0 with no external libraries. A normal Cargo build needs no Lean installation.

## Checked claims

- A task gets a grant exactly when a request reaches an active share with capacity. It receives the current generation.
- Once a share is paused it stays paused through any sequence that omits resume.
- After pause, a previously live grant can never become live again, even through arbitrarily many resumes and further pauses.
- A resume following a pause allows a fresh task when capacity is available. The safety result cannot be satisfied by simply refusing every request.

The proof uses natural numbers as abstract identities of successive Tokio watch channels. A pause advances the generation. The Rust owner drops the only sender and the next activation allocates a new channel. An old receiver cannot migrate to the new one. No generation counter is stored on the wire or incremented by the executable.

## Where the theorem stops

The model assumes serialized owner decisions, a fresh channel per activation, a correct capacity input, and no copies of the sender outside its owner. The [Rust implementation](../src/share.rs) keeps the sender private. The host loop blocks new admissions while draining. The model collapses that interval into one pause transition.

A live token permits a handshake attempt. The peer still needs the correct routing identity, service ID and signing proof before a backend dial. A stopped local task and a new request with a previously used service ID are different cases. Old local tasks stay withdrawn even if a label repeats. Preventing a fresh remote open with an old label still relies on fresh random service IDs.

The Lean kernel checks the abstract rules. The [eight observations](Transitions.txt) connect the rules to [Rust tests](../src/share_conformance.rs) for every phase and event pair. Each row gives starting phase, event, resulting phase, earlier receiver status and handshake admission. The Rust tests use real receivers and check the capacity boundary. They sample concrete inputs and do not establish formal equivalence to compiled Rust. Keep [the network tests](../tests/share.rs) for asynchronous behavior, including withdrawal during a relay outage. No theorem here establishes scheduler fairness, maximum shutdown time, delivery of resets, parser safety, cryptographic soundness or correct OS behavior.

## Reproduce and review

From `core/` with Lean 4.35.0 on PATH or Elan installed, run

```sh
./proofs/check.sh
cargo test --locked --bin quilt share::
cargo test --locked --test share
```

The script checks the version, treats Lean warnings as errors and compares fresh observations against the fixture. The proof checks its main theorems' axiom reports against the expected standard axioms `propext` and `Quot.sound`. CI checks Lean separately from the Rust matrix. Review a changed theorem statement independently before accepting any fixture update.

To intentionally update the table after reviewing a rule change, run `cd proofs && lean -DwarningAsError=true --run Share.lean > Transitions.new && mv Transitions.new Transitions.txt`, inspect the diff, then rerun all three checks. A useful negative control is to remove the generation increase on active pause in a temporary copy. The permanence and fresh-admission proofs should fail. Changing the Rust capacity comparison to allow equality should fail the transition test.

## Anneal decision

Track the five [future verification priorities](../../docs/implementation-plan.md#formal-verification-priorities) in the implementation plan.

[Google Anneal's alpha guide](https://github.com/google/anneal/blob/1bbb58efb06178df3c90ba2d18126cbae2e75089/docs/alpha.md) describes the current x86-64 Linux verifier and its restricted Rust profiles. The live owner uses Tokio, channels, socket I/O and cancellation. This proof does not run Anneal or produce a Rust MIR verification receipt.

A better first Anneal target is the future credential deadline and revocation sequence check, once it exists as a dependency-free scalar Rust function used by Core. Specify inclusive and exclusive bounds, overflow, rollback and stale inputs independently. Require a pinned supported toolchain, a verified scope and assumptions review, an archived receipt, and a mutation that fails the proof. Avoid maintaining a second Rust implementation just for verification.
