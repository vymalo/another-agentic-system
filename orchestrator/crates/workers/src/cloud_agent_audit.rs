//! The report of cloud agents on the platform with no row here: a pass when the process starts and
//! then every [`CloudAgentAuditConfig::interval`]. It only reports, so several replicas may run it,
//! each counting for itself. What a pass does is the application's
//! ([`CloudAgentAuditor::audit`]); this is the loop and its timing.
//!
//! It runs wherever the dispatcher runs (the `worker` and `all` roles).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

/// What the report needs of the application.
#[async_trait]
pub trait CloudAgentAuditor: Send + Sync + 'static {
    /// One pass, waiting `pause` between two people.
    async fn audit(&self, pause: Duration);
}

/// Default of [`CloudAgentAuditConfig::interval`], seconds: an hour.
pub const DEFAULT_CLOUD_AGENT_AUDIT_INTERVAL_SECS: u64 = 3600;
/// Default of [`CloudAgentAuditConfig::pause`], milliseconds, between two people: each is one list at
/// the platform, which reads all its agents to answer it.
pub const DEFAULT_CLOUD_AGENT_AUDIT_PAUSE_MS: u64 = 100;

/// Tunables of the report.
#[derive(Debug, Clone)]
pub struct CloudAgentAuditConfig {
    /// How long it waits between passes.
    pub interval: Duration,
    /// How long a pass waits between two people.
    pub pause: Duration,
}

impl Default for CloudAgentAuditConfig {
    fn default() -> Self {
        CloudAgentAuditConfig {
            interval: Duration::from_secs(DEFAULT_CLOUD_AGENT_AUDIT_INTERVAL_SECS),
            pause: Duration::from_millis(DEFAULT_CLOUD_AGENT_AUDIT_PAUSE_MS),
        }
    }
}

/// The worker. See the module documentation.
pub struct CloudAgentAuditWorker<A: CloudAgentAuditor> {
    app: Arc<A>,
    cfg: CloudAgentAuditConfig,
}

impl<A: CloudAgentAuditor> CloudAgentAuditWorker<A> {
    /// A report over `app`.
    pub fn new(app: Arc<A>, cfg: CloudAgentAuditConfig) -> Arc<Self> {
        Arc::new(CloudAgentAuditWorker { app, cfg })
    }

    /// Runs until `shutdown` is cancelled. A pass cut by the shutdown counts nothing.
    pub async fn run(self: Arc<Self>, shutdown: CancellationToken) {
        loop {
            tokio::select! {
                () = shutdown.cancelled() => break,
                () = self.app.audit(self.cfg.pause) => {}
            }
            tokio::select! {
                () = shutdown.cancelled() => break,
                () = tokio::time::sleep(self.cfg.interval) => {}
            }
        }
    }
}
