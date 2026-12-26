//! What a person or the system says to a thread: validation, the message limits, steps and answers, the
//! inbox `receive` and the run bindings.

use orch_core::{
    AgentId, Event, EventKind, Input, Origin, RunTerms, ThreadId, ThreadState, WatchKey,
    check_answer, check_description, check_title, is_commit_hash, repo_key,
};
use orch_ports::{
    BindingUpdate, Clock, Commit, CommitOutcome, IdGen, InboxId, InboxPayload, Lease, NewInbox,
    Ports, StoreError, TIMER_SOURCE, ThreadStore, Topic,
};

use super::limits::StartedTerms;
use super::project_chats::may_submit;
use super::{
    App, ApplyOutcome, MAX_INBOX_KEY_CHARS, MAX_REPORT_BYTES, MAX_SOURCE_CHARS, Received,
    check_catalog, describe_watch_key, validate_text,
};
use crate::{AppError, Requester};

impl<P: Ports> App<P> {
    /// Whether `key` is recorded in the log of `thread`: the request that carries it was applied
    /// already, so applying it again writes nothing. No key, no replay.
    pub(crate) async fn is_replay_of_key(
        &self,
        thread: ThreadId,
        key: Option<&str>,
    ) -> Result<bool, AppError> {
        match key {
            Some(key) => Ok(self.ports.store().key_recorded(thread, key).await?),
            None => Ok(false),
        }
    }

    /// Appends a user message and queues its delegation. Returns the `user_message` event.
    ///
    /// While a job runs the message is **sent** (ADR 0036): logged at once with
    /// `delivery: steer`, and written as a `steer` row, which the dispatcher sends into the
    /// agent's running task when its card lists `steer/v1` and delivers after the turn otherwise.
    ///
    /// `signed_prompt` is the person's envelope with its binding (ADR 0123), already checked by the
    /// surface that received it, as an AG-UI run's is at intake: it rides the delegation or the
    /// steer and the thread's ledger, never the log. `None` for a message that carries none; the
    /// thread's utility calls then wait for a message that does.
    pub async fn post_message(
        &self,
        who: &impl Requester,
        id: ThreadId,
        text: String,
        signed_prompt: Option<orch_core::SignedPrompt>,
    ) -> Result<Event, AppError> {
        self.send_message(who, id, text, signed_prompt, false).await
    }

    /// A message that one of the person's schedules fired (issue #414): exactly a message of the
    /// person's ([`post_message`](Self::post_message): the same checks, the same job or steer), with
    /// the origin [`Origin::Schedule`] and the idempotency `key` of the firing, so a repeat of it is
    /// a no-op ([`ApplyOutcome::Duplicate`] is `Ok`).
    pub(crate) async fn post_scheduled(
        &self,
        who: &impl Requester,
        id: ThreadId,
        text: String,
        key: &str,
    ) -> Result<(), AppError> {
        let input = Input::UserMessage {
            parts: Vec::new(),
            user: who.user().clone(),
            text,
            message_id: None,
            run_id: None,
            origin: Origin::Schedule,
            catalog: None,
            mentions: Vec::new(),
            tier: None,
            tier_cap: None,
            network: orch_core::NetworkPin::default(),
            locale: None,
            pick: None,
            signed_prompt: None,
            client: None,
            subject: None,
            edge: None,
        };
        match self.submit(who, id, input, Some(key.to_owned())).await? {
            ApplyOutcome::Applied { .. } | ApplyOutcome::Duplicate => Ok(()),
            ApplyOutcome::Fenced => Err(AppError::internal(
                "a commit without a lease was reported as fenced",
            )),
        }
    }

    /// **Stop & send** (ADR 0036): like [`post_message`](Self::post_message), and while a job
    /// runs it asks the agent to cancel the running task and starts the next job with the text
    /// once the task has ended (the new task names the cancelled one in `referenceTaskIds`).
    /// Logged with `delivery: interrupt`. When nothing is running it is exactly a message.
    /// A text that, joined to what an earlier stop holds, is over
    /// [`MAX_AFTER_STOP_BYTES`](orch_core::MAX_AFTER_STOP_BYTES) is [`AppError::Unprocessable`].
    /// `signed_prompt` is as for [`post_message`](Self::post_message); while a job runs it waits
    /// with the text for the next job.
    pub async fn stop_and_send(
        &self,
        who: &impl Requester,
        id: ThreadId,
        text: String,
        signed_prompt: Option<orch_core::SignedPrompt>,
    ) -> Result<Event, AppError> {
        self.send_message(who, id, text, signed_prompt, true).await
    }

