//! Synthetic community profile. Real hash paths and ML-DSA signatures,
//! simulated membership authority, network, clock, and verified peer identities.
//! This fixed-width experiment does not assign production wire encodings.
use aws_lc_rs::{
    encoding::AsDer,
    rand::{SecureRandom, SystemRandom},
    signature::{KeyPair, ML_DSA_65, ML_DSA_65_SIGNING, PqdsaKeyPair, UnparsedPublicKey},
};
use std::{collections::HashMap, time::Instant};

type Hash = [u8; 32];
const MAX_BATCH: usize = 1024;
#[path = "community/revocations.rs"]
mod revocations;
use revocations::{MAX_IDS, Revocation, Revocations};

const TTL: u64 = 24 * 60 * 60;
const ISSUER_GENERATION: u64 = 1;
const SPACE: Hash = [1; 32]; // digest of pinned URI, instance nonce and governance key
const MEMBERS: Hash = [2; 32];
const MODS: Hash = [3; 32];
const PLAYERS: Hash = [4; 32];
const COACHES: Hash = [5; 32];

fn digest(parts: &[&[u8]]) -> Hash {
    let mut h = blake3::Hasher::new();
    for part in parts {
        h.update(part);
    }
    *h.finalize().as_bytes()
}

#[derive(Clone, Copy, PartialEq)]
struct Holder {
    root: Hash,
    device: Hash,
}

fn holder(n: usize) -> Holder {
    let id = (n as u64).to_be_bytes();
    Holder {
        root: digest(&[b"test-root", &id]),
        device: digest(&[b"test-device", &id]),
    }
}

// One exact role, one holder. A real issuer uses an unpredictable fresh salt.
#[derive(Clone, Copy)]
struct Leaf {
    holder: Holder,
    role: Hash,
    generation: u64,
    jti: Hash,
    salt: Hash,
}
impl Leaf {
    fn hash(&self) -> Hash {
        digest(&[
            b"quilt/leaf/1",
            &self.holder.root,
            &self.holder.device,
            &self.role,
            &self.generation.to_be_bytes(),
            &self.jti,
            &self.salt,
        ])
    }
}

#[derive(Clone, Copy)]
struct Header {
    space: Hash,
    issued: u64,
    expires: u64,
    count: u32,
    root: Hash,
}

impl Header {
    fn message(&self) -> Vec<u8> {
        [
            b"quilt/batch/1".as_slice(),
            &self.space,
            &ISSUER_GENERATION.to_be_bytes(),
            &self.issued.to_be_bytes(),
            &self.expires.to_be_bytes(),
            &self.count.to_be_bytes(),
            &self.root,
        ]
        .concat()
    }
}

fn pair(a: &Hash, b: &Hash) -> Hash {
    digest(&[b"quilt/node/1", a, b])
}

struct Batch {
    levels: Vec<Vec<Hash>>,
    header: Header,
    signature: Vec<u8>,
}

impl Batch {
    fn issue(leaves: &[Leaf], signer: &PqdsaKeyPair, issued: u64) -> Self {
        assert!((1..=MAX_BATCH).contains(&leaves.len()));
        let mut bottom = leaves.iter().map(Leaf::hash).collect::<Vec<_>>();
        bottom.resize(leaves.len().next_power_of_two(), digest(&[b"quilt/pad/1"]));
        let mut levels = vec![bottom];
        while levels.last().unwrap().len() > 1 {
            let next = levels
                .last()
                .unwrap()
                .chunks_exact(2)
                .map(|p| pair(&p[0], &p[1]))
                .collect();
            levels.push(next);
        }
        let header = Header {
            space: SPACE,
            issued,
            expires: issued + TTL,
            count: leaves.len() as u32,
            root: levels.last().unwrap()[0],
        };
        let mut signature = vec![0; ML_DSA_65_SIGNING.signature_len()];
        let n = signer.sign(&header.message(), &mut signature).unwrap();
        assert_eq!(n, signature.len());
        Self {
            levels,
            header,
            signature,
        }
    }

    fn path(&self, mut index: usize) -> Vec<Hash> {
        self.levels
            .iter()
            .take(self.levels.len() - 1)
            .map(|level| {
                let sibling = level[index ^ 1];
                index >>= 1;
                sibling
            })
            .collect()
    }
}

