//! The transition + commit loop: how an input becomes events, the claims it is committed under, and the
//! retry when another writer won.

use std::borrow::Cow;

use orch_core::{
    AgentTarget, Command, Input, Job, TaskKind, TeamEvent, ThreadId, ThreadRecord, ThreadState,
    Timestamp, TransitionError, UserId, transition,
};
use orch_ports::{
    Admission, BindingUpdate, Clock, Commit, CommitOutcome, IdGen, InboxFinal, InboxId, InboxLease,
    Lease, NewEvent, NewOutbox, NewTimer, OutboxFinal, OutboxPayload, Ports, SharingChange,
    StoreError, ThreadStore, Topic,
};
use tokio::time::Instant;

use super::tools::is_somebody_elses;
use super::{ADMISSION_POLL, Admit, App, ApplyOutcome, Claim, describe_watch_key, drop_step_io};
use crate::{AppError, Requester};

/// Puts the origin of a GitHub delivery on the notification messages its commit writes: the repository, the number
/// and the kind of event of this delivery, which a client reads to say where the message came from. A message that is
/// not a notification, and an origin that fails [`orch_core::HookOrigin::is_sound`], get nothing.
pub(super) fn stamp_hook(commit: &mut Commit, hook: Option<&orch_core::HookOrigin>) {
    let Some(hook) = hook.filter(|h| h.is_sound()) else {
        return;
    };
    for event in &mut commit.events {
        if let orch_core::EventBody::UserMessage(m) = &mut event.body
            && m.source == Some(orch_core::MessageSource::Notification)
        {
            m.hook = Some(Box::new(hook.clone()));
        }
    }
}