    async fn send_message(
        &self,
        who: &impl Requester,
        id: ThreadId,
        text: String,
        signed_prompt: Option<orch_core::SignedPrompt>,
        stop: bool,
    ) -> Result<Event, AppError> {
        let user = who.user().clone();
        let input = if stop {
            Input::StopAndSend {
                user,
                text,
                message_id: None,
                run_id: None,
                origin: Origin::default(),
                catalog: None,
                mentions: Vec::new(),
                tier: None,
                tier_cap: None,
                network: orch_core::NetworkPin::default(),
                locale: None,
                pick: None,
                signed_prompt: signed_prompt.clone(),
                client: None,
                subject: None,
                // set by `submit` from the requester
                edge: None,
            }
        } else {
            Input::UserMessage {
                parts: Vec::new(),
                user,
                text,
                message_id: None,
                run_id: None,
                origin: Origin::default(),
                catalog: None,
                mentions: Vec::new(),
                tier: None,
                tier_cap: None,
                network: orch_core::NetworkPin::default(),
                locale: None,
                pick: None,
                signed_prompt: signed_prompt.clone(),
                client: None,
                subject: None,
                // set by `submit` from the requester
                edge: None,
            }
        };
        // like any message of a person: the checks, the mentions and the access tier (ADR 0061)
        // are `submit`'s, so that no way in skips them
        let outcome = self.submit(who, id, input, None).await?;
        match outcome {
            ApplyOutcome::Applied { events, .. } => events
                .into_iter()
                .find(|e| e.kind() == EventKind::UserMessage)
                .ok_or_else(|| AppError::internal("the user message is missing from its commit")),
            ApplyOutcome::Duplicate => Err(AppError::internal(
                "a message without an idempotency key was reported as a duplicate",
            )),
            ApplyOutcome::Fenced => Err(AppError::internal(
                "a commit without a lease was reported as fenced",
            )),
        }
    }

    /// Applies an input a surface already translated (a user message with the ids the consumer
    /// gave it, an A2UI action, or a cancel) to one of the user's threads, under the idempotency `key`.
    ///
    /// The text of a user message is validated as for [`post_message`](Self::post_message).
    /// [`ApplyOutcome::Duplicate`] means the key was recorded already: an earlier request did
    /// this, and nothing was written.
    pub async fn submit(
        &self,
        who: &impl Requester,
        id: ThreadId,
        input: Input,
        key: Option<String>,
    ) -> Result<ApplyOutcome, AppError> {
        Box::pin(self.submit_with_hook(who, id, input, key, None, false)).await
    }

