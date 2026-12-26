//! Forking a thread and reading its branches: the rail, the replay check, and the copy of files to a fork.

use std::collections::BTreeMap;

use futures::StreamExt;
use orch_core::{
    Actor, AgentTarget, BranchPoint, Event, ForkKind, ForkPoint, ForkSource, Input, Job,
    MAX_FORK_FAMILY, ModelPick, Replacement, ThreadForkedData, ThreadId, ThreadRecord, UserId,
    branch_points, copied, family_root, file_refs, fork_commit, fork_cut, fork_message, is_fork_at,
    rail_parent_of_fork, transition,
};
use orch_ports::{
    ArtifactError, ArtifactKey, ArtifactStore, Clock, ForkOrigin, IdGen, NewThreadRecord, Ports,
    ThreadStore, Topic,
};

use super::agent_memory::switch_memory;
use super::{
    App, BranchView, Branches, FirstMessage, ForkAt, ForkRequest, Forked, SiblingView,
    check_catalog, is_fork_of, replaced_locale, replaced_network, replaced_pick, replaced_tier,
    validate_text,
};
use crate::{AppError, Requester};

impl<P: Ports> App<P> {
    /// The row of the person's list a fork of `parent` is nested under (ADR 0042, decision 3): the
    /// row the person sees, one level deep, and none for an edit (an edit branch is not listed) or
    /// when that row is archived (the fork would be out of sight with its block).
    async fn fork_rail_parent(
        &self,
        user: &UserId,
        parent: &ThreadRecord,
        kind: ForkKind,
    ) -> Result<Option<ThreadId>, AppError> {
        Ok(self
            .fork_rail_row(user, parent, kind)
            .await?
            .filter(|r| r.archived_at.is_none())
            .map(|r| r.id))
    }

    /// The row of the person's list a thread made from `parent` is nested under, archived or not:
    /// what [`fork_rail_parent`](Self::fork_rail_parent) decides before it leaves out an archived
    /// row. A child session's thread (ADR 0072) is nested under its parent's row even when the
    /// parent is archived, where it is archived with the block.
    pub(super) async fn fork_rail_row(
        &self,
        user: &UserId,
        parent: &ThreadRecord,
        kind: ForkKind,
    ) -> Result<Option<ThreadRecord>, AppError> {
        if kind == ForkKind::Edit {
            return Ok(None);
        }
        let store = self.ports.store();
        let family_root = if parent
            .forked_from
            .is_some_and(|origin| origin.kind == ForkKind::Edit)
        {
            let family = store.fork_family(user, parent.id).await?;
            match family_root(&family, parent.id) {
                Some(root) => store.get_thread(Some(user), root).await?,
                None => None,
            }
        } else {
            None
        };
        let Some(seen) = rail_parent_of_fork(parent, family_root.as_ref()) else {
            return Ok(None);
        };
        Ok(if seen == parent.id {
            Some(parent.clone())
        } else {
            store.get_thread(Some(user), seen).await?
        })
    }