impl<P: Ports> App<P> {
    /// Turns commands into one store commit. The first appended event carries `key`, the
    /// following ones `key#1`, `key#2`, …
    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_commit(
        &self,
        target: &AgentTarget,
        new_state: ThreadState,
        job: Option<Job>,
        cmds: Vec<Command>,
        key: Option<&str>,
        binding: Option<BindingUpdate>,
        now: Timestamp,
    ) -> Commit {
        // The delegation a new job sends opens a new A2A task, whatever the binding says of the
        // last one (ADR 0021): a thread that failed while blocked still has an `input-required`
        // task, which the next job must not continue.
        let new_job = cmds.iter().any(|c| {
            matches!(c, Command::Append(d) if matches!(d.body, orch_core::EventBody::JobStarted(_)))
        });
        let mut events = Vec::new();
        let mut outbox = Vec::new();
        let mut watches = Vec::new();
        let mut timers = Vec::new();
        let mut title = None;
        let mut description = None;
        let mut sharing = None;
        // The commit that starts the job after a Stop & send supersedes the unsent delegations of
        // the abandoned job (ADR 0036): the store finishes them in the same transaction, before
        // it inserts the delegation of the new job, so that one is the next the dispatcher
        // claims, never behind them, and a commit that loses a race skips nothing.
        let mut skip_unsent_delegates = false;
        for cmd in cmds {
            match cmd {
                Command::Append(draft) => {
                    let idempotency_key = key.map(|k| match events.len() {
                        0 => k.to_owned(),
                        n => format!("{k}#{n}"),
                    });
                    let mut body = draft.body;
                    // A message written under a GitHub delivery's key is a background notification: the log
                    // says so, so a reader needs no key.
                    if let (orch_core::EventBody::UserMessage(m), Some(k)) = (&mut body, key) {
                        m.source = m.source_of(&draft.actor, Some(k));
                    }
                    events.push(NewEvent {
                        at: now,
                        actor: draft.actor,
                        body,
                        idempotency_key,
                    });
                }
                Command::Delegate {
                    text,
                    catalog,
                    mentions,
                    parts,
                    tier,
                    tier_cap,
                    network,
                    locale,
                    pick,
                    signed_prompt,
                    client,
                    subject,
                } => outbox.push(NewOutbox {
                    id: orch_ports::OutboxId(self.ports.ids().new_id()),
                    payload: OutboxPayload::Delegate {
                        text,
                        release: target.release.clone(),
                        new_job,
                        ui_catalog: catalog,
                        mentions,
                        parts,
                        tier,
                        tier_cap,
                        network,
                        locale,
                        pick,
                        // The person's envelope rides the row, never the log (ADR 0087): the
                        // dispatcher puts it on the agent's request, byte for byte.
                        signed_prompt,
                        // And the client the token named: the dispatcher names it in the
                        // statement it signs, and the row keeps it so a redelivery signs the
                        // same `azp`.
                        client,
                        // The credential's subject, named as the statement's `sub` — never the
                        // owner key — and kept for the same reason.
                        subject,
                    },
                }),
                // A message to a running job (ADR 0036): the dispatcher sends it into the agent's
                // task when the agent's live card lists `steer/v1`, else it becomes the delegation
                // this row holds the words of, which reaches the agent after its turn. The row
                // keeps what that delegation would carry (the mentions too: a steer tells the agent
                // whom the person mentioned, as a delegation does), so the fallback is today's
                // delivery.
                Command::Steer {
                    text,
                    catalog,
                    mentions,
                    parts,
                    tier,
                    tier_cap,
                    network,
                    locale,
                    pick,
                    signed_prompt,
                    client,
                    subject,
                } => outbox.push(NewOutbox {
                    id: orch_ports::OutboxId(self.ports.ids().new_id()),
                    payload: OutboxPayload::Steer {
                        text,
                        release: target.release.clone(),
                        ui_catalog: catalog,
                        mentions,
                        parts,
                        tier,
                        tier_cap,
                        network,
                        locale,
                        pick,
                        signed_prompt,
                        client,
                        subject,
                    },
                }),
                Command::DelegateAction {
                    action,
                    catalog,
                    tier,
                    tier_cap,
                    network,
                } => outbox.push(NewOutbox {
                    id: orch_ports::OutboxId(self.ports.ids().new_id()),
                    payload: OutboxPayload::Action {
                        action,
                        at: now,
                        release: target.release.clone(),
                        ui_catalog: catalog,
                        tier,
                        tier_cap,
                        network,
                    },
                }),
                // The person's decision on a held tool call (`approvals/v1`): a `delegate` row of
                // its own kind, which the dispatcher sends into the waiting task.
                Command::DelegateApproval {
                    call_id,
                    decision,
                    tier,
                    tier_cap,
                    network,
                } => outbox.push(NewOutbox {
                    id: orch_ports::OutboxId(self.ports.ids().new_id()),
                    payload: OutboxPayload::Approval {
                        call_id,
                        decision,
                        release: target.release.clone(),
                        tier,
                        tier_cap,
                        network,
                    },
                }),
                Command::Resume => outbox.push(NewOutbox {
                    id: orch_ports::OutboxId(self.ports.ids().new_id()),
                    payload: OutboxPayload::Resume {
                        release: target.release.clone(),
                    },
                }),
                // Said by the commit itself: the store finishes the abandoned job's unsent rows in
                // the transaction that writes this commit's, so none of those is touched.
                Command::DropQueued { .. } => skip_unsent_delegates = true,
                // Follow a round of the thread's child session without sending anything (ADR
                // 0072): a `delegate` row for the claim, the lease and the per-thread order, which
                // the dispatcher takes to a follow of the round's task and never to a send.
                Command::Observe {
                    session,
                    round,
                    task_id,
                    by,
                } => outbox.push(NewOutbox {
                    id: orch_ports::OutboxId(self.ports.ids().new_id()),
                    payload: OutboxPayload::Observe {
                        session,
                        round,
                        task_id,
                        by,
                    },
                }),
                // A person's start and close of a session (ADR 0072): `steer` rows, which the
                // dispatcher takes to a send of its own and never to a steer.
                Command::StartSession {
                    request,
                    agent,
                    description,
                    text,
                    keep_open,
                    tier,
                    tier_cap,
                    network,
                    signed_prompt,
                } => outbox.push(NewOutbox {
                    id: orch_ports::OutboxId(self.ports.ids().new_id()),
                    payload: OutboxPayload::SessionStart {
                        request,
                        agent,
                        description,
                        text,
                        keep_open,
                        tier,
                        tier_cap,
                        network,
                        signed_prompt,
                    },
                }),
                Command::CloseSession { cancel } => outbox.push(NewOutbox {
                    id: orch_ports::OutboxId(self.ports.ids().new_id()),
                    payload: OutboxPayload::SessionClose { cancel },
                }),
                Command::RequestCancel { job } => outbox.push(NewOutbox {
                    id: orch_ports::OutboxId(self.ports.ids().new_id()),
                    payload: OutboxPayload::Cancel { job: Some(job) },
                }),
                // Both are written in this commit: the watch also re-arms the reports that
                // were parked waiting for it, and the timer becomes an inbox row that the
                // store makes due `after` this commit's `now` (the core never reads a clock).
                Command::Watch { key } => {
                    // The two sides of a CI match log the same key (here, and in `receive`), so a
                    // report that never finds its job can be compared by eye with what the job
                    // watches: a repository spelled differently shows at once.
                    let (repository, short_sha) = describe_watch_key(key.as_str());
                    tracing::info!(
                        watch_key = %key,
                        repository,
                        short_sha,
                        "watching for the CI reports of a pushed commit"
                    );
                    watches.push(key);
                }
                Command::Schedule { after, timer } => timers.push(NewTimer {
                    id: InboxId(self.ports.ids().new_id()),
                    after,
                    timer,
                }),
                Command::ScheduleBefore { at, timer } => timers.push(NewTimer {
                    id: InboxId(self.ports.ids().new_id()),
                    after: ahead_of(at, self.ports.clock().now()),
                    timer,
                }),
                // Stored with the `thread_titled` event that says so, in this commit.
                Command::SetTitle(new) => title = Some(new),
                // Stored with the `thread_shared` or `thread_unshared` event that says so, in this
                // commit (ADR 0040): the log has the digest of the nonce, the row has the nonce.
                Command::SetSharing { level, nonce } => {
                    sharing = Some(SharingChange::Set { level, nonce });
                }
                Command::ClearSharing => sharing = Some(SharingChange::Clear),
                // The request is an outbox row in this commit, so it cannot be lost or made
                // twice; the dispatcher asks the model and feeds the answer back. With no title
                // model configured nothing is asked: the ledger has counted the ask, and the
                // thread keeps the first message's words.
                Command::RequestTitle { ask } => {
                    if self.cfg.tasks.contains_key(&TaskKind::Title) {
                        outbox.push(NewOutbox {
                            id: orch_ports::OutboxId(self.ports.ids().new_id()),
                            payload: OutboxPayload::Title { ask },
                        });
                    }
                }
                // Stored with the `thread_described` event that says so, in this commit; empty
                // clears it.
                Command::SetDescription(new) => description = Some(new),
                // As the title's request: an outbox row in this commit, only when the description
                // task is configured (the ledger has counted the ask either way).
                Command::RequestDescription { job } => {
                    if self.cfg.tasks.contains_key(&TaskKind::Description) {
                        outbox.push(NewOutbox {
                            id: orch_ports::OutboxId(self.ports.ids().new_id()),
                            payload: OutboxPayload::Description { job },
                        });
                    }
                }
                // As the description's request: an outbox row in this commit, only when the
                // suggestions task is configured (the ledger has counted the ask either way).
                Command::RequestSuggestions { job } => {
                    if self.cfg.tasks.contains_key(&TaskKind::Suggestions) {
                        outbox.push(NewOutbox {
                            id: orch_ports::OutboxId(self.ports.ids().new_id()),
                            payload: OutboxPayload::Suggestions { job },
                        });
                    }
                }
                // An ask of a mentioned agent (ADR 0026): the row that sends it is written in the
                // commit that logs `ask_started` and arms its deadline, so none of the three can
                // be had without the others. It is an unordered row: it waits behind neither
                // the thread's delegation nor another ask. The dispatcher does not send it yet.
                Command::Ask {
                    job,
                    ask,
                    agent,
                    depth,
                    text,
                    continue_task,
                    reference_task_ids,
                    context,
                    tier_cap,
                } => outbox.push(NewOutbox {
                    id: orch_ports::OutboxId(self.ports.ids().new_id()),
                    payload: OutboxPayload::Ask {
                        job,
                        ask,
                        agent,
                        depth,
                        text,
                        continue_task,
                        reference_task_ids,
                        context,
                        tier_cap,
                    },
                }),
                // The turn of a member the log says was routed (ADR 0074): an outbox row in the
                // commit of the `turn_started` or `fan_in` that routed it, so the event cannot be
                // had without the turn that runs it, or the turn without the event. The row names
                // the member only; what it is told is read from the log when the turn runs.
                Command::StartTeamTurn { member } => outbox.push(NewOutbox {
                    id: orch_ports::OutboxId(self.ports.ids().new_id()),
                    payload: OutboxPayload::TeamTurn { member },
                }),
                // The request is an outbox row in this commit, so it cannot be lost or made
                // twice; the dispatcher asks the verifier and feeds the verdict back.
                Command::RequestVerification {
                    attempt,
                    verification,
                    verifier,
                    pushed,
                    text,
                } => outbox.push(NewOutbox {
                    id: orch_ports::OutboxId(self.ports.ids().new_id()),
                    payload: OutboxPayload::Verify {
                        attempt,
                        verification,
                        verifier,
                        pushed,
                        text,
                    },
                }),
            }
        }
        Commit {
            new_state,
            job,
            events,
            outbox,
            binding,
            now,
            lease: None,
            watches,
            timers,
            inbox: None,
            finishes_outbox: None,
            title,
            description,
            sharing,
            skip_unsent_delegates,
        }
    }