// Caches only the verified header. Authorization must run on every use.
struct Verified(Header);
fn verify(header: Header, signature: &[u8], pin: &[u8]) -> Option<Verified> {
    let count = header.count as usize;
    if !(1..=MAX_BATCH).contains(&count)
        || header.issued >= header.expires
        || header.expires - header.issued > TTL
    {
        return None;
    }
    UnparsedPublicKey::new(&ML_DSA_65, pin)
        .verify(&header.message(), signature)
        .ok()?;
    Some(Verified(header))
}

impl Verified {
    fn includes(&self, leaf: Leaf, index: usize, path: &[Hash]) -> bool {
        let count = self.0.count as usize;
        if index >= count || path.len() != count.next_power_of_two().ilog2() as usize {
            return false;
        }
        let mut node = leaf.hash();
        for (depth, sibling) in path.iter().enumerate() {
            node = if (index >> depth) & 1 == 0 {
                pair(&node, sibling)
            } else {
                pair(sibling, &node)
            };
        }
        node == self.0.root
    }
}

// Keep a verified leaf bound to its signed validity window, including on renewal.
#[derive(Clone, Copy)]
struct Checked {
    header: Header,
    leaf: Leaf,
}

impl Verified {
    fn check(&self, leaf: Leaf, index: usize, path: &[Hash]) -> Option<Checked> {
        self.includes(leaf, index, path).then_some(Checked {
            header: self.0,
            leaf,
        })
    }
}

struct Host {
    space: Hash,
    role: Hash,
    // Only touched identities need an entry. This model uses per-root
    // generations, so changing one role requires new proofs for that root.
    minimum: HashMap<Hash, u64>,
    withdrawals: Revocations,
}
impl Host {
    fn new() -> Self {
        Self {
            space: SPACE,
            role: MEMBERS,
            minimum: HashMap::new(),
            withdrawals: Revocations::default(),
        }
    }
    fn invalidate(&mut self, root: Hash, generation: u64) {
        let g = self.minimum.entry(root).or_default();
        *g = (*g).max(generation);
    }
    // Precondition: authenticated session, issuer pin and inclusion verified.
    fn permits(&self, checked: Checked, peer: Holder, now: u64) -> bool {
        let Checked { header, leaf } = checked;
        header.space == self.space
            && self.role == leaf.role
            && leaf.holder == peer
            && header.issued <= now
            && now < header.expires
            && self.withdrawals.allows(leaf.jti)
            && leaf.generation >= self.minimum.get(&peer.root).copied().unwrap_or(0)
    }
}

#[derive(Clone, Copy)]
struct Member {
    generation: u64,
    active: bool,
    moderator: bool,
    player: bool,
    coach: bool,
}
impl Member {
    fn change(&mut self, active: bool) {
        self.generation += 1;
        self.active = active;
        if !active {
            self.player = false;
            self.coach = false;
            self.moderator = false;
        }
    }
    fn holds(&self, role: Hash) -> bool {
        self.active
            && match role {
                MEMBERS => true,
                MODS => self.moderator,
                PLAYERS => self.player,
                COACHES => self.coach,
                _ => false,
            }
    }

    fn issue(&self, n: usize, role: Hash) -> Option<Leaf> {
        self.holds(role).then(|| Leaf {
            holder: holder(n),
            role,
            generation: self.generation,
            jti: {
                let mut id = [0; 32];
                SystemRandom::new().fill(&mut id).unwrap();
                id
            },
            salt: digest(&[
                b"fixture",
                &(n as u64).to_be_bytes(),
                &self.generation.to_be_bytes(),
            ]),
        })
    }
}
const JOINED: Member = Member {
    generation: 1,
    active: true,
    moderator: false,
    player: false,
    coach: false,
};