    /// Makes a new thread from one of the user's (ADR 0029): the parent's events up to a cut,
    /// copied, then a `thread_forked` event; for an edit, also the message that replaces the
    /// parent's and its delegation to the agent. The fork has its own A2A context, the parent's
    /// title and title ledger, the deployment's gate for its agent, and is `done` (a finished job)
    /// until a message is sent; an edit is `queued` at once.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not the user's, [`AppError::Fork`] for a cut
    /// the thread does not allow (a seq outside the log, a replacement of something that is not a
    /// person's message, a turn that is still going on), [`AppError::Invalid`] for a text or a
    /// target that cannot be used, [`AppError::Refused`] for an id that another thread has or a
    /// family of edits with no room, and what resolving the target says (the registry or the
    /// agent's card unreachable).
    pub async fn fork_thread(
        &self,
        who: &impl Requester,
        parent_id: ThreadId,
        req: ForkRequest,
    ) -> Result<Forked, AppError> {
        let user = who.user();
        let access = self.access(who);
        // A fork is a thread of the person's own, and a copy of one they may act on.
        let parent = self.writable_thread(&access, parent_id).await?;
        // The thread of a helper session is one part of its parent's conversation (ADR 0072).
        if parent.child_of.is_some() {
            return Err(AppError::child_thread());
        }
        if let Some(id) = req.id {
            match self.find_own_thread(user, id).await? {
                Some(existing) if self.is_replay(&existing, parent_id, &req.at).await? => {
                    return Ok(Forked {
                        thread: existing,
                        created: false,
                    });
                }
                Some(_) => {
                    return Err(AppError::Refused(
                        "a thread with this id exists and is not this fork".to_owned(),
                    ));
                }
                None => {}
            }
        }
        let at = req.at.clone();
        let replaced_seq = match &req.at {
            ForkAt::Replace { seq, .. } => Some(*seq),
            ForkAt::AfterTurn { .. } => None,
        };
        let (point, kind, replacement) = match req.at {
            ForkAt::AfterTurn { seq, first: None } => {
                (ForkPoint::AfterTurn(seq), ForkKind::Fork, None)
            }
            ForkAt::AfterTurn {
                seq,
                first: Some(first),
            } => {
                validate_text(&first.text)?;
                check_catalog(first.ui_catalog.as_ref())?;
                (
                    ForkPoint::AfterTurn(seq),
                    ForkKind::Fork,
                    Some(Replacement {
                        text: first.text,
                        message_id: first.message_id,
                        catalog: first.ui_catalog,
                        mentions: first.mentions,
                        tier: first.tier,
                        tier_cap: None,
                        network: orch_core::NetworkPin {
                            tier: first.network_tier,
                            cap: None,
                        },
                        locale: first.locale,
                        pick: first.pick,
                        signed_prompt: first.signed_prompt,
                        run_id: first.run_id,
                        origin: first.origin,
                        edge: None,
                    }),
                )
            }
            ForkAt::Replace {
                seq,
                text,
                message_id,
                tier,
                network_tier,
                locale,
                pick,
                signed_prompt,
            } => {
                validate_text(&text)?;
                let mut edit = Replacement::edit(text, message_id, None, signed_prompt);
                edit.tier = tier;
                edit.network.tier = network_tier;
                edit.locale = locale;
                edit.pick = pick;
                (ForkPoint::Replace(seq), ForkKind::Edit, Some(edit))
            }
        };
        let mut target = req.target.unwrap_or_else(|| parent.target.clone());
        // A fork is a new thread: it is created under the canonical id (ADR 0049).
        target.agent_id = self.agents.canonical(&target.agent_id);
        let replacement = replacement.map(|mut r| {
            r.mentions = self.canonical_mentions(std::mem::take(&mut r.mentions));
            // the client of the fork's request, from the requester alone
            r.edge = who.edge_client().cloned();
            r
        });
        self.validate_target(&access, &target).await?;
        // a fork is a new thread: a person who is blocked from starting new work makes none, whether or not
        // it starts an agent (the kill switch, issue #295)
        self.check_block(&access, who).await?;
        if replacement.is_some() {
            // a fork that starts with a new message starts an agent: the gate and the allowance apply
            self.check_signup(&access, who).await?;
            // a fork waits for nothing: over a `pause` rule it is refused, as a message to a run in flight is
            self.check_allowance(&access, who.user(), false).await?;
        }
        // The parent as it was when read: its state and its log up to `last_seq` agree, whatever
        // is written to it from now on.
        let events = self.read_log(parent_id, parent.last_seq).await?;
        // The mentions of a first message are checked against the fork's own agent, the one that
        // reads the message, before anything is written (an edit mentions nobody). So is its access
        // tier (ADR 0061): the one it names, or for an edit that names none the tier of the message
        // it replaces, each lowered to what the person's cap and the agent's card allow.
        let replacement = match replacement {
            Some(mut replacement) => {
                self.check_mentions(
                    &access,
                    &target.agent_id,
                    &replacement.text,
                    &mut replacement.mentions,
                )
                .await?;
                let inherited = replaced_seq
                    .filter(|_| replacement.tier.is_none())
                    .and_then(|seq| replaced_tier(&events, seq));
                let pin = self
                    .resolve_tier(&access, &target.agent_id, replacement.tier, inherited)
                    .await?;
                replacement.tier = pin.tier;
                replacement.tier_cap = pin.cap;
                // so is the network tier (ADR 0062)
                let named = replacement.network.tier;
                let inherited = replaced_seq
                    .filter(|_| named.is_none())
                    .and_then(|seq| replaced_network(&events, seq));
                replacement.network = self
                    .resolve_network(&access, &target.agent_id, named, inherited)
                    .await?;
                // An edit that names no interface locale carries the replaced message's, as it
                // carries its tier: the message it continues was written on a screen that read in
                // that language (ADR 0085).
                if replacement.locale.is_none() {
                    replacement.locale = replaced_seq.and_then(|seq| replaced_locale(&events, seq));
                }
                // The model and effort are checked against the fork's agent before anything is
                // written (ADR 0086): the pick it names, or for an edit that names none the one of
                // the message it replaces, which the card must still offer.
                let named = replacement
                    .pick
                    .take()
                    .or_else(|| replaced_seq.and_then(|seq| replaced_pick(&events, seq)));
                replacement.pick = self
                    .resolve_pick(
                        &access,
                        user,
                        &target.agent_id,
                        named,
                        &ModelPick::default(),
                    )
                    .await?;
                Some(replacement)
            }
            None => None,
        };
        let gate = self.resolve_gate(&target.agent_id, None)?;
        if kind == ForkKind::Edit {
            let family = self.ports.store().fork_family(user, parent_id).await?;
            if family.len() >= MAX_FORK_FAMILY {
                return Err(AppError::Refused(format!(
                    "this conversation has {MAX_FORK_FAMILY} branches already"
                )));
            }
        }

        let cut = fork_cut(&events, parent.state, point)?;
        let data = ThreadForkedData {
            from: ForkSource {
                thread_id: parent_id,
                seq: cut,
            },
            kind,
            title: parent.title.clone(),
            description: parent.description.clone(),
            target: target.clone(),
        };
        let has_message = replacement.is_some();
        let (next, cmds) = fork_commit(
            user,
            data,
            copied(&events, cut),
            gate,
            parent.job.title,
            parent.job.description,
            replacement,
        )?;
        let now = self.ports.clock().now();
        // The first message of a fork is a message (an edit replaces one and appends a user
        // message): over a `messages` rule of the person it is refused before anything
        // is written (ADR 0081, decision 4).
        if has_message {
            self.check_message_limit(&access, user, false).await?;
        }
        // a fork is a thread of its own: over a `threads` rule it is refused too
        self.check_thread_limit(&access, user).await?;
        // the fork's own agent (the forker's, a parent's recorded route is its owner's): recorded
        // with the fork, which has a binding of its own and no context at either agent yet
        self.check_own_agent_proof(&access, who, &target.agent_id)
            .await?;
        let mut route = self.own_agent_id(user, &target.agent_id);
        if has_message
            && route.is_some()
            && let Some(own) = self.ensure_own_agent(user, &target.agent_id).await?
        {
            // the name the platform answered with is the route, as for a first message
            route = Some(own);
        }
        // the fork's agent against the forker's caps (sys#1077); a fork with no message has not made their own
        // agent yet, and its card can be read only once it is there
        if !has_message
            && route.is_some()
            && self.sandbox_caps(&access, user).await?.is_some()
            && let Some(own) = self.ensure_own_agent(user, &target.agent_id).await?
        {
            route = Some(own);
        }
        let started = self
            .check_sandbox(&access, who, &target.agent_id, route.as_ref())
            .await?;
        // the wait may have taken seconds: the fork's message is stamped when it is written
        let now = if has_message {
            self.ports.clock().now()
        } else {
            now
        };
        // A fork has the servers its copied log left attached, but for the agent it talks to and
        // for the person who owns it: one that agent may not use, and one of a person's own
        // servers that its new owner does not own, is detached in the fork's own log, so the log
        // and the thread agree (a server the deployment no longer lists is kept: a thread keeps
        // its attachments).
        let (next, cmds) = {
            let (mut next, mut cmds) = (next, cmds);
            let kept = self
                .carried_tools(
                    user,
                    &target.agent_id,
                    &next.job.tools,
                    self.may_add_own(who),
                )
                .await?;
            if kept != next.job.tools {
                let (after, detach) = transition(
                    &next,
                    &Input::SetTools {
                        user: user.clone(),
                        servers: kept,
                    },
                )?;
                next = after;
                cmds.extend(detach);
            }
            next.job.route = route;
            // the copied conversation holds them, wherever it was cut; so does one somebody else shared
            next.job.outside_words = parent.owner != *user
                || !self.is_the_owners_alone(&parent, &target.agent_id).await?;
            started.keep_on(&mut next.job);
            // The copy says the switch as it was at the cut; the fork starts with the one it is due
            // (ADR 0091), in its own log.
            let on = self
                .fork_has_memory(who, &parent, &target.agent_id, next.job.outside_words)
                .await;
            next = switch_memory(next, &mut cmds, Actor::system(), on)?;
            // the request that made the fork is the one that created the thread
            next.job.thread_edge_client = who.edge_client().cloned();
            (next, cmds)
        };
        let job = (next.job != Job::default()).then_some(next.job);
        let commit = self.build_commit(&target, next.state, job, cmds, None, None, now);
        let id = req
            .id
            .unwrap_or_else(|| ThreadId(self.ports.ids().new_id()));
        let new = NewThreadRecord {
            id,
            owner: user.clone(),
            title: parent.title.clone(),
            description: parent.description.clone(),
            target,
            // a fork is a context of its own, assigned by the agent with the fork's first answer
            // (ADR 0055)
            context_id: None,
            rail_parent: self.fork_rail_parent(user, &parent, kind).await?,
            child_of: None,
            // what was said in a temporary chat does not outlive it in an edit or a fork of it
            temporary: parent.temporary,
            main: false,
            hook: None,
            now,
        };
        let origin = ForkOrigin {
            parent: parent_id,
            cut,
            kind,
        };
        // Files first, then the reference (as the ingest does, ADR 0032): the copied events refer to
        // files by hash, a file's key holds the thread of the event that is read, and in the fork
        // that is the fork's own id (ADR 0043, decision 8). A copy that fails fails the fork and
        // nothing is committed. An orphan copy, of a fork that then fails to commit, is left: it
        // is under a thread that does not exist and nothing refers to it; the orphan sweep removes it
        // once it is older than `retention.orphanFilesDays` (ADR 0094), and a copy is kept now,
        // so it is never as old as the file it copies.
        self.copy_files_to_fork(parent_id, id, copied(&events, cut))
            .await?;
        // The person's own files go the same way, by the account of the person who forks (ADR 0128,
        // amended): the copied messages name them by hash, and a file's key holds the thread.
        self.copy_person_files_to_fork(user, parent_id, id, copied(&events, cut))
            .await?;
        match self.ports.store().fork_thread(new, origin, commit).await {
            Ok((thread, events)) => {
                self.count_clients(Some(who.edge_client().and_then(|c| c.kind)), &events);
                self.notify(Topic::Thread(id)).await;
                if has_message {
                    self.notify(Topic::Outbox).await;
                }
                Ok(Forked {
                    thread,
                    created: true,
                })
            }
            Err(e) => {
                // A concurrent request with the same id may have made it first.
                match self.ports.store().get_thread(None, id).await {
                    Ok(Some(existing)) if &existing.owner == user => {
                        if self.is_replay(&existing, parent_id, &at).await? {
                            Ok(Forked {
                                thread: existing,
                                created: false,
                            })
                        } else {
                            Err(AppError::Refused(
                                "a thread with this id exists and is not this fork".to_owned(),
                            ))
                        }
                    }
                    Ok(Some(_)) => Err(AppError::Refused(
                        "a thread with this id exists and is not this fork".to_owned(),
                    )),
                    Ok(None) | Err(_) => Err(e.into()),
                }
            }
        }
    }

