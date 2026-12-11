//! Single pinned issuer and Space. This fixture signs fixed-width test bytes.
//! The transport has no signing key. In-memory state models a synchronized host.
use super::*;
use std::collections::HashSet;

pub(super) const MAX_IDS: usize = 512;

#[derive(Clone)]
pub(super) struct Revocation {
    space: Hash,
    generation: u64,
    sequence: u64,
    committed: u64,
    ids: Vec<Hash>,
    signature: Vec<u8>,
}

impl Revocation {
    fn message(&self) -> Vec<u8> {
        [
            b"quilt/revocation/1".as_slice(),
            &self.space,
            &self.generation.to_be_bytes(),
            &self.sequence.to_be_bytes(),
            &self.committed.to_be_bytes(),
            &(self.ids.len() as u32).to_be_bytes(),
            self.ids.as_flattened(),
        ]
        .concat()
    }

    pub(super) fn issue(
        key: &PqdsaKeyPair,
        sequence: u64,
        committed: u64,
        mut ids: Vec<Hash>,
    ) -> Self {
        ids.sort_unstable();
        let mut batch = Self {
            space: SPACE,
            generation: ISSUER_GENERATION,
            sequence,
            committed,
            ids,
            signature: vec![0; ML_DSA_65_SIGNING.signature_len()],
        };
        let bytes = batch.message();
        key.sign(&bytes, &mut batch.signature).unwrap();
        batch
    }
}

// One retained window. Production requires durable storage, quotas and compaction.
#[derive(Default, Clone)]
pub(super) struct Revocations {
    pub(super) cursor: u64,
    pub(super) ids: HashSet<Hash>,
    seen: HashMap<u64, Hash>,
    frozen: bool,
}

impl Revocations {
    pub(super) fn allows(&self, id: Hash) -> bool {
        !self.frozen && !self.ids.contains(&id)
    }
}

impl Host {
    // pin comes from the host's trusted configuration, never from the carrier.
    pub(super) fn ingest(&mut self, batch: &Revocation, pin: &[u8], now: u64) -> bool {
        if batch.space != self.space
            || batch.generation != ISSUER_GENERATION
            || !(1..=(1u64 << 53) - 1).contains(&batch.sequence)
            || batch.committed > now
            || now - batch.committed >= TTL
            || !(1..=MAX_IDS).contains(&batch.ids.len())
            || !batch.ids.windows(2).all(|ids| ids[0] < ids[1])
        {
            return false;
        }
        let message = batch.message();
        if UnparsedPublicKey::new(&ML_DSA_65, pin)
            .verify(&message, &batch.signature)
            .is_err()
        {
            return false;
        }
        let state = &mut self.withdrawals;
        let body = digest(&[&message]);
        if let Some(previous) = state.seen.get(&batch.sequence) {
            if previous != &body {
                state.frozen = true;
                return false;
            }
            return true;
        }
        state.seen.insert(batch.sequence, body);
        state.ids.extend(batch.ids.iter().copied());
        while state.seen.contains_key(&(state.cursor + 1)) {
            state.cursor += 1;
        }
        true
    }
}

fn credential(key: &PqdsaKeyPair, pin: &[u8], n: usize, time: u64) -> Checked {
    let leaf = JOINED.issue(n, MEMBERS).unwrap();
    let batch = Batch::issue(&[leaf], key, time);
    verify(batch.header, &batch.signature, pin)
        .unwrap()
        .check(leaf, 0, &[])
        .unwrap()
}

#[test]
fn offline_reconnect_and_peer_delivery_cover_overlapping_credentials() {
    let key = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).unwrap();
    let der = key.public_key().as_der().unwrap();
    let pin = der.as_ref();
    let mut host = Host::new();
    let old = credential(&key, pin, 1, 0);
    let new = credential(&key, pin, 1, TTL / 2);
    let other = credential(&key, pin, 2, 0);
    assert_ne!(old.leaf.jti, new.leaf.jti);
    let first = Revocation::issue(&key, 1, 44_000, vec![other.leaf.jti]);
    let second = Revocation::issue(&key, 2, 45_000, vec![old.leaf.jti, new.leaf.jti]);
    drop(key); // the issuer is unavailable for every decision below
    assert!(host.permits(old, holder(1), 50_000));
    assert!(!Host::new().permits(old, holder(1), TTL));
    // Delay batch 1. Batch 2 must take effect even before first use of the renewal.
    assert!(host.ingest(&second, pin, 51_000));
    assert_eq!(host.withdrawals.cursor, 0);
    assert!(!host.permits(old, holder(1), 51_000));
    assert!(!host.permits(new, holder(1), 51_000));
    assert!(host.permits(other, holder(2), 51_000));
    let mut restarted = Host {
        withdrawals: host.withdrawals.clone(),
        ..Host::new()
    };
    assert!(restarted.ingest(&second, pin, 52_000));
    assert!(restarted.ingest(&first, pin, 52_000));
    assert_eq!(restarted.withdrawals.cursor, 2);
    assert_eq!(restarted.withdrawals.ids.len(), 3);
    assert!(!restarted.permits(other, holder(2), 52_000));
    assert!(!restarted.permits(new, holder(1), 52_000));
}

#[test]
fn untrusted_carriers_cannot_change_state_and_signed_forks_freeze_it() {
    let key = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).unwrap();
    let der = key.public_key().as_der().unwrap();
    let pin = der.as_ref();
    let fake = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).unwrap();
    let mut host = Host::new();
    let user = credential(&key, pin, 1, 0);
    let id = user.leaf.jti;
    let valid = Revocation::issue(&key, 1, 10, vec![[7; 32]]);
    let mut tampered = valid.clone();
    tampered.ids[0] = id;
    for bad in [
        tampered,
        Revocation::issue(&fake, 1, 10, vec![id]),
        Revocation::issue(&key, 0, 10, vec![id]),
        Revocation::issue(&key, 1, 10, vec![]),
        Revocation::issue(&key, 1, 10, vec![id, id]),
        Revocation::issue(&key, 1, 11, vec![id]),
        Revocation::issue(
            &key,
            1,
            10,
            (0..=MAX_IDS).map(holder).map(|h| h.root).collect(),
        ),
    ] {
        assert!(!host.ingest(&bad, pin, 10));
    }
    host.space = [9; 32];
    assert!(!host.ingest(&valid, pin, 10));
    host.space = SPACE;
    assert_eq!(host.withdrawals.cursor, 0);
    assert!(host.ingest(&valid, pin, 10));
    assert!(host.permits(user, holder(1), 10));
    let conflict = Revocation::issue(&key, 1, 10, vec![[8; 32]]);
    assert!(!host.ingest(&conflict, pin, 10));
    assert!(!host.permits(user, holder(1), 10));
}
