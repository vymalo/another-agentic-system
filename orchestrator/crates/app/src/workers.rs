//! `App` as the application behind the background workers of `orch-workers`: each trait is
//! implemented by delegating to a method `App` already has, so a worker holds no `App` type.

use async_trait::async_trait;
use orch_core::{RetentionClass, ThreadId, Timestamp, UserId, report};
use orch_ports::Ports;
use orch_workers::{
    CloudAgentAuditor, FilePurge, FileSweep, IdleRefusal, IdleSweep, InboxSweep, OrphanSweep,
    ScheduleFirer, UsageSweep,
};

use crate::{App, AppError};

#[async_trait]
impl<P: Ports> IdleSweep for App<P> {
    type Ports = P;

    fn ports(&self) -> &P {
        App::ports(self)
    }

    fn retention_days(&self) -> u32 {
        self.thread_retention_days()
    }

    fn erased(&self, threads: u64) {
        self.retention_removed(RetentionClass::Threads, threads);
    }

    async fn erase_idle(&self, owner: &UserId, id: ThreadId) -> Result<usize, IdleRefusal> {
        match App::erase_idle(self, owner, id).await {
            Ok(n) => Ok(n),
            Err(AppError::ThreadActive(_) | AppError::NotFound | AppError::Contended) => {
                Err(IdleRefusal::Skipped)
            }
            Err(e) => Err(IdleRefusal::Failed(report(&e))),
        }
    }
}

#[async_trait]
impl<P: Ports> CloudAgentAuditor for App<P> {
    async fn audit(&self, pause: std::time::Duration) {
        self.audit_cloud_agents(pause).await;
    }
}

impl<P: Ports> UsageSweep for App<P> {
    type Ports = P;

    fn ports(&self) -> &P {
        App::ports(self)
    }

    fn retention_months(&self) -> u32 {
        self.usage_settings().retention_months
    }

    fn swept(&self, tasks: u64) {
        self.usage_swept(tasks);
    }
}

impl<P: Ports> InboxSweep for App<P> {
    type Ports = P;

    fn ports(&self) -> &P {
        App::ports(self)
    }

    fn inbox_retention_days(&self) -> Option<u32> {
        self.retention().inbox_days
    }

    fn removed(&self, class: RetentionClass, n: u64) {
        self.retention_removed(class, n);
    }
}

impl<P: Ports> FileSweep for App<P> {
    type Ports = P;

    fn ports(&self) -> &P {
        App::ports(self)
    }

    fn files_retention_days(&self) -> Option<u32> {
        // in the bucket's mode the age is the bucket's: no age, so a pass removes nothing
        let retention = self.retention();
        if retention.files_in_bucket {
            None
        } else {
            retention.files_days
        }
    }

    fn removed(&self, files: u64) {
        self.retention_removed(RetentionClass::FilesByAge, files);
    }
}

impl<P: Ports> OrphanSweep for App<P> {
    type Ports = P;

    fn ports(&self) -> &P {
        App::ports(self)
    }

    fn orphan_files_retention_days(&self) -> Option<u32> {
        self.retention().orphan_files_days
    }

    fn removed(&self, objects: u64) {
        self.retention_removed(RetentionClass::OrphanFiles, objects);
    }
}

#[async_trait]
impl<P: Ports> FilePurge for App<P> {
    type Ports = P;

    fn ports(&self) -> &P {
        App::ports(self)
    }

    async fn purge_files(&self, thread: ThreadId, owner: Option<&UserId>) {
        App::purge_files(self, thread, owner).await;
    }
}

#[async_trait]
impl<P: Ports> ScheduleFirer for App<P> {
    type Ports = P;

    fn ports(&self) -> &P {
        App::ports(self)
    }

    async fn fire_due(&self, now: Timestamp, limit: u32) -> usize {
        self.fire_due_schedules(now, limit).await
    }

    async fn import_firings(&self, since: Timestamp, rows: u32) -> usize {
        self.import_agent_firings(since, rows).await
    }
}