    /// Whether `existing`, which has the id a request chose, is the fork that request made: a
    /// fork of `parent`; and, for a fork made with its first message, one that was cut where the
    /// request cuts (the same `after`, [`is_fork_at`]) and holds that very message (the same text
    /// and ids), so that the resend of a request whose response was lost is the replay of its
    /// fork, and nothing else is (ADR 0042, decision 9).
    async fn is_replay(
        &self,
        existing: &ThreadRecord,
        parent: ThreadId,
        at: &ForkAt,
    ) -> Result<bool, AppError> {
        let ForkAt::AfterTurn {
            seq,
            first: Some(first),
        } = at
        else {
            return Ok(is_fork_of(existing, parent));
        };
        let Some(origin) = existing.forked_from else {
            return Ok(false);
        };
        // the copy of the parent's log is all that tells where it was cut
        let copy = self.read_log(existing.id, origin.seq).await?;
        if !is_fork_at(existing, &copy, parent, *seq) {
            return Ok(false);
        }
        // and the fork's own words come right after `thread_forked` (and a catalog)
        let own = self
            .ports
            .store()
            .list_events(existing.id, origin.seq, 4)
            .await?;
        Ok(fork_message(&own, origin.seq).is_some_and(|m| {
            m.text == first.text && m.message_id == first.message_id && m.run_id == first.run_id
        }))
    }

