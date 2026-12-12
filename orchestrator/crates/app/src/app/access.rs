//! Finding a thread for a caller: the read and write checks that every thread operation starts with, and
//! the artifact reads that follow the same checks.

use orch_core::{ThreadId, ThreadRecord, UserId};
use orch_ports::{
    ArtifactError, ArtifactKey, ArtifactMeta, ArtifactStore, ByteStream, Clock, Ports, ThreadStore,
};

use super::downloads::ReadableFile;
use super::{App, artifact_key, denied_agent};
use crate::{Access, AppError, Denied, Permission, Requester, Resource};

impl<P: Ports> App<P> {
    /// The thread `id` when it exists and `who` may act on it (`thread.write`); `None` when
    /// nothing has this id; otherwise what acting on someone else's thread is
    /// ([`AppError::NotFound`], whatever their roles: ADR 0039).
    ///
    /// The three-way answer is for surfaces that let the consumer choose thread ids: `None`
    /// means the id is free to create, and someone else's thread must look like any other
    /// refusal to the caller.
    pub async fn find_thread(
        &self,
        who: &impl Requester,
        id: ThreadId,
    ) -> Result<Option<ThreadRecord>, AppError> {
        match self.ports.store().get_thread(None, id).await? {
            Some(thread) => self.for_writing(&self.access(who), thread).map(Some),
            None => Ok(None),
        }
    }

    /// The thread `id` when it exists and is the person's own, `None` when nothing has this id,
    /// [`AppError::NotFound`] for someone else's, whatever the person's roles are: the question of
    /// an id that is free to take.
    pub(super) async fn find_own_thread(
        &self,
        user: &UserId,
        id: ThreadId,
    ) -> Result<Option<ThreadRecord>, AppError> {
        match self.ports.store().get_thread(None, id).await? {
            Some(thread) if &thread.owner == user => Ok(Some(thread)),
            Some(_) => Err(AppError::NotFound),
            None => Ok(None),
        }
    }

    /// `thread` for reading, or why not: [`AppError::Forbidden`] when no role holds `permission`
    /// (`thread.read`, or `artifact.read`), and [`AppError::NotFound`] when the person's scope
    /// does not reach it: a thread that is not theirs does not exist for them (ADR 0033, ADR
    /// 0039).
    pub(super) fn for_reading(
        &self,
        access: &Access<'_>,
        permission: Permission,
        thread: ThreadRecord,
    ) -> Result<ThreadRecord, AppError> {
        match access.check(
            permission,
            &Resource::Thread {
                owner: &thread.owner,
            },
        ) {
            Ok(()) => Ok(thread),
            Err(Denied::Permission(p)) => Err(AppError::missing_permission(p)),
            Err(Denied::OutOfScope(_) | Denied::Audience(_)) => Err(AppError::NotFound),
        }
    }

    /// `thread` for acting on (`thread.write`), or why not: [`AppError::Forbidden`] when no role
    /// holds it, and [`AppError::NotFound`] for a thread that is not the person's: no role acts
    /// on, or reads, another person's thread (ADR 0039).
    fn for_writing(
        &self,
        access: &Access<'_>,
        thread: ThreadRecord,
    ) -> Result<ThreadRecord, AppError> {
        let resource = Resource::Thread {
            owner: &thread.owner,
        };
        match access.check(Permission::ThreadWrite, &resource) {
            Ok(()) => Ok(thread),
            Err(Denied::Permission(p)) => Err(AppError::missing_permission(p)),
            Err(Denied::OutOfScope(_) | Denied::Audience(_)) => Err(AppError::NotFound),
        }
    }

    /// The thread `id` for acting on it ([`for_writing`](Self::for_writing)); a thread that does
    /// not exist is [`AppError::NotFound`].
    pub(super) async fn writable_thread(
        &self,
        access: &Access<'_>,
        id: ThreadId,
    ) -> Result<ThreadRecord, AppError> {
        // The permission first, so that what is refused for a missing permission is refused for
        // every id alike.
        if !access.has(Permission::ThreadWrite) {
            return Err(AppError::missing_permission(Permission::ThreadWrite));
        }
        let thread = self
            .ports
            .store()
            .get_thread(None, id)
            .await?
            .ok_or(AppError::NotFound)?;
        self.for_writing(access, thread)
    }