    /// Applies `input` to the thread: `transition`, then one store commit, retried on version
    /// conflicts. `key` makes a replayed input idempotent; `binding` is persisted in the same
    /// transaction. Used by the API (`lease: None`) and by the dispatcher, which passes the
    /// claim of the outbox row it works for: once another worker has claimed the row, the
    /// commit is refused and the result is [`ApplyOutcome::Fenced`] (not retried).
    pub async fn apply(
        &self,
        thread: ThreadId,
        input: Input,
        key: Option<String>,
        binding: Option<BindingUpdate>,
        lease: Option<&Lease>,
    ) -> Result<ApplyOutcome, AppError> {
        let claim = Claim {
            lease,
            ..Claim::default()
        };
        Box::pin(self.apply_fenced(thread, input, key, binding, claim)).await
    }

    /// [`apply`](Self::apply) of an input that **starts or continues a job for `who`**, a message or
    /// a click on a surface: when `who` no longer holds `tools.user.add` (ADR 0046, slice 5a
    /// review), the servers of their own that the thread has are taken off it in the same commit,
    /// before the input, by the same transition [`fork_thread`](Self::fork_thread) uses
    /// (`SetTools`), so the job reads a set without them and the relay, which asks whether a server
    /// is still attached, refuses a call to one. `owner` is the thread's owner: `who`, for no role acts on
    /// another person's thread (ADR 0039), or the project whose chat it is (ADR 0139). The entry points that call this
    /// have checked that.
    ///
    /// `hook` is the origin of the GitHub delivery that wrote the message, stamped on its notification message.
    ///
    /// A job that is already running keeps what it was started with until it ends; a job the system
    /// starts (a CI report, the verifier, a timer, a redelivery) has no requester and uses the set
    /// the person's last message left.
    pub(super) async fn apply_for_owner(
        &self,
        who: &impl Requester,
        owner: &UserId,
        thread: ThreadId,
        input: Input,
        key: Option<String>,
        hook: Option<orch_core::HookOrigin>,
    ) -> Result<ApplyOutcome, AppError> {
        let access = self.access(who);
        let admission = Box::pin(self.runs_limit(&access, owner)).await?;
        let claim = Claim {
            detach_own_tools: owner != who.user() || !self.may_add_own(who),
            admit: admission.map(|a| Admit {
                owner,
                limit: a.runs_at_once,
                wait: a.wait,
            }),
            hook,
            ..Claim::default()
        };
        self.apply_fenced(thread, input, key, None, claim).await
    }

