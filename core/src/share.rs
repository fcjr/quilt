//! The host loop owns admission. Each session borrows exactly one grant lifetime.
use crate::{LIMIT, Sessions, protocol::Service};
use std::time::Duration;
use tokio::{sync::watch, time::timeout};

// Keep the sole sender private. A clone outside this module could silently
// outlive pause and keep every grant of a retired generation alive.
pub struct Share(Phase);

enum Phase {
    Active {
        service: Service,
        lifetime: watch::Sender<()>,
    },
    Paused,
}

pub struct Grant {
    pub service: Service,
    lifetime: watch::Receiver<()>,
}

impl Grant {
    pub async fn withdrawn(&mut self) {
        // The sender never publishes a new value. Dropping it withdraws the entire grant.
        let _ = self.lifetime.changed().await;
    }
}

impl Share {
    pub fn start(service: Service) -> Self {
        let (lifetime, _) = watch::channel(());
        Self(Phase::Active { service, lifetime })
    }

    pub fn resume(&mut self, service: Service) -> bool {
        if !matches!(self.0, Phase::Paused) {
            return false;
        }
        *self = Self::start(service);
        true
    }

    pub fn admit(&self, in_flight: usize) -> Option<Grant> {
        if in_flight >= LIMIT {
            return None;
        }
        match &self.0 {
            Phase::Active { service, lifetime } => Some(Grant {
                service: *service,
                lifetime: lifetime.subscribe(),
            }),
            Phase::Paused => None,
        }
    }

    pub async fn pause(&mut self, sessions: &mut Sessions) {
        self.0 = Phase::Paused;
        // Drain reset notifications concurrently, then abort any stalled work.
        if timeout(Duration::from_secs(2), async {
            while sessions.join_next().await.is_some() {}
        })
        .await
        .is_err()
        {
            sessions.shutdown().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn a_new_grant_cannot_revive_prior_subscribers() -> anyhow::Result<()> {
        let mut active = Share::start([1; 32]);
        let mut old = active.admit(0).unwrap();
        active.pause(&mut Sessions::new()).await;
        assert!(active.admit(0).is_none());
        let fresh = Share::start([2; 32]);
        assert_ne!(old.service, fresh.admit(0).unwrap().service);
        timeout(Duration::from_secs(1), old.withdrawn()).await?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "share_conformance.rs"]
mod conformance;
