//! [`GithubDeliveryLedger`] and [`GithubAppRegistry`] in memory: for tests and a deployment of one replica.

use std::collections::HashMap;
use std::sync::Arc;

use futures::future::BoxFuture;
use jiff::{SignedDuration, Timestamp};
use orch_cell::Cell;

use super::MemoryStore;
use crate::github_apps::{
    Counts, Decision, GithubAppEntry, GithubAppRegistry, GithubAppsError, GithubDeliveryLedger,
    GithubLimits, Ingested, NewDelivery, RowFor, effective,
};
use crate::{Received, ThreadStore};

/// One recorded delivery.
#[derive(Debug, Clone)]
struct Seen {
    hook: String,
    delivery_id: String,
    digest: String,
    at: Timestamp,
    decision: Decision,
    sender: Option<String>,
}

/// The ledger, over a [`MemoryStore`] that holds the inbox.
#[derive(Debug, Clone)]
pub struct MemoryGithubLedger {
    store: MemoryStore,
    seen: Arc<Cell<Vec<Seen>>>,
}

impl MemoryGithubLedger {
    /// A ledger writing its rows to `store`.
    #[must_use]
    pub fn new(store: MemoryStore) -> Self {
        Self {
            store,
            seen: Arc::new(Cell::new(Vec::new())),
        }
    }

    /// How many deliveries are held (a test reads it).
    #[must_use]
    pub fn len(&self) -> usize {
        self.seen.with(|s| s.len())
    }

    /// Whether none is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl GithubDeliveryLedger for MemoryGithubLedger {
    fn ingest<'a>(
        &'a self,
        d: NewDelivery,
        limits: GithubLimits,
        now: Timestamp,
        row: RowFor<'a>,
    ) -> BoxFuture<'a, Result<Ingested, GithubAppsError>> {
        Box::pin(async move {
            let retain = SignedDuration::try_from(d.retain).unwrap_or(SignedDuration::MAX);
            let hour = SignedDuration::from_secs(3600);
            let outcome = self.seen.with(|seen| {
                seen.retain(|s| now.duration_since(s.at) <= retain);
                if seen.iter().any(|s| {
                    s.hook == d.hook && (s.delivery_id == d.delivery_id || s.digest == d.digest)
                }) {
                    return None;
                }
                let recent = |s: &&Seen| s.hook == d.hook && now.duration_since(s.at) < hour;
                let counts = Counts {
                    acted: u32::try_from(
                        seen.iter()
                            .filter(recent)
                            .filter(|s| s.decision != Decision::Ignored)
                            .count(),
                    )
                    .unwrap_or(u32::MAX),
                    starts: u32::try_from(
                        seen.iter()
                            .filter(recent)
                            .filter(|s| s.decision == Decision::Start)
                            .count(),
                    )
                    .unwrap_or(u32::MAX),
                    sender_starts: u32::try_from(
                        seen.iter()
                            .filter(recent)
                            .filter(|s| s.decision == Decision::Start && s.sender == d.sender)
                            .count(),
                    )
                    .unwrap_or(u32::MAX),
                };
                let decision = effective(d.wanted, counts, limits);
                seen.push(Seen {
                    hook: d.hook.clone(),
                    delivery_id: d.delivery_id.clone(),
                    digest: d.digest.clone(),
                    at: now,
                    decision,
                    sender: d.sender.clone(),
                });
                Some(decision)
            });
            let Some(decision) = outcome else {
                return Ok(Ingested::Duplicate);
            };
            if let Some(new) = row(decision) {
                let received = self
                    .store
                    .receive(new, now)
                    .await
                    .map_err(|e| GithubAppsError(e.to_string()))?;
                debug_assert!(matches!(received, Received::Stored { .. }));
            }
            Ok(Ingested::Stored { decision })
        })
    }
}

/// A registry that holds its Apps in memory.
#[derive(Debug, Clone, Default)]
pub struct MemoryGithubApps {
    apps: Arc<Cell<HashMap<String, GithubAppEntry>>>,
}

impl MemoryGithubApps {
    /// An empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or replaces an App.
    pub fn insert(&self, app: GithubAppEntry) {
        self.apps.with(|apps| {
            apps.insert(app.hook.clone(), app);
        });
    }
}

impl GithubAppRegistry for MemoryGithubApps {
    fn find<'a>(
        &'a self,
        hook: &'a str,
    ) -> BoxFuture<'a, Result<Option<GithubAppEntry>, GithubAppsError>> {
        Box::pin(async move { Ok(self.apps.with(|apps| apps.get(hook).cloned())) })
    }
}