    /// [`apply`](Self::apply) under the claim of an outbox row, which the same commit also ends
    /// as `finish` (ADR 0020: a redelivered message starts the next job and its row is done in
    /// one transaction, so a crash cannot leave it claimable after the job started). A repeat
    /// of the input ([`ApplyOutcome::Duplicate`]) wrote nothing and left the row for the caller.
    pub async fn apply_finishing(
        &self,
        thread: ThreadId,
        input: Input,
        key: String,
        lease: &Lease,
        finish: OutboxFinal,
    ) -> Result<ApplyOutcome, AppError> {
        let claim = Claim {
            lease: Some(lease),
            inbox: None,
            finishes: Some(finish),
            ..Claim::default()
        };
        Box::pin(self.apply_fenced(thread, input, Some(key), None, claim)).await
    }

    /// Applies an input the inbox delivered (a timer, a CI report) under the worker's claim on
    /// the inbox row `lease`. The idempotency key is `inbox:<row id>`. The row is marked
    /// `applied` in the same commit as the thread's change, so the two cannot come apart; when
    /// the input changes nothing (or is a repeat) the row is completed on its own. Either way
    /// [`ApplyOutcome::Applied`] or [`ApplyOutcome::Duplicate`] means the row is finished.
    /// Once another worker has claimed the row the result is [`ApplyOutcome::Fenced`] and
    /// nothing was written.
    pub async fn apply_from_inbox(
        &self,
        thread: ThreadId,
        input: Input,
        lease: &InboxLease,
    ) -> Result<ApplyOutcome, AppError> {
        let key = format!("inbox:{}", lease.id);
        let claim = Claim {
            inbox: Some(lease),
            ..Claim::default()
        };
        self.apply_fenced(thread, input, Some(key), None, claim)
            .await
    }

