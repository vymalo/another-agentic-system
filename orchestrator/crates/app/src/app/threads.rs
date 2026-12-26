//! Creating, listing and changing threads: the thread-level operations that are not a message, a fork or a
//! read of the log.

use orch_core::{
    Actor, AgentId, Command, DescriptionSource, EventBody, EventDraft, GatePolicy, Input, Job,
    ModelPick, Snapshot, ThreadId, ThreadRecord, ThreadState, TitleSource, check_description,
    check_title, start_thread, transition,
};
use orch_ports::{
    Admission, Arrangement, Clock, CommitOutcome, IdGen, MainThread, NewThreadRecord, Ports,
    StoreError, ThreadListing, ThreadStore, Topic,
};
use tokio::time::Instant;

use super::agent_memory::switch_memory;
use super::limits::StartedTerms;
use super::tools::is_somebody_elses;
use super::{
    ADMISSION_POLL, App, ApplyOutcome, Creation, Inbound, MAX_TITLE_CHARS, NewThread,
    check_catalog, default_title, validate_text,
};
use crate::{AppError, GateLayer, Layer, Permission, Requester, Resource};

/// The hook origin a new thread is made with. A thread a webhook started is a GitHub run and no row of the person's
/// list: when the request names no origin but its first message carries a webhook's key, the thread gets an unknown
/// one rather than show up in the list.
fn hook_of(inbound: &Inbound) -> Option<orch_core::HookOrigin> {
    if let Some(origin) = &inbound.hook {
        return Some(origin.clone());
    }
    let webhook = inbound
        .key
        .as_deref()
        .is_some_and(|k| k.starts_with(super::github_events::GITHUB_APP_KEY_PREFIX));
    webhook.then(|| orch_core::HookOrigin {
        repository: "unknown".to_owned(),
        number: None,
        event: orch_core::HookEvent::of_github_event(""),
    })
}

impl<P: Ports> App<P> {
    /// Creates a thread whose first message is already in the event log and queued for delegation.
    pub async fn create_thread(
        &self,
        who: &impl Requester,
        req: NewThread,
    ) -> Result<ThreadRecord, AppError> {
        let id = ThreadId(self.ports.ids().new_id());
        match self
            .create_thread_as(who, id, req, Inbound::default())
            .await?
        {
            Creation::Created { thread, .. } => Ok(thread),
            Creation::Exists => Err(AppError::internal(
                "a freshly minted thread id was already taken",
            )),
        }
    }

