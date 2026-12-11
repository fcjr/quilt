//! Small decision model, not a credential parser. All inputs represent already
//! signature-verified, unrevoked facts. Times are seconds with safety margins applied.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Peer {
    root: u64,
    device: u64,
}

struct Evidence {
    holder: Peer,
    issuer: u64,
    claim: &'static str,
    audience: u64,
    issued: u64,
    expires: u64,
}

struct Rule {
    id: u64,
    subject: Peer,
    service: u64,
    expires: u64,
    requires: &'static [(u64, &'static str)],
}

struct Snapshot {
    revision: u64,
    rules: Vec<Rule>,
}

impl Snapshot {
    // A full snapshot in the same pinned authority generation. Equal revision
    // conflicts and signature validation would be handled before this step.
    fn replace(&mut self, next: Self) -> bool {
        if next.revision <= self.revision {
            return false;
        }
        *self = next;
        true
    }

    fn reasons(&self, peer: Peer, service: u64, now: u64, facts: &[Evidence]) -> Vec<u64> {
        self.rules
            .iter()
            .filter(|rule| {
                rule.subject == peer
                    && rule.service == service
                    && now < rule.expires
                    && rule.requires.iter().all(|&(issuer, claim)| {
                        facts.iter().any(|f| {
                            f.holder == peer
                                && f.audience == service
                                && f.issued <= now
                                && now < f.expires
                                && f.expires - f.issued <= MAX_LIFETIME
                                && f.issuer == issuer
                                && f.claim == claim
                        })
                    })
            })
            .map(|r| r.id)
            .collect()
    }
}

const MAX_LIFETIME: u64 = 24 * 60 * 60;
const PHONE: Peer = Peer {
    root: 10,
    device: 1,
};
const LAPTOP: Peer = Peer {
    root: 10,
    device: 2,
};
const PHOTOS: u64 = 44301;
const ADMIN: u64 = 44302;

fn allow(id: u64) -> Rule {
    Rule {
        id,
        subject: PHONE,
        service: PHOTOS,
        expires: 500,
        requires: &[],
    }
}
fn snapshot(revision: u64, rules: Vec<Rule>) -> Snapshot {
    Snapshot { revision, rules }
}

#[test]
fn same_port_is_not_same_service() {
    let view = snapshot(1, vec![allow(1)]);
    assert_eq!(view.reasons(PHONE, PHOTOS, 0, &[]), [1]);
    assert!(view.reasons(PHONE, ADMIN, 0, &[]).is_empty());
    assert!(view.reasons(LAPTOP, PHOTOS, 0, &[]).is_empty());
    assert!(
        view.reasons(Peer { root: 99, ..PHONE }, PHOTOS, 0, &[])
            .is_empty()
    );
}

#[test]
fn withdrawal_and_expiry_recheck_live_authorization() {
    let mut view = snapshot(1, vec![allow(1), allow(2)]);
    assert!(view.replace(snapshot(2, vec![allow(2)])));
    assert_eq!(view.reasons(PHONE, PHOTOS, 1, &[]), [2]);
    assert!(!view.replace(snapshot(1, vec![allow(1), allow(2)])));
    assert_eq!(view.reasons(PHONE, PHOTOS, 300, &[]), [2]);
    assert!(view.reasons(PHONE, PHOTOS, 500, &[]).is_empty());
    assert!(view.replace(snapshot(3, vec![])));
    assert!(view.reasons(PHONE, PHOTOS, 2, &[]).is_empty());
}

#[test]
fn assertions_cannot_be_combined_across_devices_or_services() {
    let view = snapshot(
        1,
        vec![Rule {
            requires: &[(1, "team"), (2, "posture")],
            ..allow(7)
        }],
    );
    let mut facts = [
        Evidence {
            holder: PHONE,
            issuer: 1,
            claim: "team",
            audience: PHOTOS,
            issued: 0,
            expires: 100,
        },
        Evidence {
            holder: LAPTOP,
            issuer: 2,
            claim: "posture",
            audience: PHOTOS,
            issued: 0,
            expires: 50,
        },
    ];
    assert!(view.reasons(PHONE, PHOTOS, 0, &facts).is_empty());
    facts[1].holder = PHONE;
    facts[1].audience = ADMIN;
    assert!(view.reasons(PHONE, PHOTOS, 0, &facts).is_empty());
    facts[1].audience = PHOTOS;
    assert_eq!(view.reasons(PHONE, PHOTOS, 49, &facts), [7]);
    assert!(view.reasons(PHONE, PHOTOS, 50, &facts).is_empty());
}

#[test]
fn issuer_outage_expires_only_the_dependent_reason() {
    let view = snapshot(
        1,
        vec![
            allow(1),
            Rule {
                requires: &[(1, "team")],
                ..allow(2)
            },
        ],
    );
    let mut facts = [Evidence {
        holder: PHONE,
        issuer: 1,
        claim: "team",
        audience: PHOTOS,
        issued: 10,
        expires: 310,
    }];
    assert_eq!(view.reasons(PHONE, PHOTOS, 9, &facts), [1]);
    assert_eq!(view.reasons(PHONE, PHOTOS, 309, &facts), [1, 2]);
    assert_eq!(view.reasons(PHONE, PHOTOS, 310, &facts), [1]);
    // An overlong proof is invalid even if freshly presented.
    facts[0].expires = facts[0].issued + MAX_LIFETIME + 1;
    assert_eq!(view.reasons(PHONE, PHOTOS, 310, &facts), [1]);
    facts[0].issued = 311;
    facts[0].expires = 611;
    assert_eq!(view.reasons(PHONE, PHOTOS, 311, &facts), [1, 2]);
    assert!(view.reasons(PHONE, PHOTOS, 500, &facts).is_empty());
}