    /// [`submit`](Self::submit) of a message a GitHub delivery wrote: `hook` is the delivery's own origin, stamped on
    /// the notification message the commit writes, so a client can say where it came from.
    pub(super) async fn submit_with_hook(
        &self,
        who: &impl Requester,
        id: ThreadId,
        mut input: Input,
        key: Option<String>,
        hook: Option<orch_core::HookOrigin>,
        from_github: bool,
    ) -> Result<ApplyOutcome, AppError> {
        let access = self.access(who);
        let (thread, seat) = self.writable(&access, id).await?;
        // A person puts words and answers into a chat of a project and nothing else, never those of a delivery or a schedule.
        if seat.is_some() && (from_github || !may_submit(&input)) {
            return Err(AppError::NotFound);
        }
        // Whose limits, models and files the thread goes by: the person's in their own, the project's in a chat of it, where a
        // run reaches nothing of the person who asked.
        let account = thread.owner.clone();
        // The client of a message is the requester's, as the edge stamped it, whatever a surface
        // put there: only the edge authenticator can name one.
        if let Input::UserMessage { edge, .. } | Input::StopAndSend { edge, .. } = &mut input {
            *edge = who.edge_client().cloned();
        }
        // A person over a `pause` rule is not refused when their message starts a run that can wait: the run
        // starts when the window turns (`docs/api/limits.md`). A message to a run in flight, a Stop & send and
        // a click on a card cannot wait, and are refused as before.
        // Nor does one to a chat of a project, which has a queue of its own.
        let can_defer = seat.is_none()
            && matches!(input, Input::UserMessage { .. })
            && !matches!(
                thread.state,
                ThreadState::Queued | ThreadState::Working | ThreadState::Verifying
            );
        let mut deferral = None;
        // What starts the agent's work takes the right to invoke it.
        if matches!(
            input,
            Input::UserMessage { .. }
                | Input::StopAndSend { .. }
                | Input::UiAction { .. }
                | Input::Approval { .. }
        ) {
            self.may_invoke(&access, &thread).await?;
            // the sign-up gate (issue #295): nothing when the deployment has none
            self.check_block(&access, who).await?;
            self.check_signup(&access, who).await?;
            deferral = self.check_allowance(&access, &account, can_defer).await?;
        }
        // A message to a helper session's thread (ADR 0072, S3) is refused by the core before
        // anything is written when the session cannot take it: closed, a mention, or a Stop & send
        // of a session that closes when its round is stopped.
        match &input {
            Input::UserMessage { text, catalog, .. } | Input::StopAndSend { text, catalog, .. } => {
                validate_text(text)?;
                check_catalog(catalog.as_ref())?;
            }
            // The surface has checked that the thread has the surface; the sizes are checked
            // here as well, so no surface can store an oversized action.
            Input::UiAction {
                action, catalog, ..
            } => {
                action
                    .check()
                    .map_err(|e| AppError::Invalid(format!("invalid action: {e}")))?;
                check_catalog(catalog.as_ref())?;
            }
            // The decision on a held tool call (`approvals/v1`, ADR 0135): its bounds are the
            // contract's, checked here as the core checks them again.
            Input::Approval {
                call_id, decision, ..
            } => {
                orch_core::ToolApprovalAnswered::new(
                    call_id.clone(),
                    decision.clone(),
                    orch_core::ToolApprovalBy::Person,
                )
                .map_err(|e| AppError::Invalid(format!("invalid answer: {e}")))?;
            }
            // Machine inputs (a redelivery, a CI report, the verifier's verdict, a timer) come from the
            // inbox and the dispatcher through `apply`, never from a user's request: a user
            // must not be able to forge a check result.
            Input::Redeliver { .. }
            | Input::CiReported(_)
            | Input::VerifierReported { .. }
            | Input::VerifierFailed { .. }
            | Input::Step { .. }
            // the terms of the person's limits are the application's to put on a message, and the stop of a
            // run that crossed a limit is the dispatcher's
            | Input::WithTerms { .. }
            | Input::Unattended { .. }
            // who speaks in a chat of a project, and whose turn it is, is the application's to say
            | Input::FromPerson { .. }
            | Input::NextWaiting { .. }
            | Input::GoOn { .. }
            | Input::NotTried
            | Input::WordsErased { .. }
            | Input::LimitStopped(_)
            | Input::Answer { .. }
            // An ask is the thread-tools endpoint's, under the token of the agent that asks, and
            // what comes back for it is the dispatcher's: nobody may ask on an agent's behalf, or
            // end the ask of one, by submitting it (ADR 0026).
            | Input::Ask { .. }
            | Input::AskSent { .. }
            | Input::AskFinished { .. }
            | Input::AskFailed { .. }
            // an asked agent's tokens are read from its own stream by the dispatcher (ADR 0056)
            | Input::AskUsage { .. }
            | Input::UtilityUsage { .. }
            | Input::RelayUsage(_)
            | Input::RelayBudgetSpent { .. }
            | Input::Titled { .. }
            | Input::TitleDeclined { .. }
            | Input::TeamIdle { .. }
            | Input::Described { .. }
            | Input::DescriptionDeclined { .. }
            | Input::Suggested { .. }
            | Input::SuggestionsDeclined { .. }
            // the servers a person may attach are checked against the deployment's list, which
            // only `set_tools` does
            | Input::SetTools { .. }
            // What an agent's card said is read by the dispatcher, never reported by a user.
            | Input::AgentBuild { .. }
            // Sharing is checked against the cap, the owner and `thread.share`, and given its
            // nonce, which only `share_thread` and its siblings do (ADR 0040).
            | Input::Share { .. }
            | Input::Unshare { .. }
            // The answer to a hand-off is checked against the team's ledger, which only
            // `decide_handoff` replays (ADR 0074)
            | Input::TeamDecided { .. }
            | Input::TeamTurnEnded { .. }
            | Input::TeamCheckpointAsked { .. }
            | Input::TeamSummaryWritten { .. }
            | Input::TeamTimed { .. }
            | Input::TeamTurnBegan { .. }
            // What an agent said of its sessions is the dispatcher's to apply (ADR 0072)
            | Input::ChildSession { .. }
            | Input::ChildSessionSaid(_)
            | Input::RoundStarted { .. }
            // A person's start and close, and what comes back for them, are the application's
            // own methods (`start_child_session`, `close_child_session`) and the dispatcher's: a
            // surface submits a message to a child, never these
            | Input::StartSession { .. }
            | Input::SessionStartEnded { .. }
            | Input::CloseSession { .. }
            | Input::SessionCloseFailed { .. }
            | Input::RoundSent { .. }
            // a comment is the comment procedures', which write the rows first
            | Input::CommentChanged { .. }
            // the memory switch is checked by `set_thread_memory`, and a note is an agent's tool call
            | Input::SetMemory { .. }
            | Input::MemoryNoted { .. }
            // a proposal is the line's tool's and its person's (`project_line`)
            | Input::ProjectProposed { .. }
            // an agent's firing is told by the schedule worker, from the agent's own task
            | Input::ScheduleFired { .. }
            | Input::TimerFired(_) => {
                return Err(AppError::Invalid(
                    "this input cannot be submitted by a user".to_owned(),
                ));
            }
            // The title is stored as it is written, so it must be what `check_title` returns.
            Input::Rename { title, .. } => {
                if check_title(title).as_deref() != Ok(title.as_str()) {
                    return Err(AppError::Invalid("invalid title".to_owned()));
                }
            }
            // Likewise the description, which may be empty (the person clearing it).
            Input::SetDescription { description, .. } => {
                if check_description(description).as_deref() != Ok(description.as_str()) {
                    return Err(AppError::Invalid("invalid description".to_owned()));
                }
            }
            Input::Cancel { .. }
            | Input::Agent { .. }
            | Input::DeliveryFailed { .. }
            | Input::CancelledBeforeStart
            | Input::CancelRejected { .. } => {}
        }
        // A schedule and a GitHub delivery send no signature of the person, so their own key cannot be spent
        // (ADR 0137): set below when such a message would run on their own model.
        let mut unattended = false;
        // The parts of a message are held to the limits and to the sender's own files before
        // anything is written (ADR 0128). Only a message carries any; a Stop & send holds words.
        if let Input::UserMessage { parts, .. } = &input
            && !parts.is_empty()
        {
            Box::pin(self.check_message_parts(&account, id, parts)).await?;
            // While a job runs the message is steered into its task, or held until the turn ends.
            // An agent that cannot take the parts would refuse it only then, minutes later: it is
            // refused now, before anything is written, so the person keeps their files and their
            // words (`file-refs/v1`, `steer/v1`). A thread that is idle sends at once, and the
            // send says why it was refused.
            if matches!(thread.state, ThreadState::Queued | ThreadState::Working) {
                self.check_card_takes_parts(&thread, parts).await?;
            }
        }
        // The mentions of a message are checked against its text, the registry and the person's
        // roles before the message is written (ADR 0026), and written under the canonical id of
        // the agent each names (ADR 0049).
        if let Input::UserMessage {
            text,
            mentions,
            tier,
            tier_cap,
            network,
            origin,
            pick,
            ..
        }
        | Input::StopAndSend {
            text,
            mentions,
            tier,
            tier_cap,
            network,
            origin,
            pick,
            ..
        } = &mut input
        {
            // A thread on an agent that runs on an own model key: a message of anyone but the key's owner, or after the key
            // is gone, is refused. The thread may be routed or not, and a message into a running job steers it without
            // waking anything, so this is checked here and not only where an agent is made ready.
            self.check_own_model_run(&account, &thread.target.agent_id)
                .await?;
            *mentions = self.canonical_mentions(std::mem::take(mentions));
            self.check_mentions(&access, &thread.target.agent_id, text, mentions)
                .await?;
            // The access tier it is sent under (ADR 0061). A message that names none but continues
            // the person's last choice, an answer to a blocked job or anything from a surface that
            // cannot name one (MCP), while the job is unfinished, is sent under the job's tier,
            // lowered to the person's cap and the agent's card. The message of a new job is not a
            // continuation: it is resolved like a first one.
            // In a chat of a project the job is its asker's: nobody else goes on with their choice.
            let theirs = match (&seat, &thread.job.project) {
                (Some(seat), Some(chat)) => chat.asker == seat.me.id,
                _ => true,
            };
            let continues = theirs
                && !thread.state.is_terminal()
                && (*origin == Origin::Mcp || thread.state == ThreadState::Blocked);
            let inherited = (tier.is_none() && continues)
                .then_some(thread.job.tier)
                .flatten();
            let pin = self
                .resolve_tier(&access, &thread.target.agent_id, *tier, inherited)
                .await?;
            (*tier, *tier_cap) = (pin.tier, pin.cap);
            // The network tier (ADR 0062), by the same rule.
            let inherited = (network.tier.is_none() && continues)
                .then_some(thread.job.network.tier)
                .flatten();
            *network = self
                .resolve_network(&access, &thread.target.agent_id, network.tier, inherited)
                .await?;
            // The model and effort (ADR 0086): the message's own over the thread's default, checked
            // against the live card, and written on the message as resolved.
            let default = self.ports.store().thread_pick(id).await?;
            let named = pick.take();
            let unnamed = named.is_none();
            let by_nobody = from_github || *origin == Origin::Schedule;
            *pick = match self
                .resolve_pick(&access, &account, &thread.target.agent_id, named, &default)
                .await
            {
                // Nothing signs it either way: the message is written with the thread's default, and the thread
                // says why it did not run.
                Err(AppError::PickNotOffered(_))
                    if by_nobody
                        && unnamed
                        && default
                            .model
                            .as_ref()
                            .is_some_and(|m| orch_core::is_own_model(m.as_str())) =>
                {
                    let mut kept = default.clone();
                    self.limit_models(&access, &thread.target.agent_id, &mut kept);
                    Some(kept)
                }
                resolved => resolved?,
            };
            // the core decides, on the job the commit finds, whether it can be sent
            unattended = by_nobody;
        }
        // The action of a person on a surface continues the job's task: its tier is the job's,
        // lowered to the person's cap and the agent's card as an answer's is. What a surface put
        // in the input is never kept: on a thread read as finished the action is refused by the
        // core, and should it have moved on meanwhile, the job's own tier stands.
        if let Input::UiAction {
            tier,
            tier_cap,
            network,
            ..
        }
        | Input::Approval {
            tier,
            tier_cap,
            network,
            ..
        } = &mut input
        {
            let agent = &thread.target.agent_id;
            let (pin, net) = if thread.state.is_terminal() {
                Default::default()
            } else {
                (
                    self.resolve_tier(&access, agent, None, thread.job.tier)
                        .await?,
                    self.resolve_network(&access, agent, None, thread.job.network.tier)
                        .await?,
                )
            };
            (*tier, *tier_cap) = (pin.tier, pin.cap);
            *network = net;
        }
        // A message over a `messages` rule of the person is refused here, before
        // anything is written (ADR 0081, decision 4); a card action is not a message.
        if matches!(input, Input::UserMessage { .. } | Input::StopAndSend { .. }) {
            let later = self
                .check_message_limit(&access, &account, can_defer)
                .await?;
            // both rules wait: the run starts when the later of them turns
            deferral = match (deferral, later) {
                (Some(a), Some(b)) => Some(if a.until >= b.until { a } else { b }),
                (a, b) => a.or(b),
            };
        }
        let mut started = StartedTerms::of(&thread.job);
        // The person's own agent, made or resumed and ready, before what starts its work is written
        // (ANR-806): a message, a Stop & send and an action on a card. A repeat of a request whose
        // key is recorded writes nothing and so asks nothing: it gets the answer it had.
        if matches!(
            input,
            Input::UserMessage { .. }
                | Input::StopAndSend { .. }
                | Input::UiAction { .. }
                | Input::Approval { .. }
        ) && !self.is_replay_of_key(id, key.as_deref()).await?
        {
            self.check_own_agent_proof(&access, who, &thread.target.agent_id)
                .await?;
            self.ensure_route(&account, &thread).await?;
            // the agent's sandbox against the person's caps (sys#1077), and the proof before a first run (issue
            // #295), before anything is written
            started = self
                .check_sandbox(
                    &access,
                    who,
                    &thread.target.agent_id,
                    thread.job.route.as_ref(),
                )
                .await?;
        }
        // What starts or continues the agent's work for the person is the owner's act: the servers
        // of their own they may no longer use are taken off the thread with it.
        if matches!(
            input,
            Input::UserMessage { .. }
                | Input::StopAndSend { .. }
                | Input::UiAction { .. }
                | Input::Approval { .. }
        ) {
            // the terms of the person's limits go on the job the message starts or continues: a deferral to the
            // turn of a window, and the token allowance the dispatcher keeps the job to
            let message = matches!(input, Input::UserMessage { .. } | Input::StopAndSend { .. });
            let terms = if message {
                let had = StartedTerms::of(&thread.job) != StartedTerms::default();
                self.run_terms(&access, &account, deferral, started, had)
                    .await?
            } else {
                // a click or an approval keeps the job's terms, and takes what holds the agents it starts now
                (started != StartedTerms::of(&thread.job)).then(|| RunTerms {
                    defer: None,
                    token_cap: thread.job.token_cap.clone(),
                    sandbox: started.sandbox,
                    unproven: started.unproven,
                })
            };
            if let Some(terms) = terms {
                input = Input::WithTerms {
                    terms,
                    input: Box::new(input),
                };
            }
            if unattended {
                input = Input::Unattended {
                    reason: orch_core::OWN_MODEL_UNATTENDED.to_owned(),
                    input: Box::new(input),
                };
            }
            let input = self.sent_by(seat.as_ref(), input);
            let outcome = self
                .apply_for_owner(who, &account, id, input, key, hook)
                .await?;
            // A schedule is told, so that it records the refusal; a delivery has nobody to tell.
            let stopped = matches!(&outcome, ApplyOutcome::Applied { events, .. } if events.iter().any(|e| {
                matches!(&e.body, orch_core::EventBody::Error(error) if error.message == orch_core::OWN_MODEL_UNATTENDED)
            }));
            if stopped && !from_github {
                return Err(AppError::Unprocessable(
                    orch_core::OWN_MODEL_UNATTENDED.to_owned(),
                ));
            }
            return Ok(outcome);
        }
        let input = self.sent_by(seat.as_ref(), input);
        self.apply(id, input, key, None, None).await
    }