    /// Makes a fork **with its first message**, in one store transaction (ADR 0042, decision 8):
    /// the thread `id` the caller chose, a copy of `parent`'s log up to the end of the turn that
    /// holds the event `after`, `thread_forked`, the message and the next job's start, as for a new
    /// thread, so the fork is `queued` and its agent is told the conversation it continues
    /// (ADR 0029). Nothing exists until this returns: a refusal, or a failure, leaves no thread.
    ///
    /// This is [`fork_thread`](Self::fork_thread) at [`ForkAt::AfterTurn`] with a first message,
    /// for the surface that creates a fork by its first message (AG-UI `vymalo.fork`). `target` is
    /// the agent that answers (the parent's when `None`). The person needs `thread.write` on the
    /// parent and `agent.invoke` for the target; the message is checked as the first message of a
    /// new thread is (text, UI catalog), its mentions against the target as [`submit`](Self::submit)
    /// does, and the fork's files are copied as for any fork.
    ///
    /// A thread that has `id` already is [`Forked::created`] `false` when it is the fork a repeat
    /// of this request made (a fork of `parent` cut where `after` cuts, the same person's): the
    /// replay, which writes no second message. Any other thread with that id is
    /// [`AppError::Refused`] (409); one that is somebody else's is [`AppError::NotFound`].
    ///
    /// # Errors
    /// As [`fork_thread`](Self::fork_thread): [`AppError::NotFound`] for a parent that is not the
    /// person's, [`AppError::Fork`] for a turn that is still going on
    /// ([`ForkError::TurnOpen`]) or an `after` outside the log, [`AppError::Invalid`] and
    /// [`AppError::Unprocessable`] for a text, catalog, mention or target that cannot be used.
    pub async fn fork_and_send(
        &self,
        who: &impl Requester,
        parent: ThreadId,
        id: ThreadId,
        after: i64,
        target: Option<AgentTarget>,
        first: FirstMessage,
    ) -> Result<Forked, AppError> {
        self.fork_thread(
            who,
            parent,
            ForkRequest {
                at: ForkAt::AfterTurn {
                    seq: after,
                    first: Some(first),
                },
                target,
                id: Some(id),
            },
        )
        .await
    }

