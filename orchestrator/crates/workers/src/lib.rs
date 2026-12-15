//! Background workers of the orchestrator: the schedule worker, the thread, usage, inbox
//! file age and orphan retention sweeps and the file purge sweep. Each is a loop with its timing and its tunables, written
//! against one narrow trait ([`ScheduleFirer`], [`IdleSweep`], [`UsageSweep`], [`FilePurge`]) that
//! the application (`orch-app`) implements by delegating to its own methods. No worker holds the
//! application, and none knows its types.

mod file_sweep;
mod inbox_sweep;
mod orphan_sweep;
mod purge;
mod schedules;
mod thread_sweep;
mod usage_sweep;

pub use file_sweep::{
    DEFAULT_FILE_SWEEP_BATCH, DEFAULT_FILE_SWEEP_INTERVAL_SECS, DEFAULT_FILE_SWEEP_PAUSE_MS,
    FileSweep, FileSweepConfig, FileSweepOutcome, FileSweepWorker,
};
pub use inbox_sweep::{
    DEFAULT_INBOX_SWEEP_BATCH, DEFAULT_INBOX_SWEEP_INTERVAL_SECS, DEFAULT_INBOX_SWEEP_PAUSE_MS,
    InboxSweep, InboxSweepConfig, InboxSweepWorker,
};
pub use orphan_sweep::{
    DEFAULT_ORPHAN_SWEEP_BATCH, DEFAULT_ORPHAN_SWEEP_INTERVAL_SECS, DEFAULT_ORPHAN_SWEEP_PAUSE_MS,
    OrphanSweep, OrphanSweepConfig, OrphanSweepOutcome, OrphanSweepWorker,
};
pub use purge::{
    DEFAULT_PURGE_LEASE_SECS, DEFAULT_PURGE_POLL_SECS, FilePurge, PurgeConfig, PurgeWorker,
};
pub use schedules::{ScheduleConfig, ScheduleFirer, ScheduleWorker};
pub use thread_sweep::{
    DEFAULT_THREAD_SWEEP_BATCH, DEFAULT_THREAD_SWEEP_INTERVAL_SECS, IdleRefusal, IdleSweep,
    TEMPORARY_THREAD_HOURS, ThreadSweepConfig, ThreadSweepWorker,
};
pub use usage_sweep::{
    DEFAULT_USAGE_SWEEP_BATCH, DEFAULT_USAGE_SWEEP_INTERVAL_SECS, DEFAULT_USAGE_SWEEP_PAUSE_MS,
    UsageSweep, UsageSweepConfig, UsageSweepWorker,
};