    /// Records a step of the thread's work that the orchestrator reports itself (ADR 0025): a
    /// tool call it relays, an agent it asked. It goes through the rules of any step: coalesced,
    /// bounded, nested under its parent ([`orch_core::record_step`]), and may name an MCP server
    /// as its icon. `actor` is who the step is attributed to. `key` makes a replay idempotent
    /// ([`ApplyOutcome::Duplicate`]); a report that coalesces away or cannot be kept (the thread
    /// is waiting, the report fails the checks) is an [`ApplyOutcome::Applied`] with no events.
    ///
    /// For callers inside the orchestrator, not for a user's request: there is no ownership check.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that does not exist, and the transition's refusal for
    /// one that is finished ([`orch_core::TransitionError::InvalidInState`]).
    pub async fn record_step(
        &self,
        thread: ThreadId,
        actor: orch_core::Actor,
        report: orch_core::StepReport,
        key: Option<String>,
    ) -> Result<ApplyOutcome, AppError> {
        self.apply(thread, Input::Step { actor, report }, key, None, None)
            .await
    }

    /// Records the answer an agent announced with the `turn_output` thread tool (ADR 0031): an
    /// `agent_message` marked `purpose: answer, via: turn_output`, by `agent` (with the revision
    /// the thread's binding says served the task), under the id `out-<token>-<n>`. From then on
    /// the turn's other words are working text ([`orch_core::AnswerLedger`]).
    ///
    /// `job` and `token` are the token's `job` and `jti` claims. For callers inside the
    /// orchestrator, not for a user's request: the token the endpoint verified authorised the
    /// call, so there is no ownership check.
    ///
    /// # Errors
    /// [`AppError::Invalid`] for a text that is empty or longer than
    /// [`MAX_ANSWER_BYTES`](orch_core::MAX_ANSWER_BYTES), [`AppError::NotFound`] for a thread that
    /// does not exist, and the transition's refusal when the turn is over
    /// ([`orch_core::TransitionError::InvalidInState`]: the thread is not `queued` or `working`,
    /// the job is not the current one, or the token is not the one that announced).
    pub async fn record_answer(
        &self,
        thread: ThreadId,
        agent: &AgentId,
        job: u32,
        token: &str,
        text: String,
    ) -> Result<ApplyOutcome, AppError> {
        check_answer(&text).map_err(|e| AppError::Invalid(e.to_string()))?;
        let revision = self
            .ports
            .store()
            .get_binding(thread)
            .await?
            .and_then(|binding| binding.revision);
        let input = Input::Answer {
            actor: orch_core::Actor::agent(agent, revision),
            text,
            job,
            token: token.to_owned(),
        };
        self.apply(thread, input, None, None, None).await
    }

