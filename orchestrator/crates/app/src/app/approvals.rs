//! The calls a person may still answer (`approvals/v1`, ADR 0135): what the client lists before it
//! answers. Answering is [`App::submit`](super::App::submit) with `Input::Approval`.
//!
//! Only the thread's owner reads them: the ask is the owner's alone, so another person's thread,
//! a shared reader's included, is a 404.

use orch_core::{EventBody, EventKind, ThreadId, ToolApprovalAsked};
use orch_ports::{Ports, ThreadStore};

use super::App;
use crate::{AppError, Permission, Requester};

/// A call that waits, with the `seq` and the time of the ask that logged it.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingApproval {
    /// The ask as the agent sent it.
    pub asked: ToolApprovalAsked,
    /// The `seq` of the `tool_approval_asked` event.
    pub seq: i64,
    /// When it was logged.
    pub at: jiff::Timestamp,
}

impl<P: Ports> App<P> {
    /// The calls of `thread` that wait for the person: none, or the one the job holds (the ledger
    /// is the truth; the log gives the words). Reads one thread row and, when a call waits, the
    /// asks of the log.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not the person's, [`AppError::Forbidden`]
    /// without `thread.read`.
    pub async fn pending_approvals(
        &self,
        who: &impl Requester,
        thread: ThreadId,
    ) -> Result<Vec<PendingApproval>, AppError> {
        let access = self.access(who);
        if !access.has(Permission::ThreadRead) {
            return Err(AppError::missing_permission(Permission::ThreadRead));
        }
        let record = self
            .ports
            .store()
            .get_thread(None, thread)
            .await?
            .ok_or(AppError::NotFound)?;
        // the person's own thread, or a chat of a project they are in: its readers see what the agent waits for, and the
        // person who asked answers it
        let record = self
            .readable(&access, Permission::ThreadRead, record)
            .await?;
        if &record.owner != who.user() && !orch_core::ProjectThreads::is_key(&record.owner) {
            return Err(AppError::NotFound);
        }
        let Some(open) = record.job.approval.open.as_deref() else {
            return Ok(Vec::new());
        };
        let mut after = 0;
        let mut found = None;
        loop {
            let page = self
                .ports
                .store()
                .list_events_of_kind(thread, EventKind::ToolApprovalAsked, after, 200)
                .await?;
            let Some(last) = page.last().map(|e| e.seq) else {
                break;
            };
            for event in page {
                if let EventBody::ToolApprovalAsked(asked) = &event.body
                    && asked.call_id == open
                {
                    found = Some(PendingApproval {
                        asked: asked.clone(),
                        seq: event.seq,
                        at: event.at,
                    });
                }
            }
            after = last;
        }
        Ok(found.into_iter().collect())
    }
}
