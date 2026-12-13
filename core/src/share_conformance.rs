//! Compare runtime observations with the table emitted by the checked Lean model.
use super::*;
use crate::LIMIT;
use futures_util::FutureExt;
use std::fmt::Write;

fn phase(share: &Share) -> &'static str {
    match &share.0 {
        Phase::Active { .. } => "active",
        Phase::Paused => "paused",
    }
}

#[tokio::test]
async fn matches_lean_transitions() {
    let mut rows = String::new();
    for initial in ["active", "paused"] {
        for event in ["pause", "resume", "available", "full"] {
            let mut share = Share::start([1; 32]);
            let mut sessions = Sessions::new();
            let mut prior = share.admit(0).unwrap();
            if initial == "paused" {
                share.pause(&mut sessions).await;
            }

            let allowed = match event {
                "pause" => {
                    share.pause(&mut sessions).await;
                    false
                }
                "resume" => {
                    let started = share.resume([2; 32]);
                    assert_eq!(started, initial == "paused");
                    let expected = if started { [2; 32] } else { [1; 32] };
                    assert_eq!(share.admit(0).unwrap().service, expected);
                    false
                }
                "available" => share.admit(LIMIT - 1).is_some(),
                "full" => {
                    assert!(share.admit(usize::MAX).is_none());
                    share.admit(LIMIT).is_some()
                }
                _ => unreachable!(),
            };
            let lifetime = if prior.withdrawn().now_or_never().is_some() {
                "dead"
            } else {
                "live"
            };
            let outcome = if allowed { "admit" } else { "none" };
            writeln!(
                rows,
                "{initial} {event} {} {lifetime} {outcome}",
                phase(&share)
            )
            .unwrap();
        }
    }
    assert_eq!(rows, include_str!("../proofs/Transitions.txt"));
}

#[tokio::test]
async fn a_reused_service_label_cannot_revive_a_local_task() {
    let mut share = Share::start([9; 32]);
    let mut old = share.admit(0).unwrap();
    share.pause(&mut Sessions::new()).await;
    assert!(share.resume([9; 32]));
    let mut new = share.admit(0).unwrap();
    assert!(old.withdrawn().now_or_never().is_some());
    assert!(new.withdrawn().now_or_never().is_none());
}