    /// Creates the thread `id`, which the caller chose (a consumer-minted id, as AG-UI has it),
    /// with `req.text` as its first message, and records `inbound` in the log.
    ///
    /// An id that belongs to someone else is [`AppError::NotFound`], the same answer as for an
    /// id that does not exist for the caller, so a collision does not reveal the other thread.
    /// The caller's own thread with that id is [`Creation::Exists`] (only a concurrent request
    /// with the same id can have created it).
    ///
    /// The person needs `thread.write` and `agent.invoke` for the target's agent
    /// ([`AppError::Forbidden`], ADR 0033).
    pub async fn create_thread_as(
        &self,
        who: &impl Requester,
        id: ThreadId,
        req: NewThread,
        mut inbound: Inbound,
    ) -> Result<Creation, AppError> {
        let user = who.user();
        let hook = hook_of(&inbound);
        let access = self.access(who);
        access
            .check(Permission::ThreadWrite, &Resource::Anything)
            .map_err(|_| AppError::missing_permission(Permission::ThreadWrite))?;
        // A new thread is created under the canonical id, whatever name the caller used for the
        // agent (ADR 0049); so is each agent it mentions.
        let mut req = req;
        // A thread that starts as a team is addressed to its lead: the lead's target replaces the
        // one the request named, before anything below reads it. The preset is the person's own.
        let team = match inbound.team.take() {
            Some(preset) => Some(self.team_to_form(who, &preset, &mut req.target).await?),
            None => None,
        };
        req.target.agent_id = self.agents.canonical(&req.target.agent_id);
        inbound.mentions = self.canonical_mentions(std::mem::take(&mut inbound.mentions));
        validate_text(&req.text)?;
        check_catalog(inbound.ui_catalog.as_ref())?;
        // the parts are held to the limits and to the person's own files before anything is written
        // (ADR 0128); the thread is the one this request makes, so its files are those put under its id
        if !inbound.parts.is_empty() {
            Box::pin(self.check_message_parts(user, id, &inbound.parts)).await?;
        }
        if let Some(title) = &req.title
            && title.chars().count() > MAX_TITLE_CHARS
        {
            return Err(AppError::Invalid(format!(
                "title must be at most {MAX_TITLE_CHARS} characters"
            )));
        }
        self.validate_target(&access, &req.target).await?;
        self.check_block(&access, who).await?;
        self.check_signup(&access, who).await?;
        // over a `pause` rule the first message is accepted, and the run starts when the window turns
        let mut deferral = self.check_allowance(&access, user, true).await?;
        self.check_mentions(
            &access,
            &req.target.agent_id,
            &req.text,
            &mut inbound.mentions,
        )
        .await?;
        // the tier the first message is sent under, named or, for a person with a cap, resolved
        let tier = self
            .resolve_tier(&access, &req.target.agent_id, inbound.tier, None)
            .await?;
        let network = self
            .resolve_network(&access, &req.target.agent_id, inbound.network_tier, None)
            .await?;
        // the model and reasoning effort it names, checked against the live card (ADR 0086); a new
        // thread has no default of its own yet
        let pick = self
            .resolve_pick(
                &access,
                user,
                &req.target.agent_id,
                inbound.pick,
                &ModelPick::default(),
            )
            .await?;
        let gate = self.resolve_gate(&req.target.agent_id, inbound.gate.as_ref())?;

        // The servers the person attached, and those the deployment attaches to every new thread
        // of this agent (`toolServers[].defaultFor`), checked as one set: the person detaches a
        // default later like any other server.
        let mut wanted = inbound.tools.clone();
        wanted.extend(
            self.cfg
                .tool_servers
                .iter()
                .filter(|s| s.attached_by_default(&req.target.agent_id))
                .map(|s| s.id.clone()),
        );
        let tools = self
            .checked_tools(who, user, &req.target.agent_id, &[], &wanted)
            .await?;

        // The first message is a message: over a `messages` rule of the person it is
        // refused before anything is written (ADR 0081, decision 4).
        let later = self.check_message_limit(&access, user, true).await?;
        deferral = match (deferral, later) {
            (Some(a), Some(b)) => Some(if a.until >= b.until { a } else { b }),
            (a, b) => a.or(b),
        };
        // A thread is a thread: over a `threads` rule it is refused before anything is written.
        self.check_thread_limit(&access, user).await?;
        // The person's own agent, made or resumed and ready, before the thread is written
        // (ANR-806). A thread of this person's with this id exists already when the request is
        // a repeat: nothing is written, so the platform is not asked either.
        match self.ports.store().get_thread(None, id).await {
            Ok(Some(existing)) if &existing.owner == user => return Ok(Creation::Exists),
            Ok(Some(_)) => return Err(AppError::NotFound),
            Ok(None) => {}
            Err(e) => return Err(e.into()),
        }
        // an agent of the person's own is not made for somebody who must prove who they are first (issue #295)
        if inbound.agent_firing.is_none() {
            self.check_own_agent_proof(&access, who, &req.target.agent_id)
                .await?;
        }
        let route = self.ensure_own_agent(user, &req.target.agent_id).await?;
        // The agent's sandbox against the person's caps (sys#1077) and the proof before a first run (issue #295):
        // after their own agent is there, before anything is written. A firing the agent ran already is told, not
        // started.
        let started = if inbound.agent_firing.is_none() {
            self.check_sandbox(&access, who, &req.target.agent_id, route.as_ref())
                .await?
        } else {
            StartedTerms::default()
        };
        // the wait may have taken seconds: the message is stamped when it is written, after it
        let now = self.ports.clock().now();
        // a firing the agent ran already is told, not delegated (an agent's schedule)
        let first = match inbound.agent_firing.take() {
            Some(fired) => fired,
            None => Input::UserMessage {
                parts: std::mem::take(&mut inbound.parts),
                user: user.clone(),
                text: req.text.clone(),
                message_id: inbound.message_id,
                run_id: inbound.run_id,
                origin: inbound.origin,
                catalog: inbound.ui_catalog,
                mentions: inbound.mentions,
                tier: tier.tier,
                tier_cap: tier.cap,
                network,
                locale: inbound.locale,
                pick,
                signed_prompt: inbound.signed_prompt,
                client: inbound.client,
                subject: inbound.subject,
                // from the requester alone: only the edge authenticator sets it
                edge: who.edge_client().cloned(),
            },
        };
        // the terms of the person's limits go on the job the first message starts (not on a firing the agent ran)
        let first = match first {
            message @ Input::UserMessage { .. } => {
                match self
                    .run_terms(&access, user, deferral, started, false)
                    .await?
                {
                    Some(terms) => Input::WithTerms {
                        terms,
                        input: Box::new(message),
                    },
                    None => message,
                }
            }
            other => other,
        };
        let (mut next, mut cmds) = start_thread(gate, &first)?;
        // The team exists in the commit of its first message, so the dispatcher, which reads the
        // log when it takes the message, never sees a team's message as a thread of one agent.
        let anothers = team.as_ref().is_some_and(|formed| {
            formed
                .members
                .iter()
                .any(|member| is_somebody_elses(&member.agent, user))
        });
        if let Some(formed) = team {
            cmds.push(Command::Append(EventDraft {
                actor: Actor::system(),
                body: EventBody::TeamFormed(formed),
            }));
        }
        next.job.outside_words = hook.is_some() || anothers;
        // the route is recorded with the thread: where every message of it is sent from now on
        next.job.route = route;
        // The servers are attached in the commit that holds the first message, after it, so that
        // the first delegation (read from the job when it is sent) already has them.
        if !tools.is_empty() {
            let (after, attach) = transition(
                &next,
                &Input::SetTools {
                    user: user.clone(),
                    servers: tools,
                },
            )?;
            next = after;
            cmds.extend(attach);
        }
        // A new thread with an agent the person let use their notes starts with the switch on (ADR 0091, amended
        // 2026-12-25), in the same commit, so the agent's first call finds it. Not a temporary chat, and not one
        // that somebody else's words are in.
        if !inbound.temporary
            && !next.job.outside_words
            && self.starts_with_memory(who, &req.target.agent_id).await
        {
            next = switch_memory(next, &mut cmds, Actor::system(), true)?;
        }
        let title = req
            .title
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| default_title(&req.text));
        // The default job is what the column holds when nothing is written.
        let job = (next.job != Job::default()).then_some(next.job);
        let mut commit = self.build_commit(
            &req.target,
            next.state,
            job,
            cmds,
            inbound.key.as_deref(),
            None,
            now,
        );
        // the origin of this delivery, when the request names one: never the "unknown" stand-in of `hook_of`
        super::commit::stamp_hook(&mut commit, inbound.hook.as_ref());
        let new = NewThreadRecord {
            id,
            owner: user.clone(),
            title,
            description: None,
            target: req.target,
            // the agent assigns the thread's context with its first answer (ADR 0055)
            context_id: None,
            rail_parent: None,
            child_of: None,
            temporary: inbound.temporary,
            main: false,
            hook,
            now,
        };
        // A brand-new thread's first message is a job like any other (ADR 0081, decision 3): the
        // guard is in the create's own transaction, and a person with no room waits and then parks
        // exactly as a message on an existing thread does (`apply`).
        let created = match Box::pin(self.runs_limit(&access, user)).await? {
            Some(limit) => {
                let mut waiting_since: Option<Instant> = None;
                loop {
                    match self
                        .ports
                        .store()
                        .admit_create_thread(limit.runs_at_once, new.clone(), commit.clone())
                        .await
                    {
                        Ok(Admission::Admitted(CommitOutcome::Applied { thread, events })) => {
                            break Ok((thread, events));
                        }
                        Ok(Admission::Admitted(other)) => {
                            // a create cannot be a replay or a fenced commit
                            break Err(orch_ports::StoreError::corrupt(format!(
                                "a create answered {other:?}"
                            )));
                        }
                        Ok(Admission::NoRoom { running }) => {
                            let since = *waiting_since.get_or_insert_with(Instant::now);
                            let waited = since.elapsed();
                            if waited >= limit.wait {
                                return Err(AppError::LimitReached {
                                    limit: "runs_at_once",
                                    in_use: Some(u64::from(running)),
                                    max: u64::from(limit.runs_at_once),
                                    retry_after: super::limits::retry_of(limit.wait),
                                });
                            }
                            tokio::time::sleep(ADMISSION_POLL.min(limit.wait - waited)).await;
                        }
                        Err(e) => break Err(e),
                    }
                }
            }
            None => self.ports.store().create_thread(new, commit).await,
        };
        match created {
            Ok((thread, events)) => {
                self.count_clients(Some(who.edge_client().and_then(|c| c.kind)), &events);
                self.notify(Topic::Thread(id)).await;
                self.notify(Topic::Outbox).await;
                Ok(Creation::Created { thread, events })
            }
            Err(e) => {
                // A chosen id can be taken. The store reports that as a failure like any other,
                // so look: someone's thread with this id is a collision, nothing there is a
                // real failure.
                match self.ports.store().get_thread(None, id).await {
                    Ok(Some(existing)) if &existing.owner == user => Ok(Creation::Exists),
                    Ok(Some(_)) => Err(AppError::NotFound),
                    Ok(None) | Err(_) => Err(e.into()),
                }
            }
        }
    }

    /// The person's main thread with `agent` (the app's ADR 0025: one long chat for each Kombi): the one
    /// they have, or a new one, made now, and `true` when it was made. Each person has their own, whoever
    /// owns the agent: the first call of a person for an agent makes theirs, a shared or marketplace Kombi
    /// included. A second call, a racing twin's too, answers the first.
    ///
    /// The thread is made as a thread of the person's like any other, under the agent's gate and on the
    /// person's own agent, and holds no message: it is `done`, and the person's first message is the next
    /// job, as on a thread an imported firing made. Its title is the agent's id;
    /// a person may rename it. A fork and a helper session of it nest under it and are not main.
    ///
    /// The person needs `thread.write`, and for a new thread `agent.invoke` for the agent, and room under
    /// a `threads` rule ([`AppError::Forbidden`], [`AppError::NotFound`] for an agent they may not see).
    /// An existing main thread is returned without those: it is theirs.
    pub async fn open_main_thread(
        &self,
        who: &impl Requester,
        agent: &AgentId,
    ) -> Result<(ThreadRecord, bool), AppError> {
        let user = who.user();
        let access = self.access(who);
        access
            .check(Permission::ThreadWrite, &Resource::Anything)
            .map_err(|_| AppError::missing_permission(Permission::ThreadWrite))?;
        // the canonical id, whatever name the caller used for the agent (ADR 0049)
        let agent = self.agents.canonical(agent);
        if let Some(found) = self.ports.store().main_thread(user, &agent).await? {
            return Ok((found, false));
        }
        let target = orch_core::AgentTarget {
            agent_id: agent.clone(),
            release: None,
        };
        self.validate_target(&access, &target).await?;
        self.check_block(&access, who).await?;
        self.check_signup(&access, who).await?;
        self.check_thread_limit(&access, user).await?;
        self.check_own_agent_proof(&access, who, &agent).await?;
        let route = self.ensure_own_agent(user, &agent).await?;
        let started = self
            .check_sandbox(&access, who, &agent, route.as_ref())
            .await?;
        let now = self.ports.clock().now();
        let mut job = Job::with_gate(self.resolve_gate(&agent, None)?);
        job.route = route;
        started.keep_on(&mut job);
        job.thread_edge_client = who.edge_client().cloned();
        // the switch of a new thread, as for any other (ADR 0091, amended 2026-12-25)
        let mut cmds = Vec::new();
        let on = self.starts_with_memory(who, &agent).await;
        let made = Snapshot {
            state: ThreadState::Done,
            job,
        };
        let made = switch_memory(made, &mut cmds, Actor::system(), on)?;
        let commit = self.build_commit(&target, made.state, Some(made.job), cmds, None, None, now);
        let id = ThreadId(self.ports.ids().new_id());
        let new = NewThreadRecord {
            id,
            owner: user.clone(),
            title: agent.as_str().to_owned(),
            description: None,
            target,
            // the agent assigns the thread's context with its first answer (ADR 0055)
            context_id: None,
            rail_parent: None,
            child_of: None,
            temporary: false,
            main: true,
            hook: None,
            now,
        };
        match self.ports.store().open_main_thread(new, commit).await? {
            MainThread::Created { thread, events } => {
                self.count_clients(Some(who.edge_client().and_then(|c| c.kind)), &events);
                self.notify(Topic::Thread(id)).await;
                Ok((thread, true))
            }
            MainThread::Existing(thread) => Ok((thread, false)),
        }
    }

    /// The gate a new thread of `agent` starts under: the deployment's, then the agent's entry,
    /// then what the request asked for. A request that asks for less than the layers above
    /// require, or for something this build cannot honour, is [`AppError::Invalid`]; a fault in
    /// the agent's own entry is not the caller's, so it is an internal error.
    pub fn resolve_gate(
        &self,
        agent: &AgentId,
        request: Option<&GateLayer>,
    ) -> Result<GatePolicy, AppError> {
        let rules = &self.cfg.gate_rules;
        let mut policy = rules
            .for_target(&self.cfg.gate, agent, self.cfg.target_gates.get(agent))
            .map_err(|e| {
                AppError::internal(format!("the gate of agent {agent} is invalid: {e}"))
            })?;
        if let Some(request) = request {
            policy = rules
                .apply(&policy, request, &Layer::Thread)
                .map_err(|e| AppError::Invalid(e.to_string()))?;
            // A thread may require the verifier but not choose it: what it asked for must have
            // one, and it must be another agent than the one being verified.
            rules
                .check_verifier(&policy, agent, &self.agents, &Layer::Thread)
                .map_err(|e| AppError::Invalid(e.to_string()))?;
        }
        Ok(policy)
    }

    /// Whether a run's gate request, put on the gate the thread already has, would change it.
    /// A thread's gate is fixed when it is created (ADR 0016), so a surface refuses a run whose
    /// request differs instead of dropping it. `Ok(false)` for a request that says what the
    /// thread has; [`AppError::Invalid`] for one the rules refuse in any case (a source removed,
    /// attempts out of range, something this build cannot honour).
    pub fn gate_request_changes(
        &self,
        current: &GatePolicy,
        request: &GateLayer,
    ) -> Result<bool, AppError> {
        let requested = self
            .cfg
            .gate_rules
            .apply(current, request, &Layer::Thread)
            .map_err(|e| AppError::Invalid(e.to_string()))?;
        Ok(&requested != current)
    }

    /// The person's own threads, and nobody else's: there is no listing of another person's
    /// threads or of everyone's, for any role (ADR 0039). `listing` says the order (newest first,
    /// or the person's own: [`ListOrder`](orch_ports::ListOrder)), which of the archived to list,
    /// and whether to list the threads made by an edit of a message, which are branches of a
    /// conversation the list already shows (ADR 0029, ADR 0042).
    ///
    /// # Errors
    /// [`AppError::Forbidden`] when the person's roles do not hold `thread.read`.
    pub async fn list_threads(
        &self,
        who: &impl Requester,
        listing: ThreadListing,
    ) -> Result<Vec<ThreadRecord>, AppError> {
        let access = self.access(who);
        if !access.has(Permission::ThreadRead) {
            return Err(AppError::missing_permission(Permission::ThreadRead));
        }
        Ok(self.ports.store().list_threads(who.user(), listing).await?)
    }

    /// The person's own hook threads, newest first: the runs that GitHub App webhooks started for them
    /// (ADR 0136), which the list of [`list_threads`](Self::list_threads) never holds. `before` is the id of
    /// the last thread of the page before; an unknown or foreign one yields an empty page.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] when the person's roles do not hold `thread.read`.
    pub async fn list_hook_threads(
        &self,
        who: &impl Requester,
        before: Option<ThreadId>,
        limit: u32,
    ) -> Result<Vec<ThreadRecord>, AppError> {
        let access = self.access(who);
        if !access.has(Permission::ThreadRead) {
            return Err(AppError::missing_permission(Permission::ThreadRead));
        }
        Ok(self
            .ports
            .store()
            .list_hook_threads(who.user(), before, limit)
            .await?)
    }

    /// Which of the person's own threads changed or went since `after`
    /// ([`ThreadStore::thread_changes`]): what a client that holds the list asks for when it comes back.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] when the person's roles do not hold `thread.read`.
    pub async fn thread_changes(
        &self,
        who: &impl Requester,
        after: Option<&orch_ports::ThreadChangeCursor>,
        limit: u32,
        include_edits: bool,
    ) -> Result<orch_ports::ThreadChanges, AppError> {
        let access = self.access(who);
        if !access.has(Permission::ThreadRead) {
            return Err(AppError::missing_permission(Permission::ThreadRead));
        }
        let now = self.ports.clock().now();
        Ok(self
            .ports
            .store()
            .thread_changes(who.user(), after, limit, include_edits, now)
            .await?)
    }

    /// A place for one search, given back when it is dropped; `None` when this process already runs
    /// [`MAX_CONCURRENT_SEARCHES`](crate::MAX_CONCURRENT_SEARCHES). Every surface that searches takes one,
    /// so the bound holds for all of them together.
    pub fn search_slot(&self) -> Option<tokio::sync::SemaphorePermit<'_>> {
        self.search_slots.try_acquire().ok()
    }

    /// Searches the person's own threads (ADR 0068), and nobody else's: a thread is a hit only when its
    /// title, its description or one of its messages holds every term of `request` as the start of a
    /// word (`docs/api/thread-search-v1.md`). What it returns is always a subset of
    /// [`list_threads`](Self::list_threads) for the same archived filter and `include_edits`, for every
    /// role (an administrator finds their own threads too: ADR 0039).
    ///
    /// # Errors
    /// [`AppError::Forbidden`] when the person's roles do not hold `thread.read`; [`AppError::Store`]
    /// when the store is down or the search took too long.
    pub async fn search_threads(
        &self,
        who: &impl Requester,
        request: &orch_ports::SearchRequest,
    ) -> Result<orch_ports::SearchRows, AppError> {
        let access = self.access(who);
        if !access.has(Permission::ThreadRead) {
            return Err(AppError::missing_permission(Permission::ThreadRead));
        }
        Ok(
            orch_ports::ThreadSearch::search_threads(self.ports.store(), who.user(), request)
                .await?,
        )
    }

    /// Pins, archives, moves or ejects one of the person's threads in their list (ADR 0042): a
    /// change of the thread's row in no event of its log, which needs the thread to be the
    /// person's and `thread.read`, not `thread.write`: it changes nothing in the conversation and
    /// nobody else sees it. It returns the thread as it is after; asking for what the row
    /// already is writes nothing.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] when the person's roles do not hold `thread.read`;
    /// [`AppError::NotFound`] for a thread that is not theirs; [`AppError::Arrangement`] with the
    /// code `bad_anchor` (the thread to place it by is gone, nested, archived or the thread itself)
    /// or `nested_row` (a nested thread cannot be pinned or placed: eject it first).
    pub async fn arrange_thread(
        &self,
        who: &impl Requester,
        id: ThreadId,
        change: Arrangement,
    ) -> Result<ThreadRecord, AppError> {
        let access = self.access(who);
        if !access.has(Permission::ThreadRead) {
            return Err(AppError::missing_permission(Permission::ThreadRead));
        }
        // Not found for a thread that is not the person's, whatever their roles (ADR 0039): the
        // store does not see another owner's row either.
        let now = self.ports.clock().now();
        match self
            .ports
            .store()
            .arrange_thread(who.user(), id, change, now)
            .await
        {
            Err(StoreError::Refused(code)) => Err(AppError::arrangement(code)),
            Err(StoreError::NotFound) => Err(AppError::NotFound),
            other => Ok(other?),
        }
    }

    /// A thread `who` may read (`thread.read`, ADR 0033): their own, and no one else's (ADR 0039). A
    /// thread that is not theirs is `NotFound`, the answer for one that does not exist; no role
    /// holding `thread.read` is `Forbidden`, whatever `id` is.
    pub async fn get_thread(
        &self,
        who: &impl Requester,
        id: ThreadId,
    ) -> Result<ThreadRecord, AppError> {
        let access = self.access(who);
        if !access.has(Permission::ThreadRead) {
            return Err(AppError::missing_permission(Permission::ThreadRead));
        }
        let thread = self
            .ports
            .store()
            .get_thread(None, id)
            .await?
            .ok_or(AppError::NotFound)?;
        self.readable(&access, Permission::ThreadRead, thread).await
    }

    /// Renames one of the user's threads, whatever state it is in (a finished thread too: the
    /// title labels the conversation). From then on the title is the person's and nothing else
    /// replaces it. `title` is trimmed and must be one line of 1 to
    /// [`MAX_TITLE_CHARS`](orch_core::MAX_TITLE_CHARS) characters, else
    /// [`AppError::Invalid`]. A thread that has this title from the person already is left as it
    /// is, with no event. Returns the thread as it is afterwards.
    ///
    /// # Errors
    /// [`AppError::Invalid`] for a title that cannot be used, [`AppError::NotFound`] for a thread
    /// that is not the user's.
    pub async fn rename_thread(
        &self,
        who: &impl Requester,
        id: ThreadId,
        title: &str,
    ) -> Result<ThreadRecord, AppError> {
        let (record, seat) = self.writable(&self.access(who), id).await?;
        let title = check_title(title).map_err(|e| AppError::Invalid(e.to_string()))?;
        if record.title == title && record.job.title.source() == TitleSource::User {
            return Ok(record);
        }
        let input = self.sent_by(
            seat.as_ref(),
            Input::Rename {
                user: who.user().clone(),
                title,
            },
        );
        match self.apply(id, input, None, None, None).await? {
            ApplyOutcome::Applied { thread, .. } => Ok(thread),
            ApplyOutcome::Duplicate => Err(AppError::internal(
                "a rename without an idempotency key was reported as a duplicate",
            )),
            ApplyOutcome::Fenced => Err(AppError::internal(
                "a commit without a lease was reported as fenced",
            )),
        }
    }

    /// Writes, or clears, the description of one of the user's threads, whatever state it is in
    /// (ADR 0035). From then on the description is the person's, an empty one included, and the
    /// model is never asked for this thread again. `description` is trimmed and must be one line
    /// of 0 to [`MAX_DESCRIPTION_CHARS`](orch_core::MAX_DESCRIPTION_CHARS) characters, else
    /// [`AppError::Invalid`]; an empty one clears it. A thread that has this description from the
    /// person already is left as it is, with no event. Returns the thread as it is afterwards.
    ///
    /// # Errors
    /// [`AppError::Invalid`] for a description that cannot be used, [`AppError::NotFound`] for a
    /// thread that is not the user's.
    pub async fn describe_thread(
        &self,
        who: &impl Requester,
        id: ThreadId,
        description: &str,
    ) -> Result<ThreadRecord, AppError> {
        let (record, seat) = self.writable(&self.access(who), id).await?;
        let description =
            check_description(description).map_err(|e| AppError::Invalid(e.to_string()))?;
        if record.description.as_deref().unwrap_or_default() == description
            && record.job.description.source() == DescriptionSource::User
        {
            return Ok(record);
        }
        let input = self.sent_by(
            seat.as_ref(),
            Input::SetDescription {
                user: who.user().clone(),
                description,
            },
        );
        match self.apply(id, input, None, None, None).await? {
            ApplyOutcome::Applied { thread, .. } => Ok(thread),
            ApplyOutcome::Duplicate => Err(AppError::internal(
                "a description without an idempotency key was reported as a duplicate",
            )),
            ApplyOutcome::Fenced => Err(AppError::internal(
                "a commit without a lease was reported as fenced",
            )),
        }
    }

    /// Changes the thread's default model and reasoning effort (ADR 0086): what a message that names
    /// none is sent with. `None` leaves an axis as it is, `Some(None)` clears it, `Some(Some(x))` sets
    /// it. A default is **checked when it is set** against the live card of the thread's agent
    /// ([`AppError::PickNotOffered`]), and again whenever a message resolves to it. Nothing is
    /// written to the log. Returns the thread and the default as it is afterwards.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not the user's, [`AppError::Forbidden`] without
    /// `thread.write`, [`AppError::PickNotOffered`] and [`AppError::CardUnavailable`] as for a
    /// message.
    pub async fn set_thread_pick(
        &self,
        who: &impl Requester,
        id: ThreadId,
        model: Option<Option<orch_core::ModelId>>,
        effort: Option<Option<orch_core::ReasoningEffort>>,
    ) -> Result<(ThreadRecord, ModelPick), AppError> {
        let thread = self.writable_thread(&self.access(who), id).await?;
        let store = self.ports.store();
        let mut pick = store.thread_pick(id).await?;
        if let Some(model) = model {
            pick.model = model;
        }
        if let Some(effort) = effort {
            pick.reasoning_effort = effort;
        }
        // A team's members take no key of the person (ADR 0137): refused here, not at the first turn.
        if pick
            .model
            .as_ref()
            .is_some_and(|m| orch_core::is_own_model(m.as_str()))
            && self.is_team_thread(id).await?
        {
            return Err(AppError::Unprocessable(
                "a team thread does not run on your own model; choose another model".to_owned(),
            ));
        }
        // Only what is set is checked: clearing needs no card.
        self.resolve_pick(
            &self.access(who),
            who.user(),
            &thread.target.agent_id,
            Some(pick.clone()),
            &ModelPick::default(),
        )
        .await?;
        store.set_thread_pick(who.user(), id, pick.clone()).await?;
        Ok((thread, pick))
    }

    /// Requests cancellation of the thread's running work. A finished thread is a no-op.
    pub async fn cancel(&self, who: &impl Requester, id: ThreadId) -> Result<(), AppError> {
        let (_, seat) = self.writable(&self.access(who), id).await?;
        let cancel = Input::Cancel {
            user: who.user().clone(),
        };
        self.apply(id, self.sent_by(seat.as_ref(), cancel), None, None, None)
            .await?;
        Ok(())
    }
}
