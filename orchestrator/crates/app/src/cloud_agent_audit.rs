//! The report of cloud agents the platform holds and no row here names. It **only reports**: it calls
//! [`CloudAgents::list`] and no other method of the platform, so it never deletes, stops or changes an
//! agent. An agent with no row can also be another orchestrator's, one made by hand, or one a restored
//! database forgot, so what to do with it is the operator's decision.
//!
//! # What is certain, and what is not
//!
//! - **Who is asked.** The orchestrator lists one owner at a time (ADR 0131), so it asks only for the
//!   people the store knows ([`CloudAgentStore::people`]). An agent of anybody else, such as a person
//!   whose account was erased, is never seen.
//! - **What is counted.** An agent the owner's list holds, with an id of that owner, that no row names
//!   ([`CloudAgentStore::find`]) and that is not being deleted.
//! - **Not yet.** It must be so in two complete passes at least [`CLOUD_AGENT_CONFIRM_AFTER`] apart. A
//!   create keeps its row before it asks the platform, and a delete removes the row after the platform
//!   took the delete, so one pass can meet either halfway.
//! - **Unknown.** One list or one read that fails makes the whole pass unknown: nothing is counted.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use orch_cell::Cell;
use orch_core::{BoxError, CloudAgentId, CloudAgentState, Timestamp, report};
use orch_ports::{AgentOwner, CloudAgentStore, CloudAgents};

/// How long an agent is seen with no row before it is counted.
///
/// A create is one write at the platform, bounded by `provisioner.requestTimeoutSecs` (seconds). The
/// platform documents no bound of its own for a write whose caller gave up, so this is far above any
/// request and not derived from one.
pub const CLOUD_AGENT_CONFIRM_AFTER: Duration = Duration::from_secs(30 * 60);

/// The most ids one log line holds.
const LOGGED_IDS: usize = 100;

/// The report. Cheap to clone: clones share what the passes saw.
#[derive(Clone)]
pub struct CloudAgentAudit {
    inner: Arc<dyn Erased>,
    seen: Arc<Cell<Seen>>,
}

impl std::fmt::Debug for CloudAgentAudit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudAgentAudit").finish_non_exhaustive()
    }
}

/// What earlier passes of this process saw.
#[derive(Default)]
struct Seen {
    /// When the first complete pass ended.
    since: Option<Timestamp>,
    /// Each agent with no row, and when it was first seen so.
    first: BTreeMap<CloudAgentId, Timestamp>,
    /// What the last pass can say: `None` when it cannot.
    count: Option<u64>,
}

trait Erased: Send + Sync {
    fn without_a_row(&self, pause: Duration) -> BoxFuture<'_, Result<Vec<CloudAgentId>, BoxError>>;
}

struct Sources<S, C> {
    store: S,
    platform: C,
}

impl<S: CloudAgentStore, C: CloudAgents> Sources<S, C> {
    async fn without_a_row(&self, pause: Duration) -> Result<Vec<CloudAgentId>, BoxError> {
        let mut found = Vec::new();
        for person in self.store.people().await? {
            let owner = AgentOwner::of(&person);
            // The platform first, then the rows: an agent in the list has had its row since before.
            for agent in self.platform.list(&owner).await? {
                if agent.id.owner() == owner.as_str()
                    && agent.state != CloudAgentState::Deleting
                    && self.store.find(&agent.id).await?.is_none()
                {
                    found.push(agent.id);
                }
            }
            tokio::time::sleep(pause).await;
        }
        Ok(found)
    }
}

impl<S: CloudAgentStore, C: CloudAgents> Erased for Sources<S, C> {
    fn without_a_row(&self, pause: Duration) -> BoxFuture<'_, Result<Vec<CloudAgentId>, BoxError>> {
        Box::pin(Sources::without_a_row(self, pause))
    }
}

impl CloudAgentAudit {
    /// The report over a store of rows and the platform.
    pub fn new<S: CloudAgentStore, C: CloudAgents>(store: S, platform: C) -> Self {
        CloudAgentAudit {
            inner: Arc::new(Sources { store, platform }),
            seen: Arc::default(),
        }
    }

    /// One pass, waiting `pause` between two people. `now` is asked when the pass starts and when it
    /// ends.
    pub async fn pass(&self, now: impl Fn() -> Timestamp + Send, pause: Duration) {
        let started = now();
        let found = match self.inner.without_a_row(pause).await {
            Ok(found) => found,
            Err(e) => {
                self.seen.with(|seen| seen.count = None);
                tracing::warn!(
                    error = %report(e.as_ref()),
                    "the cloud agents with no row are unknown: the pass could not be finished"
                );
                return;
            }
        };
        let ended = now();
        let confirm = |since: Timestamp| {
            started.as_second() - since.as_second()
                >= i64::try_from(CLOUD_AGENT_CONFIRM_AFTER.as_secs()).unwrap_or(i64::MAX)
        };
        let (confirmed, count) = self.seen.with(|seen| {
            seen.first = found
                .into_iter()
                .map(|id| {
                    let first = seen.first.get(&id).copied().unwrap_or(ended);
                    (id, first)
                })
                .collect();
            let confirmed: Vec<CloudAgentId> = seen
                .first
                .iter()
                .filter(|(_, first)| confirm(**first))
                .map(|(id, _)| id.clone())
                .collect();
            // Before a second look could confirm anything, a zero would be a claim nobody checked.
            let since = *seen.since.get_or_insert(ended);
            seen.count = confirm(since).then_some(confirmed.len() as u64);
            (confirmed, seen.count)
        });
        if let Some(count) = count.filter(|n| *n > 0) {
            let ids: Vec<&str> = confirmed
                .iter()
                .take(LOGGED_IDS)
                .map(CloudAgentId::as_str)
                .collect();
            tracing::warn!(
                count,
                ids = %ids.join(" "),
                "cloud agents exist on the platform with no row here; nothing was changed"
            );
        }
    }

    /// How many agents the last pass counted; `None` when it cannot say.
    pub fn count(&self) -> Option<u64> {
        self.seen.with(|seen| seen.count)
    }
}