#[test]
fn signed_batch_rejects_substitution_and_malformed_paths() {
    let key = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).unwrap();
    let pin = key.public_key().as_der().unwrap();
    let other = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).unwrap();
    let leaves: Vec<_> = (0..5).map(|n| JOINED.issue(n, MEMBERS).unwrap()).collect();
    let b = Batch::issue(&leaves, &key, 100);
    let v = verify(b.header, &b.signature, pin.as_ref()).unwrap();
    assert!(
        verify(
            b.header,
            &b.signature,
            other.public_key().as_der().unwrap().as_ref()
        )
        .is_none()
    );
    assert!(
        verify(
            Header {
                expires: 100 + TTL + 1,
                ..b.header
            },
            &b.signature,
            pin.as_ref()
        )
        .is_none()
    );
    assert!(
        verify(
            Header {
                space: [9; 32],
                ..b.header
            },
            &b.signature,
            pin.as_ref()
        )
        .is_none()
    );
    let l = leaves[4];
    let path = b.path(4);
    assert!(v.includes(l, 4, &path));
    assert!(!v.includes(l, 5, &path));
    assert!(!v.includes(l, 0, &path));
    assert!(!v.includes(l, 4, &path[1..]));
    assert!(!v.includes(Leaf { role: MODS, ..l }, 4, &path));
    assert!(!v.includes(Leaf { generation: 2, ..l }, 4, &path));
    let checked = v.check(l, 4, &path).unwrap();
    let mut h = Host::new();
    assert!(!h.permits(
        checked,
        Holder {
            device: [4; 32],
            ..l.holder
        },
        100
    ));
    assert!(!h.permits(checked, l.holder, 99));
    h.role = MODS;
    assert!(!h.permits(checked, l.holder, 100));
    h.role = MEMBERS;
    h.space = [9; 32]; // same URI, different instance
    assert!(!h.permits(checked, l.holder, 100));
}

#[test]
fn one_million_members_with_ten_thousand_simultaneous_removals() {
    const TOTAL: usize = 1_000_000;
    const ACTIVE: usize = 100_000;
    let key = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).unwrap();
    let pin = key.public_key().as_der().unwrap();
    let start = Instant::now();
    let mut roster = vec![JOINED; TOTAL];
    let mut online = Host::new();
    let partitioned = Host::new();
    let mut allowed = 0;
    let mut signatures = 0;
    let mut maximum = 0;
    let mut sessions = Vec::with_capacity(ACTIVE);

    // One device per active account. No leaf or signature for idle members.
    for chunk in (0..ACTIVE).collect::<Vec<_>>().chunks(MAX_BATCH) {
        let leaves: Vec<_> = chunk
            .iter()
            .map(|i| roster[*i].issue(*i, MEMBERS).unwrap())
            .collect();
        let batch = Batch::issue(&leaves, &key, 100);
        let v = verify(batch.header, &batch.signature, pin.as_ref()).unwrap();
        for (i, leaf) in leaves.into_iter().enumerate() {
            let path = batch.path(i);
            maximum = maximum.max(path.len());
            let checked = v.check(leaf, i, &path).unwrap();
            assert!(online.permits(checked, leaf.holder, 100));
            sessions.push(checked);
        }

        signatures += 1;
    }
    assert_eq!(signatures, 98);
    assert_eq!(maximum, 10);
    let mut removed = Vec::new();
    for n in (0..ACTIVE).step_by(10) {
        roster[n].change(false);
        removed.push(sessions[n].leaf.jti);
        assert!(roster[n].issue(n, MEMBERS).is_none());
    }
    for (i, ids) in removed.chunks(MAX_IDS).enumerate() {
        let notice = Revocation::issue(&key, i as u64 + 1, 101, ids.to_vec());
        assert!(online.ingest(&notice, pin.as_ref(), 101));
    }
    assert_eq!(online.withdrawals.cursor, 20);
    for (n, checked) in sessions.iter().copied().enumerate() {
        let l = checked.leaf;
        let ok = online.permits(checked, l.holder, 101);
        assert_eq!(ok, roster[n].active);
        allowed += usize::from(ok);
        assert!(partitioned.permits(checked, l.holder, 100 + TTL - 1));
        assert!(!partitioned.permits(checked, l.holder, 100 + TTL));
    }
    assert_eq!(allowed, 90_000);
    assert_eq!(online.withdrawals.ids.len(), 10_000);
    // A legitimate rejoin cannot restore an old proof on a notified host.
    roster[0].change(true);
    let renewed = roster[0].issue(0, MEMBERS).unwrap();
    let one = Batch::issue(&[renewed], &key, 110);
    let v = verify(one.header, &one.signature, pin.as_ref()).unwrap();
    let fresh = v.check(renewed, 0, &[]).unwrap();
    assert!(online.permits(fresh, renewed.holder, 110));
    assert!(!online.permits(sessions[0], renewed.holder, 110));
    println!(
        "{TOTAL} accounts, {ACTIVE} proofs, {signatures} full/partial batches, {allowed} surviving sessions, max {} sibling bytes, elapsed {:?}",
        maximum * 32,
        start.elapsed()
    );
}