    /// [`apply`](Self::apply) of an input that was decided from the thread's log, **only if the
    /// thread has not moved since `seen`**, the version the caller read before it read the log.
    /// A commit of anyone else in between (a person's message, a timer, another worker) changes the
    /// version, and then nothing is written: the caller reads the log again and decides again
    /// (`None`). With `inbox`, the same commit finishes the row; a `Moved` leaves it.
    pub(crate) async fn apply_unmoved(
        &self,
        thread: ThreadId,
        seen: i64,
        input: Input,
        key: String,
        inbox: Option<&InboxLease>,
    ) -> Result<Option<ApplyOutcome>, AppError> {
        let mut moved = false;
        let claim = Claim {
            inbox,
            ..Claim::default()
        };
        let outcome = Box::pin(self.commit_loop(thread, Some(key), None, claim, |record| {
            if record.version == seen {
                Ok(Some(Cow::Borrowed(&input)))
            } else {
                moved = true;
                Ok(None)
            }
        }))
        .await?;
        Ok((!moved).then_some(outcome))
    }

    async fn apply_fenced(
        &self,
        thread: ThreadId,
        input: Input,
        key: Option<String>,
        binding: Option<BindingUpdate>,
        claim: Claim<'_>,
    ) -> Result<ApplyOutcome, AppError> {
        let mut input = input;
        if !self.cfg.record_step_io {
            drop_step_io(&mut input);
        }
        Box::pin(self.commit_loop(thread, key, binding, claim, |_| {
            Ok(Some(Cow::Borrowed(&input)))
        }))
        .await
    }