    /// Copies every file the `events` (the part of the parent's log a fork starts with) refer to,
    /// from the parent's keys to the fork's, so the fork opens what it inherited.
    ///
    /// A file the store does not have under the parent (an event that refers to a file that was
    /// never kept, or a deployment without a store) is skipped, with a log line: such a file
    /// does not open in the parent either, and it must not stop a person from forking the
    /// conversation. Any other failure of the store is the fork's.
    async fn copy_files_to_fork(
        &self,
        parent: ThreadId,
        fork: ThreadId,
        events: &[Event],
    ) -> Result<(), AppError> {
        self.copy_artifacts(parent, fork, file_refs(events)).await
    }

    /// Copies the kept files `hashes` from the keys of the thread `parent` to those of `fork`, as
    /// [`copy_files_to_fork`](Self::copy_files_to_fork) says.
    pub(super) async fn copy_artifacts(
        &self,
        parent: ThreadId,
        fork: ThreadId,
        hashes: std::collections::BTreeSet<String>,
    ) -> Result<(), AppError> {
        // A thread with many files copies a few at a time.
        const CONCURRENT_COPIES: usize = 8;
        let copies = hashes.into_iter().filter_map(|sha256| {
            let key_of = |thread| ArtifactKey::parse(&format!("threads/{thread}/{sha256}"));
            match (key_of(parent), key_of(fork)) {
                (Ok(from), Ok(to)) => Some((from, to)),
                _ => {
                    tracing::warn!(thread = %parent, "a copied event refers to a file by a hash that is not one; not copied");
                    None
                }
            }
        });
        let mut copies = futures::stream::iter(copies)
            .map(|(from, to)| async move {
                match self.ports.artifacts().copy(&from, &to).await {
                    Err(ArtifactError::NotFound | ArtifactError::NotConfigured) => {
                        tracing::debug!(
                            thread = %from.thread(),
                            fork = %to.thread(),
                            "a copied event refers to a file the store does not have; not copied"
                        );
                        Ok(())
                    }
                    other => other,
                }
            })
            .buffer_unordered(CONCURRENT_COPIES);
        while let Some(copied) = copies.next().await {
            copied?;
        }
        Ok(())
    }