#[test]
fn demotion_blocks_renewal_and_does_not_remove_basic_membership() {
    let mut account = Member {
        moderator: true,
        ..JOINED
    };
    let key = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).unwrap();
    let pin = key.public_key().as_der().unwrap();
    let issue = |leaf: Leaf, t: u64| {
        let b = Batch::issue(&[leaf], &key, t);
        verify(b.header, &b.signature, pin.as_ref())
            .unwrap()
            .check(leaf, 0, &[])
            .unwrap()
    };
    let mut host = Host::new();
    host.role = MODS;
    let peer = holder(3);
    let old = issue(account.issue(3, MODS).unwrap(), 10);
    assert!(host.permits(old, peer, 11));
    account.moderator = false;
    account.change(true);
    host.invalidate(peer.root, account.generation);
    assert!(!host.permits(old, peer, 12));
    assert!(account.issue(3, MODS).is_none());
    let member = issue(account.issue(3, MEMBERS).unwrap(), 13);
    assert!(!host.permits(member, peer, 13));
    host.role = MEMBERS;
    assert!(host.permits(member, peer, 13));
    assert!(!host.permits(member, peer, 13 + TTL));
}

// Uniform half-life renewals, ignoring jitter, new joins and retries.
#[test]
fn renewal_volume_and_cold_start_are_different() {
    let interval = TTL / 2;
    assert_eq!(interval, 43_200);
    assert_eq!(interval / 180, 240); // compared to the earlier three-minute cadence
    assert_eq!(100_000u64.div_ceil(interval), 3);
    assert_eq!(1_000_000u64.div_ceil(interval), 24);
    assert_eq!(100_000usize.div_ceil(MAX_BATCH), 98);
}

// The holder signs the specific request after authenticating the server.
// Exporter, challenge, target and operation are fixture values in this test.
#[derive(Clone, Copy)]
struct Open {
    exporter: Hash,
    challenge: Hash,
    target: Hash,
    service: Hash,
    operation: u8,
}
impl Open {
    fn digest(self, assertion: Checked) -> Hash {
        digest(&[
            b"quilt/community/open/1",
            &self.exporter,
            &self.challenge,
            &self.target,
            &self.service,
            &[self.operation],
            &assertion.header.message(),
            &assertion.leaf.hash(),
        ])
    }
}

#[test]
fn copied_membership_cannot_open_another_session_or_service() {
    let issuer = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).unwrap();
    let pin = issuer.public_key().as_der().unwrap();
    let device = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).unwrap();
    let device_public = device.public_key().as_der().unwrap();
    let mut leaf = JOINED.issue(1, MEMBERS).unwrap();
    leaf.holder.device = digest(&[device_public.as_ref()]);
    let batch = Batch::issue(&[leaf], &issuer, 100);
    let checked = verify(batch.header, &batch.signature, pin.as_ref())
        .unwrap()
        .check(leaf, 0, &[])
        .unwrap();
    let specific = Open {
        exporter: [10; 32],
        challenge: [11; 32],
        target: [12; 32],
        service: [13; 32],
        operation: 1,
    };
    let mut sig = vec![0; ML_DSA_65_SIGNING.signature_len()];
    device.sign(&specific.digest(checked), &mut sig).unwrap();
    let accepts = |request: Open, public: &[u8], signature: &[u8]| {
        checked.leaf.holder.device == digest(&[public])
            && UnparsedPublicKey::new(&ML_DSA_65, public)
                .verify(&request.digest(checked), signature)
                .is_ok()
    };
    assert!(accepts(specific, device_public.as_ref(), &sig));
    for changed in [
        Open {
            exporter: [20; 32],
            ..specific
        },
        Open {
            challenge: [21; 32],
            ..specific
        },
        Open {
            target: [22; 32],
            ..specific
        },
        Open {
            service: [23; 32],
            ..specific
        },
        Open {
            operation: 2,
            ..specific
        },
    ] {
        assert!(!accepts(changed, device_public.as_ref(), &sig));
    }
    // Even a valid signature from a different key fails the holder check.
    let impostor = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).unwrap();
    impostor.sign(&specific.digest(checked), &mut sig).unwrap();
    assert!(!accepts(
        specific,
        impostor.public_key().as_der().unwrap().as_ref(),
        &sig
    ));
}