    /// Stores an unsolicited report for the inbox worker to apply, and returns at once: the entry
    /// point of the surfaces that take input from machines (the webhooks, ADR 0017). `source`
    /// says who sent it and `idempotency_key` is the sender's id of this delivery; a repeat of
    /// the pair is [`Received::Duplicate`] and stores nothing, so a redelivery is harmless.
    ///
    /// The caller has authenticated the delivery and normalised it to a payload; a payload is
    /// data, and nothing here trusts it beyond its shape. Which thread a CI report is about is
    /// not for the sender to say: its correlation is always the watch key of its repository and
    /// commit ([`WatchKey::ci`](orch_core::WatchKey::ci)), built here from the report after both
    /// are put in the form the watches use ([`repo_key`], a lower-case full hash), so a report
    /// can reach only a thread that asked for that very commit. A report whose watch does not
    /// exist yet waits (parked) until a thread starts watching, or expires.
    ///
    /// # Errors
    /// [`AppError::Invalid`] for a `source` or key that is empty, longer than 64 or 256
    /// characters, or not printable ASCII (they reach logs and spans); for the reserved source
    /// `timer`; for a payload that a surface may not send (a timer: only the core arms those);
    /// for an oversized report; and for a report whose repository is not a repository address or
    /// whose `sha` is not a full commit hash (such a report could never match a watch, so it is
    /// refused rather than parked until it expires).
    pub async fn receive(
        &self,
        source: &str,
        idempotency_key: &str,
        payload: InboxPayload,
    ) -> Result<Received, AppError> {
        let bounded = |what: &str, value: &str, max: usize| -> Result<(), AppError> {
            if value.trim().is_empty() || value.chars().count() > max {
                return Err(AppError::Invalid(format!(
                    "{what} must be 1 to {max} characters"
                )));
            }
            if !value.chars().all(|c| (' '..='~').contains(&c)) {
                return Err(AppError::Invalid(format!("{what} must be printable ASCII")));
            }
            Ok(())
        };
        bounded("source", source, MAX_SOURCE_CHARS)?;
        bounded("idempotency key", idempotency_key, MAX_INBOX_KEY_CHARS)?;
        if source == TIMER_SOURCE {
            return Err(AppError::Invalid(format!(
                "the source {TIMER_SOURCE} is reserved for the orchestrator's own timers"
            )));
        }
        let (payload, correlation) = match payload {
            InboxPayload::Timer { .. } => {
                return Err(AppError::Invalid(
                    "timers are armed by the orchestrator and cannot be received".to_owned(),
                ));
            }
            InboxPayload::GithubEvent(_) => {
                return Err(AppError::Invalid(
                    "a GitHub App event is stored by the App webhook surface's ledger, not received".to_owned(),
                ));
            }
            InboxPayload::CiReport(mut report) => {
                let text = report.repository.len()
                    + report.sha.len()
                    + report.name.len()
                    + [&report.branch, &report.url, &report.summary]
                        .into_iter()
                        .flatten()
                        .map(String::len)
                        .sum::<usize>();
                if text > MAX_REPORT_BYTES {
                    return Err(AppError::Invalid(format!(
                        "a CI report may carry at most {MAX_REPORT_BYTES} bytes of text"
                    )));
                }
                // The form a watch key is built from (`transition` builds it from the pushed
                // ref, which is normalised the same way).
                let Some(repository) = repo_key(&report.repository) else {
                    return Err(AppError::Invalid(
                        "the repository of a CI report must be a repository address".to_owned(),
                    ));
                };
                let sha = report.sha.trim().to_lowercase();
                if !is_commit_hash(&sha) {
                    return Err(AppError::Invalid(
                        "the sha of a CI report must be a full commit hash".to_owned(),
                    ));
                }
                report.repository = repository;
                report.sha = sha;
                let correlation = WatchKey::ci(&report.repository, &report.sha).to_string();
                let (repository, short_sha) = describe_watch_key(&correlation);
                tracing::info!(
                    watch_key = %correlation,
                    repository,
                    short_sha,
                    name = %report.name,
                    conclusion = report.conclusion.as_str(),
                    source,
                    "a CI report will be matched to the job that watches this key"
                );
                (InboxPayload::CiReport(report), correlation)
            }
        };
        let row = NewInbox {
            id: InboxId(self.ports.ids().new_id()),
            source: source.to_owned(),
            idempotency_key: idempotency_key.to_owned(),
            payload,
            correlation: Some(correlation),
        };
        let received = self
            .ports
            .store()
            .receive(row, self.ports.clock().now())
            .await?;
        if matches!(received, Received::Stored { .. }) {
            self.notify(Topic::Inbox).await;
        }
        Ok(received)
    }

