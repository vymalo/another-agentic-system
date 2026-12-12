//! What the retention sweeps removed (ADR 0094, decision 8): the counter
//! `retention_removed_total{class}`, for this process. The class is the only label, one of the
//! fixed values of [`RetentionClass`]; no thread, person, agent or path is ever a label.

use std::sync::atomic::{AtomicU64, Ordering};

use orch_core::RetentionClass;
use orch_ports::Ports;

use super::App;

#[derive(Debug, Default)]
pub(crate) struct RetentionCounters {
    removed: [AtomicU64; RetentionClass::ALL.len()],
}

/// The counter of rows, runs and objects the retention sweeps of this process removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetentionStats {
    /// `retention_removed_total{class}`, one entry per class, in [`RetentionClass::ALL`] order.
    pub removed: [(RetentionClass, u64); RetentionClass::ALL.len()],
}

impl<P: Ports> App<P> {
    /// A sweep of `class` removed `n` rows, runs or objects.
    pub fn retention_removed(&self, class: RetentionClass, n: u64) {
        self.retention_counters.removed[class.index()].fetch_add(n, Ordering::Relaxed);
    }

    /// The counter of what the retention sweeps of this process removed, by class.
    pub fn retention_stats(&self) -> RetentionStats {
        let c = &self.retention_counters;
        RetentionStats {
            removed: RetentionClass::ALL
                .map(|class| (class, c.removed[class.index()].load(Ordering::Relaxed))),
        }
    }
}