// A community's existing roster, separate from the owner's host policy.
// This fixture gives Coaches control of Players only. Inactive includes bans.
// Authenticated fixture IDs index the roster. &mut serializes each decision.
fn set_role(
    roster: &mut [Member],
    space: Hash,
    actor: usize,
    subject: usize,
    role: Hash,
    enabled: bool,
) -> bool {
    if space != SPACE
        || role != PLAYERS
        || actor == subject
        || !roster.get(actor).is_some_and(|m| m.holds(COACHES))
    {
        return false;
    }
    let Some(member) = roster.get_mut(subject).filter(|m| m.active) else {
        return false;
    };
    if member.player != enabled {
        member.player = enabled;
        member.change(true);
    }
    true
}

#[test]
fn role_managers_cannot_expand_their_scope() {
    let mut roster = [
        Member {
            coach: true,
            ..JOINED
        },
        JOINED,
        Member {
            moderator: true,
            ..JOINED
        },
    ];
    assert!(!set_role(&mut roster, SPACE, 1, 2, PLAYERS, true));
    assert!(!set_role(&mut roster, SPACE, 2, 1, PLAYERS, true));
    assert!(!set_role(&mut roster, SPACE, 0, 0, PLAYERS, true));
    assert!(!set_role(&mut roster, [9; 32], 0, 1, PLAYERS, true));
    for role in [COACHES, MODS, MEMBERS, [8; 32]] {
        assert!(!set_role(&mut roster, SPACE, 0, 1, role, true));
    }
    assert!(!set_role(&mut roster, SPACE, 0, 3, PLAYERS, true));
    roster[2].change(false);
    assert!(!set_role(&mut roster, SPACE, 0, 2, PLAYERS, true));
    assert!(set_role(&mut roster, SPACE, 0, 1, PLAYERS, true));
    assert!(!set_role(&mut roster, SPACE, 1, 0, PLAYERS, true));
    roster[0].coach = false;
    roster[0].change(true);
    assert!(!set_role(&mut roster, SPACE, 0, 1, PLAYERS, false));
    assert!(roster[1].holds(PLAYERS));
    roster[1].change(false);
    roster[1].change(true);
    assert!(!roster[1].holds(PLAYERS));
}

#[test]
fn roster_changes_update_access_without_editing_the_host_rule() {
    let mut roster = [
        Member {
            coach: true,
            ..JOINED
        },
        JOINED,
    ];
    let mut game = Host {
        role: PLAYERS,
        ..Host::new()
    };
    let console = Host {
        role: MODS,
        ..Host::new()
    };
    assert!(roster[0].issue(0, PLAYERS).is_none());
    assert!(roster[1].issue(1, PLAYERS).is_none());
    assert!(set_role(&mut roster, SPACE, 0, 1, PLAYERS, true));

    let key = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).unwrap();
    let pin = key.public_key().as_der().unwrap();
    let player = roster[1].issue(1, PLAYERS).unwrap();
    let batch = Batch::issue(&[player], &key, 100);
    let proof = verify(batch.header, &batch.signature, pin.as_ref())
        .unwrap()
        .check(player, 0, &[])
        .unwrap();
    assert!(game.permits(proof, holder(1), 101));
    assert!(!game.permits(proof, holder(0), 101));
    assert!(!console.permits(proof, holder(1), 101));

    assert!(set_role(&mut roster, SPACE, 0, 1, PLAYERS, false));
    game.invalidate(holder(1).root, roster[1].generation);
    assert!(!game.permits(proof, holder(1), 102));
    assert!(roster[1].issue(1, PLAYERS).is_none());
    assert!(roster[1].issue(1, MEMBERS).is_some());
    assert_eq!(game.role, PLAYERS);
}