    /// A message to the agent of `thread` takes `agent.invoke` for it, beside `thread.write`: a
    /// role grants it over the agent, **and** the agent's audience lets the person in (ADR 0045).
    /// A thread whose agent the person may no longer use is therefore **read-only** for them: they
    /// read it, and everything they could write to the agent is a 403 (decision 1.8).
    ///
    /// The agent is read from the registry now, as sending will; one the registry does not list has
    /// no audience to keep the person out of, and the dispatcher says it is no longer listed. A
    /// registry that cannot say is [`AppError::RegistryUnavailable`].
    /// Refuses, before anything is written or sent, a person who has used the token allowance of
    /// their roles in the current UTC month (ADR 0081, `limits.tokensPerPeriod`), read from the
    /// usage ledger (ADR 0065). Nothing is read when no allowance is set, which is the default.
    pub(super) async fn check_allowance(
        &self,
        access: &Access<'_>,
        user: &UserId,
    ) -> Result<(), AppError> {
        let Some(limit) = access.tokens_per_period() else {
            return Ok(());
        };
        let month = orch_core::UsageMonth::of(self.ports.clock().now());
        let totals = orch_ports::UsageLedger::month(self.ports.store(), user, month).await?;
        let used = totals.models.iter().fold(0_u64, |sum, line| {
            sum.saturating_add(line.tokens.total_tokens)
        });
        if used >= limit {
            return Err(AppError::AllowanceSpent { limit, used });
        }
        Ok(())
    }

    pub(super) async fn may_invoke(
        &self,
        access: &Access<'_>,
        thread: &ThreadRecord,
    ) -> Result<(), AppError> {
        // The thread keeps the id it was created with, which may be an alias since (ADR 0049):
        // the roles speak of the canonical one.
        let id = self.agents.canonical(&thread.target.agent_id);
        access
            .check_scope(Permission::AgentInvoke, &id)
            .map_err(|denied| denied_agent(denied, &id))?;
        let Some(entry) = self.resolve_agent(&id).await? else {
            return Ok(());
        };
        access
            .check(
                Permission::AgentInvoke,
                &Resource::Agent {
                    id: &id,
                    audience: &entry.audience,
                },
            )
            .map_err(|denied| denied_agent(denied, &id))
    }

    /// A file of a thread, for the person who may read it (`GET /api/threads/{id}/artifacts/{sha256}`,
    /// ADR 0032): its meta and its content as a stream, never held whole.
    ///
    /// **The access rule is the permission `artifact.read`** (ADR 0033), over the thread the file
    /// belongs to: the thread's owner, and nobody else (ADR 0039). Another person's thread is
    /// `NotFound`, so is a file that is not there, a hash that is not
    /// 64 lowercase hex digits, and a deployment with no artifact store; a person whose roles hold
    /// no `artifact.read` is `Forbidden`. No caller of this method decides who may read.
    ///
    /// # Errors
    /// [`AppError::NotFound`]; [`AppError::Forbidden`]; [`AppError::Artifacts`] when the store
    /// fails.
    pub async fn open_artifact(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        sha256: &str,
    ) -> Result<(ArtifactMeta, ByteStream), AppError> {
        let file = self.readable_artifact(who, thread, sha256).await?;
        self.open_readable(&file).await
    }

    /// The checks of [`open_artifact`](Self::open_artifact) without the opening: the file
    /// `sha256` of `thread` as one the caller may read. Whether the store holds it is for
    /// [`open_readable`](Self::open_readable) or [`readable_meta`](Self::readable_meta) to say.
    ///
    /// # Errors
    /// As [`open_artifact`](Self::open_artifact), except that a file the store does not hold is
    /// found out later.
    pub async fn readable_artifact(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        sha256: &str,
    ) -> Result<ReadableFile, AppError> {
        let access = self.access(who);
        if !access.has(Permission::ArtifactRead) {
            return Err(AppError::missing_permission(Permission::ArtifactRead));
        }
        let record = self
            .ports
            .store()
            .get_thread(None, thread)
            .await?
            .ok_or(AppError::NotFound)?;
        self.for_reading(&access, Permission::ArtifactRead, record)?;
        Ok(ReadableFile::new(
            artifact_key(thread, sha256)?,
            super::downloads::Reader::Owner,
        ))
    }

    /// The file `key` from the artifact store, whoever asks: the caller has decided they may. A
    /// file that is not there and a deployment with no store are both [`AppError::NotFound`].
    pub(super) async fn fetch_key(
        &self,
        key: &ArtifactKey,
    ) -> Result<(ArtifactMeta, ByteStream), AppError> {
        match self.ports.artifacts().get(key).await {
            Ok(Some(found)) => Ok(found),
            Ok(None) => Err(self.missing_file(key).await),
            Err(ArtifactError::NotConfigured) => Err(AppError::NotFound),
            Err(e) => Err(e.into()),
        }
    }

    /// What a file the store does not hold is: [`AppError::FileErased`] when the retention sweep
    /// erased the files of its thread for age (ADR 0094), else [`AppError::NotFound`]. A store that
    /// cannot say is the store's error, not a guess.
    pub(super) async fn missing_file(&self, key: &ArtifactKey) -> AppError {
        match self.ports.store().files_erased(key.thread()).await {
            Ok(true) => AppError::FileErased,
            Ok(false) => AppError::NotFound,
            Err(e) => e.into(),
        }
    }
}