    /// The messages of one of the user's threads that have other versions: the other branches of
    /// the conversation it is one of, with the title of each (ADR 0029). A thread that was never
    /// edited, and whose messages nobody edited, has none.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not the user's.
    pub async fn branches(&self, who: &impl Requester, id: ThreadId) -> Result<Branches, AppError> {
        let thread = self.get_thread(who, id).await?;
        // The family is the thread's owner's, who is the caller.
        let owner = thread.owner.clone();
        let family = self.ports.store().fork_family(&owner, id).await?;
        let root = family_root(&family, id).unwrap_or(thread.id);
        let mut titles: BTreeMap<ThreadId, String> = BTreeMap::new();
        let mut points = Vec::new();
        for BranchPoint {
            seq,
            siblings,
            current,
        } in branch_points(&family, id)
        {
            let mut views = Vec::with_capacity(siblings.len());
            for sibling in siblings {
                let title = match titles.get(&sibling.thread_id) {
                    Some(title) => title.clone(),
                    None => {
                        let title = self
                            .ports
                            .store()
                            .get_thread(Some(&owner), sibling.thread_id)
                            .await?
                            .map(|t| t.title)
                            .unwrap_or_default();
                        titles.insert(sibling.thread_id, title.clone());
                        title
                    }
                };
                views.push(SiblingView {
                    thread_id: sibling.thread_id,
                    seq: sibling.seq,
                    title,
                });
            }
            points.push(BranchView {
                seq,
                index: current,
                siblings: views,
            });
        }
        Ok(Branches { root, points })
    }
}