    /// Persists binding fields (task id, state, revision) without changing the thread. `lease`
    /// as in [`apply`](Self::apply): [`ApplyOutcome::Fenced`] when it is no longer current.
    pub async fn record_binding(
        &self,
        thread: ThreadId,
        binding: BindingUpdate,
        lease: Option<&Lease>,
    ) -> Result<ApplyOutcome, AppError> {
        for _ in 0..self.cfg.max_commit_attempts {
            let record = self
                .ports
                .store()
                .get_thread(None, thread)
                .await?
                .ok_or(AppError::NotFound)?;
            let commit = Commit {
                new_state: record.state,
                job: None,
                events: Vec::new(),
                outbox: Vec::new(),
                binding: Some(binding.clone()),
                now: self.ports.clock().now(),
                lease: lease.cloned(),
                watches: Vec::new(),
                timers: Vec::new(),
                inbox: None,
                finishes_outbox: None,
                title: None,
                description: None,
                sharing: None,
                skip_unsent_delegates: false,
            };
            // boxed: a store's commit is a large future (a transaction of several statements) and
            // sits under every path that writes
            match Box::pin(self.ports.store().commit(thread, record.version, commit)).await {
                Ok(CommitOutcome::Applied { thread, events }) => {
                    return Ok(ApplyOutcome::Applied { thread, events });
                }
                Ok(CommitOutcome::Duplicate) => return Ok(ApplyOutcome::Duplicate),
                Ok(CommitOutcome::Fenced) => return Ok(ApplyOutcome::Fenced),
                Err(StoreError::VersionConflict) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err(AppError::Contended)
    }
}