    /// [`apply`](Self::apply) of an input decided against the thread as each attempt of the
    /// commit loop reads it, not as the caller saw it earlier: an attempt that loses its race to
    /// another writer decides again on what that writer left. `decide` answers `None` when there
    /// is nothing to write, and the thread is returned as it is. What sharing needs (ADR 0040): a
    /// change of level keeps the link only if the thread is still shared when it is written, so a
    /// revocation that lands between the owner's read and the write cannot be undone by it.
    pub(crate) async fn apply_decided(
        &self,
        thread: ThreadId,
        decide: impl FnMut(&ThreadRecord) -> Result<Option<Input>, AppError>,
    ) -> Result<ApplyOutcome, AppError> {
        let mut decide = decide;
        self.commit_loop(thread, None, None, Claim::default(), |record| {
            Ok(decide(record)?.map(Cow::Owned))
        })
        .await
    }

    async fn commit_loop<'i>(
        &self,
        thread: ThreadId,
        key: Option<String>,
        binding: Option<BindingUpdate>,
        claim: Claim<'_>,
        mut decide: impl FnMut(&ThreadRecord) -> Result<Option<Cow<'i, Input>>, AppError>,
    ) -> Result<ApplyOutcome, AppError> {
        let Claim {
            lease,
            inbox,
            finishes,
            detach_own_tools,
            admit,
            hook,
        } = claim;
        // Version conflicts, not the waits for a slot: a wait is not an attempt at the commit.
        let mut conflicts = 0u32;
        // When the first admission said there was no room: the `admission_wait` counts from here.
        let mut waiting_since: Option<Instant> = None;
        loop {
            if conflicts >= self.cfg.max_commit_attempts {
                return Err(AppError::Contended);
            }
            let record = self
                .ports
                .store()
                .get_thread(None, thread)
                .await?
                .ok_or(AppError::NotFound)?;
            let Some(input) = decide(&record)? else {
                return Ok(ApplyOutcome::Applied {
                    thread: record,
                    events: Vec::new(),
                });
            };
            let input = self.behind_unsent_words(&record, input).await?;
            // On each attempt, against the thread as it is now: a person's servers that another
            // writer attached or detached meanwhile are decided again.
            let mut snapshot = record.snapshot();
            let mut cmds = Vec::new();
            if detach_own_tools && let Some(kept) = self.without_own_servers(&record.job.tools) {
                let (after, detach) = transition(
                    &snapshot,
                    &Input::SetTools {
                        user: record.owner.clone(),
                        servers: kept,
                    },
                )?;
                snapshot = after;
                cmds.extend(detach);
            }
            let (mut next, more) = match transition(&snapshot, &input) {
                Ok(decided) => decided,
                Err(refused) => {
                    // The same request twice at once: the first committed while this one was on
                    // its way, so the core now sees a held message and would refuse its own
                    // repeat. A recorded key says it is a repeat, which is answered as one.
                    if matches!(
                        refused,
                        TransitionError::StopPending | TransitionError::TooManyWaiting
                    ) && self.is_replay_of_key(thread, key.as_deref()).await?
                    {
                        return Ok(ApplyOutcome::Duplicate);
                    }
                    return Err(refused.into());
                }
            };
            cmds.extend(more);
            // The agent of a project's chat is free: the next message that waits starts in this very commit, so no chat rests
            // while somebody waits in it (ADR 0139).
            if let Some(waiting) = self.next_waiting(thread, &record.owner, &next).await? {
                let (after, more) = transition(&next, &waiting)?;
                next = after;
                cmds.extend(more);
            }
            // a GitHub delivery's words are not the owner's, and stay in the conversation
            next.job.outside_words |= key
                .as_deref()
                .is_some_and(|k| k.starts_with(orch_core::GITHUB_APP_KEY_PREFIX));
            next.job.outside_words |= brings_anothers_agent(&input, &record.owner);
            let now = self.ports.clock().now();
            let job = (next.job != record.job).then_some(next.job);
            let next = next.state;
            let mut commit = self.build_commit(
                &record.target,
                next,
                job,
                cmds,
                key.as_deref(),
                binding.clone(),
                now,
            );
            stamp_hook(&mut commit, hook.as_ref());
            if commit.title.is_none() {
                commit.title = super::project_chats::first_title(&record, &commit.events);
            }
            commit.lease = lease.cloned();
            commit.inbox = inbox.cloned();
            commit.finishes_outbox = finishes.clone();
            if commit.events.is_empty()
                && commit.outbox.is_empty()
                && commit.binding.is_none()
                && commit.job.is_none()
                && commit.title.is_none()
                && commit.description.is_none()
                && commit.watches.is_empty()
                && commit.timers.is_empty()
                && next == record.state
                // An inbox row is still owed its completion. That is a commit of its own
                // (it carries the claim and nothing else), not a bare `complete_inbox`: the
                // store checks the version too, so a "nothing to do" that was decided on a
                // thread that has moved since is decided again, not written as final.
                && inbox.is_none()
                && finishes.is_none()
            {
                return Ok(ApplyOutcome::Applied {
                    thread: record,
                    events: Vec::new(),
                });
            }
            let has_outbox = !commit.outbox.is_empty();
            let has_watches = !commit.watches.is_empty();
            // A job the person starts is admitted with its commit in one transaction, under their
            // lock (ADR 0081, decision 3); anything else, and a person whose role sets no
            // `runsAtOnce`, commits as before.
            let starts_job = commit
                .outbox
                .iter()
                .any(|row| matches!(&row.payload, OutboxPayload::Delegate { new_job: true, .. }));
            // A replay of a request whose key is recorded writes nothing: it is not new work, and
            // it is not counted against the limit (ADR 0081; a retry is not new work,
            // `docs/api/agui.md`, the client message id).
            let starts_job = starts_job
                && !(admit.is_some()
                    && key.is_some()
                    && self.is_replay_of_key(thread, key.as_deref()).await?);
            // boxed: a store's commit is a large future (a transaction of several statements) and
            // sits under every path that writes
            let stored = match (admit, starts_job) {
                (Some(admit), true) => {
                    match Box::pin(self.ports.store().admit_commit(
                        admit.owner,
                        admit.limit,
                        thread,
                        record.version,
                        commit,
                    ))
                    .await
                    {
                        Ok(Admission::Admitted(outcome)) => Ok(outcome),
                        Ok(Admission::NoRoom { running }) => {
                            // No room: the commit writes nothing, so there is no row to queue yet.
                            // It waits here, in the same commit path (no second queue, no in-memory
                            // counter), and asks again until the role's `admission_wait` is spent.
                            // Then it parks: `RateLimited` with the wait as its `Retry-After`; the
                            // job never fails, and nothing was written (ADR 0081, decision 4).
                            let since = *waiting_since.get_or_insert_with(Instant::now);
                            let waited = since.elapsed();
                            if waited >= admit.wait {
                                return Err(AppError::LimitReached {
                                    limit: "runs_at_once",
                                    in_use: Some(u64::from(running)),
                                    max: u64::from(admit.limit),
                                    retry_after: super::limits::retry_of(admit.wait),
                                });
                            }
                            tokio::time::sleep(ADMISSION_POLL.min(admit.wait - waited)).await;
                            // the commit is decided again, against the thread as it is now
                            continue;
                        }
                        Err(e) => Err(e),
                    }
                }
                _ => Box::pin(self.ports.store().commit(thread, record.version, commit)).await,
            };
            match stored {
                Ok(CommitOutcome::Applied { thread: t, events }) => {
                    if !events.is_empty() || t.state != record.state {
                        self.notify(Topic::Thread(thread)).await;
                    }
                    if has_outbox {
                        self.notify(Topic::Outbox).await;
                    }
                    if has_watches {
                        // The commit may have re-armed parked reports.
                        self.notify(Topic::Inbox).await;
                    }
                    self.count_clients(None, &events);
                    self.notify_after_commit(&t, &events).await;
                    return Ok(ApplyOutcome::Applied { thread: t, events });
                }
                Ok(CommitOutcome::Duplicate) => {
                    return match inbox {
                        Some(inbox) => self.finish_inbox(inbox, ApplyOutcome::Duplicate).await,
                        None => Ok(ApplyOutcome::Duplicate),
                    };
                }
                Ok(CommitOutcome::Fenced) => return Ok(ApplyOutcome::Fenced),
                Err(StoreError::VersionConflict) => conflicts += 1,
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// Completes the inbox row whose input was applied already (its events are in the log under
    /// the row's key). `outcome` is what to answer when the row was still ours; a lost claim is
    /// [`ApplyOutcome::Fenced`].
    async fn finish_inbox(
        &self,
        lease: &InboxLease,
        outcome: ApplyOutcome,
    ) -> Result<ApplyOutcome, AppError> {
        let done = self
            .ports
            .store()
            .complete_inbox(lease, InboxFinal::Applied, self.ports.clock().now())
            .await?;
        Ok(if done { outcome } else { ApplyOutcome::Fenced })
    }
}

/// How long to wait at `now` to act before `at`: up to 30 seconds ahead of it, less for a short
/// wait, and not at all when it has passed.
fn ahead_of(at: jiff::Timestamp, now: jiff::Timestamp) -> jiff::SignedDuration {
    let left = at.duration_since(now).max(jiff::SignedDuration::ZERO);
    left - (left / 10).min(jiff::SignedDuration::from_secs(30))
}

/// Whether `input` lets a cloud agent that somebody else made write in a thread of `owner`'s: it is asked, or it joins
/// the team. Its answer stays in the conversation.
fn brings_anothers_agent(input: &Input, owner: &UserId) -> bool {
    match input {
        Input::Ask { agent, .. } => is_somebody_elses(agent, owner),
        Input::TeamDecided { events, .. } => events.iter().any(|event| {
            matches!(event, TeamEvent::MemberAdded { member } if is_somebody_elses(&member.agent, owner))
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{ahead_of, brings_anothers_agent};
    use jiff::{SignedDuration, Timestamp};
    use orch_core::{AgentId, Input, Member, TeamEvent, UserId};
    use orch_ports::AgentOwner;

    #[test]
    fn a_member_that_somebody_else_made_brings_words_of_theirs() {
        let (ann, eve) = (UserId::new("ann-7"), UserId::new("eve-9"));
        let kombi = |of: &UserId| format!("k-{}-abc123", AgentOwner::of(of).as_str());
        let joins = |agent: String| {
            let member = Member::new("helper", AgentId::new(agent), "helps");
            Input::TeamDecided {
                user: ann.clone(),
                events: member
                    .into_iter()
                    .map(|member| TeamEvent::MemberAdded { member })
                    .collect(),
            }
        };
        assert!(brings_anothers_agent(&joins(kombi(&eve)), &ann));
        assert!(!brings_anothers_agent(&joins(kombi(&ann)), &ann));
        assert!(!brings_anothers_agent(&joins("coder".to_owned()), &ann));
    }

    #[test]
    fn a_timer_is_ahead_of_its_time_by_a_tenth_and_at_most_thirty_seconds() {
        let now: Timestamp = "2027-01-01T00:00:00Z".parse().unwrap_or_default();
        let secs = |left: i64| ahead_of(now + SignedDuration::from_secs(left), now).as_secs();
        assert_eq!(secs(86_400), 86_370);
        assert_eq!(secs(100), 90);
        assert_eq!(secs(0), 0);
        assert_eq!(secs(-60), 0, "a time that has passed is due now");
    }
}
