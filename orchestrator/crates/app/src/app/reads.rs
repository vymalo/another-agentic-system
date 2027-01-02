//! What the log says, to a caller and to the surfaces: exports, what the person said, the tool-facing reads
//! and the live event feed.

use std::collections::VecDeque;
use std::sync::Arc;

use futures::StreamExt;
use futures::stream::BoxStream;
use orch_core::{
    AskLimits, Event, EventKind, LiveText, PersonSaid, PersonSaidBuilder, ProjectRefusal,
    ProjectThreads, ThreadId, ThreadRecord, UiCatalogData, UserId, report,
};
use orch_ports::{Clock, PersonStamp, Ports, ThreadStore, Topic, Wakeup};
use tokio::time::Instant;

use super::{App, FeedItem, LOG_PAGE, RECHECK_ROW, ThreadExport, person_stamp_of, serialized_len};
use crate::{AppError, Requester};

impl<P: Ports> App<P> {
    /// The whole log of a thread up to `last_seq`, read in pages; a log longer than an export
    /// reads ([`AppConfig::max_export_events`]) is too long to fork.
    pub(super) async fn read_log(
        &self,
        id: ThreadId,
        last_seq: i64,
    ) -> Result<Vec<Event>, AppError> {
        let mut events: Vec<Event> = Vec::new();
        let mut after = 0;
        while after < last_seq {
            let page = self.ports.store().list_events(id, after, LOG_PAGE).await?;
            let Some(last) = page.last() else { break };
            after = last.seq;
            events.extend(page.into_iter().filter(|e| e.seq <= last_seq));
            if events.len() > self.cfg.max_export_events {
                return Err(AppError::Invalid(
                    "the thread is too long to fork".to_owned(),
                ));
            }
        }
        Ok(events)
    }

    /// What an ask is checked against and how long it may run (`asks` of the configuration,
    /// ADR 0026).
    pub fn ask_limits(&self) -> AskLimits {
        self.cfg.asks
    }

    /// The log of thread `id` after `after`, then what is appended, for the thread-tools endpoint:
    /// what `ask_agent` follows while it waits for the asked agent. Whatever the thread's owner:
    /// the token the endpoint verified authorised this thread, so there is no ownership check, as
    /// for [`thread_for_tools`](Self::thread_for_tools). Replays and follows exactly as
    /// [`event_stream`](Self::event_stream) does.
    ///
    /// # Errors
    ///
    /// [`AppError::NotFound`] for a thread that does not exist, [`AppError::Store`] when the store
    /// fails.
    pub async fn thread_events_for_tools(
        self: &Arc<Self>,
        id: ThreadId,
        after: i64,
    ) -> Result<BoxStream<'static, Event>, AppError> {
        let thread = self.thread_for_tools(id).await?.ok_or(AppError::NotFound)?;
        Ok(self.events_after(&thread, None, after))
    }

    /// The thread `id` for the thread-tools endpoint (`thread-tools/v1`), whatever its owner: what
    /// authorises the call is the token the endpoint has verified, not a user, so there is no
    /// ownership check here. `None` when nothing has this id. The endpoint reads the owner off
    /// the record, and the agent the thread is addressed to.
    pub async fn thread_for_tools(&self, id: ThreadId) -> Result<Option<ThreadRecord>, AppError> {
        Ok(self.ports.store().get_thread(None, id).await?)
    }

    /// The UI catalog `get_ui_catalog` gives for thread `id`: the one its ledger names as current
    /// (the highest version recorded, ADR 0023), read from the `ui_catalog` event that carried it,
    /// found by its digest ([`ThreadStore::ui_catalog_event`]) however many catalogs of lower
    /// versions were recorded after it. `None` when the thread has none (the web that opened it
    /// sent none) or does not exist.
    ///
    /// No user check: the token the endpoint verified authorised this thread.
    ///
    /// # Errors
    ///
    /// [`AppError::Store`] when the store fails, and [`AppError::Internal`] when the ledger names
    /// a catalog the log does not hold (the ledger and the log disagree: a bug).
    pub async fn thread_ui_catalog(&self, id: ThreadId) -> Result<Option<UiCatalogData>, AppError> {
        let store = self.ports.store();
        let Some(thread) = store.get_thread(None, id).await? else {
            return Ok(None);
        };
        let Some(current) = thread.job.catalog.current() else {
            return Ok(None);
        };
        match store.ui_catalog_event(id, &current.digest).await? {
            Some(Event {
                body: orch_core::EventBody::UiCatalog(data),
                ..
            }) => Ok(Some(data)),
            _ => Err(AppError::internal(
                "the thread's current UI catalog is not in its log",
            )),
        }
    }

    /// The signed prompt of the latest message of thread `id` (ADR 0087, the owner's decision of
    /// 2026-12-03), as its job ledger holds it: what a send the orchestrator starts itself (an ask,
    /// a verification) forwards. `None` when the latest message carried none, when the thread has no
    /// message yet, or when the prompt has no binding (an agent is never sent an envelope alone).
    /// Read at every send and never remembered: a message the person sent meanwhile replaces it.
    ///
    /// # Errors
    ///
    /// [`AppError::Store`] when the store fails.
    pub async fn thread_signed_prompt(
        &self,
        id: ThreadId,
    ) -> Result<Option<orch_core::SignedPrompt>, AppError> {
        let statement = match self.statement_of(id).await {
            Ok(statement) => statement,
            // a paused project: the work counts for nobody, so no call is made
            Err(AppError::Project(ProjectRefusal::NoPledge)) => return Ok(None),
            Err(error) => return Err(error),
        };
        let signed = self
            .ports
            .store()
            .get_thread(None, id)
            .await?
            .and_then(|thread| thread.job.signed_prompt)
            .filter(|signed| signed.binding.is_some());
        Ok(match (signed, statement) {
            (Some(signed), Some(statement)) => Some(signed.with_pledge(statement)),
            (signed, _) => signed,
        })
    }

    /// The person a call about thread `id` is made for, as the orchestrator vouches for them to an agent
    /// of its own (ADR 0126): the thread, its owner, and the kind and device the edge stamped on the
    /// request that started the work (the job's, else the conversation's). `None` for a thread that
    /// does not exist. Read at every call and never remembered. No user check: the dispatcher reads it
    /// for a thread it works.
    ///
    /// # Errors
    ///
    /// [`AppError::Store`] when the store fails.
    pub async fn person_stamp(&self, id: ThreadId) -> Result<Option<PersonStamp>, AppError> {
        Ok(self
            .ports
            .store()
            .get_thread(None, id)
            .await?
            .map(|thread| person_stamp_of(&thread)))
    }

    /// What the person said in thread `id`, as an **asked** agent is told it (ADR 0026, amended
    /// 2026-10-17, fourth note; `person` of the `thread-tools/v1` metadata): the `text` of every
    /// `user_message` whose origin is a person's ([`Origin::is_person`]), every job of the thread,
    /// oldest first, as written, a steered message among them, under the bounds of [`PersonSaid`]
    /// (an entry cut at [`MAX_PERSON_SAID_ENTRY_BYTES`](orch_core::MAX_PERSON_SAID_ENTRY_BYTES),
    /// the oldest left out whole beyond [`MAX_PERSON_SAID_BYTES`](orch_core::MAX_PERSON_SAID_BYTES)
    /// and counted). A fork's log begins with a copy of its parent's events (ADR 0029), so the
    /// copied messages count on their own. The person's form answers (`ui_action`) are not carried:
    /// without the form the orchestrator cannot tell a typed field from a chosen option. Empty for
    /// a thread that does not exist.
    ///
    /// The thread's `user_message` events are read forward in pages through
    /// [`ThreadStore::list_events_of_kind`], up to the thread's `last_seq`: the store answers from
    /// its index of `(thread, kind, seq)`, so a thread of 5 000 events costs the messages it holds
    /// rather than 5 000 rows (ANR-1717). A store that has not written the query keeps compiling
    /// and reads the whole log, as this used to. What is kept while paging is bounded by the
    /// builder. No user check: the dispatcher reads it for the thread an ask is on.
    ///
    /// # Errors
    ///
    /// [`AppError::Store`] when the store fails.
    pub async fn person_said(&self, id: ThreadId) -> Result<PersonSaid, AppError> {
        let store = self.ports.store();
        let Some(thread) = store.get_thread(None, id).await? else {
            return Ok(PersonSaid::default());
        };
        let mut said = PersonSaidBuilder::new();
        let mut after = 0;
        'pages: while after < thread.last_seq {
            let page = store
                .list_events_of_kind(id, orch_core::EventKind::UserMessage, after, LOG_PAGE)
                .await?;
            let Some(last) = page.last() else { break };
            after = last.seq;
            for event in page {
                if event.seq > thread.last_seq {
                    break 'pages;
                }
                if let orch_core::EventBody::UserMessage(m) = &event.body
                    && m.origin.is_person()
                {
                    said.push(&m.text);
                }
            }
        }
        Ok(said.finish())
    }

    /// A snapshot of one of the user's threads for sharing: the thread with its job ledger, its
    /// binding and its whole event log. Someone else's thread is `NotFound`, like every read.
    ///
    /// The log is read in pages through [`ThreadStore::list_events`]; nothing new is asked of the
    /// store. The read stops at [`AppConfig::max_export_events`] events or
    /// [`AppConfig::max_export_bytes`] bytes of serialized events, whichever comes first, and
    /// says so (`truncated`): what is read is always the head of the log.
    pub async fn export_thread(
        &self,
        who: &impl Requester,
        id: ThreadId,
    ) -> Result<ThreadExport, AppError> {
        let thread = self.get_thread(who, id).await?;
        let store = self.ports.store();
        let mut events: Vec<Event> = Vec::new();
        let mut bytes = 0_usize;
        let mut after = 0;
        'pages: while after < thread.last_seq {
            let page = store.list_events(id, after, LOG_PAGE).await?;
            let Some(last) = page.last() else { break };
            after = last.seq;
            for event in page {
                if event.seq > thread.last_seq {
                    break 'pages;
                }
                // The comma between two events counts too.
                let size = serialized_len(&event).saturating_add(1);
                if events.len() >= self.cfg.max_export_events
                    || bytes.saturating_add(size) > self.cfg.max_export_bytes
                {
                    break 'pages;
                }
                bytes += size;
                events.push(event);
            }
        }
        let truncated = events
            .last()
            .map_or(thread.last_seq > 0, |e| e.seq < thread.last_seq);
        let binding = store.get_binding(id).await?;
        // The ledger holds the prompt signature of a message a Stop & send is waiting to deliver
        // (ADR 0087), and the client its token named. Neither is part of what a person is handed,
        // so they leave here, where every user of an export reads it from.
        // The words of the person's notes stay with the person: a note is never copied into an export
        // (ADR 0091, decision 7).
        for event in &mut events {
            if let orch_core::EventBody::AgentStep(step) = &mut event.body {
                *step = step.clone().without_note_words();
            }
        }
        let mut thread = thread;
        thread.job.signed_prompt = None;
        thread.job.after_stop_signed_prompt = None;
        thread.job.after_stop_client = None;
        thread.job.after_stop_subject = None;
        thread.job.unproven = None;
        // What waits in a chat of a shared project (ADR 0139) is other people's too; the log has its words.
        if let Some(chat) = &mut thread.job.project {
            chat.waiting.clear();
        }
        // The devices the edge stamped are personal data and stay in the ledger (the kinds go).
        for client in [
            &mut thread.job.edge_client,
            &mut thread.job.thread_edge_client,
            &mut thread.job.after_stop_edge_client,
        ]
        .into_iter()
        .flatten()
        {
            client.device = None;
        }
        Ok(ThreadExport {
            thread,
            binding,
            events,
            truncated,
            exported_at: self.ports.clock().now(),
        })
    }

    /// Events with `seq > after`, oldest first.
    pub async fn list_events(
        &self,
        who: &impl Requester,
        id: ThreadId,
        after: i64,
        limit: u32,
    ) -> Result<Vec<Event>, AppError> {
        self.get_thread(who, id).await?;
        Ok(self.ports.store().list_events(id, after, limit).await?)
    }

    /// The newest `limit` events of `kind` of one of the user's threads, newest first (one
    /// bounded read; someone else's thread is `NotFound`).
    pub async fn latest_events(
        &self,
        who: &impl Requester,
        id: ThreadId,
        kind: EventKind,
        limit: u32,
    ) -> Result<Vec<Event>, AppError> {
        self.get_thread(who, id).await?;
        Ok(self.ports.store().latest_events(id, kind, limit).await?)
    }

    /// Replays every event with `seq > after` (`after` beyond the end of the log counts as the
    /// end), then streams live ones, without gaps or duplicates. Wakeups make it prompt; a
    /// periodic poll makes it correct without them.
    /// Once shutdown started and the stream has caught up, it ends (within one poll interval).
    pub async fn event_stream(
        self: &Arc<Self>,
        who: &impl Requester,
        id: ThreadId,
        after: i64,
    ) -> Result<BoxStream<'static, Event>, AppError> {
        let thread = self.get_thread(who, id).await?;
        Ok(self.events_after(&thread, Some(who.user()), after))
    }

    /// [`event_stream`](Self::event_stream) with the live text of the thread's replies mixed in
    /// (ADR 0027): what a viewer's AG-UI stream is made of.
    ///
    /// The log events are exactly those of `event_stream`. The live pieces are every piece of
    /// this thread that the processes of the deployment publish (the dispatcher that holds the
    /// agent's stream may be another process: the pieces travel on the wakeup port), subscribed
    /// to **before** the first log read. They are best effort, and **only yielded once the log has
    /// been read up to the thread's last event at the time of the call**: a piece that arrives
    /// during the replay of old events would be shown under whatever that replay has open. One that
    /// is taken off the subscription meanwhile is dropped (the sender repeats the text so far every
    /// second), one still waiting in it follows the replay. The stream ends when the event stream
    /// does (the process is shutting down).
    pub async fn thread_feed(
        self: &Arc<Self>,
        who: &impl Requester,
        id: ThreadId,
        after: i64,
    ) -> Result<BoxStream<'static, FeedItem>, AppError> {
        let thread = self.get_thread(who, id).await?;
        Ok(self.feed_of(&thread, Some(who.user()), after))
    }

    /// [`thread_feed`](Self::thread_feed) for a thread the caller has already decided may be read:
    /// the owner's, or one read through its link (ADR 0040).
    pub(super) fn feed_of(
        self: &Arc<Self>,
        thread: &ThreadRecord,
        reader: Option<&UserId>,
        after: i64,
    ) -> BoxStream<'static, FeedItem> {
        let id = thread.id;
        let head = thread.last_seq;
        // Before the first read, so a piece published while the log is being read is not lost.
        let live = self.ports.wakeup().subscribe_live();
        let events = self.events_after(thread, reader, after);
        struct St {
            id: ThreadId,
            events: BoxStream<'static, Event>,
            live: BoxStream<'static, LiveText>,
            live_open: bool,
            head: i64,
            caught_up: bool,
        }
        let st = St {
            id,
            events,
            live,
            live_open: true,
            head,
            caught_up: after.clamp(0, head) >= head,
        };
        futures::stream::unfold(st, |mut st| async move {
            loop {
                tokio::select! {
                    // The log first: the replay is never starved by a talkative agent.
                    biased;
                    event = st.events.next() => {
                        let event = event?;
                        if event.seq >= st.head {
                            st.caught_up = true;
                        }
                        return Some((FeedItem::Event(event), st));
                    }
                    piece = st.live.next(), if st.live_open => match piece {
                        Some(piece) if piece.thread == st.id => {
                            if st.caught_up {
                                return Some((FeedItem::Live(piece), st));
                            }
                        }
                        Some(_) => {}
                        None => st.live_open = false,
                    },
                }
            }
        })
        .boxed()
    }

    /// The log of `thread` after `after`, then what is appended: the body of
    /// [`event_stream`](Self::event_stream). `reader` is whom it is for, when that is a person who asked for the thread as
    /// one they may read: in a chat of a shared project (ADR 0139) it ends within [`RECHECK_ROW`] once they may not.
    fn events_after(
        self: &Arc<Self>,
        thread: &ThreadRecord,
        reader: Option<&UserId>,
        after: i64,
    ) -> BoxStream<'static, Event> {
        let id = thread.id;
        // A cursor beyond the end of the log names events that do not exist (a stale or forged
        // `Last-Event-ID`). Left as it is, the stream would stay silent until the log caught
        // up with it; clamped, the client gets every event that happens from now on.
        let after = after.clamp(0, thread.last_seq);
        // Subscribe before the first read so nothing between read and subscribe is lost.
        let wake = self.ports.wakeup().subscribe();
        struct St<P: Ports> {
            app: Arc<App<P>>,
            id: ThreadId,
            cursor: i64,
            buf: VecDeque<Event>,
            wake: BoxStream<'static, Topic>,
            wake_open: bool,
            /// Whether the thread's row is to be looked for the next time the log has nothing new:
            /// a delete (ADR 0043) ends the log, and a stream that follows a thread that is gone
            /// would wait for events that will never come.
            look_for_the_row: bool,
            /// When the row was last looked for, so that a stream that hears nothing (a wakeup
            /// that is down, a notification missed) still finds out within `RECHECK_ROW`.
            looked_at: Instant,
            /// The reader and the key of the project's threads, when somebody may stop being let in.
            seat: Option<(UserId, UserId)>,
            seated_at: Instant,
        }
        let seat = reader
            .filter(|_| ProjectThreads::is_key(&thread.owner))
            .map(|reader| (reader.clone(), thread.owner.clone()));
        let st = St {
            app: Arc::clone(self),
            id,
            cursor: after,
            buf: VecDeque::new(),
            wake,
            wake_open: true,
            look_for_the_row: false,
            looked_at: Instant::now(),
            seat,
            seated_at: Instant::now(),
        };
        futures::stream::unfold(st, |mut st| async move {
            loop {
                // before the next event, however fast they come
                if let Some((reader, owner)) = &st.seat
                    && st.seated_at.elapsed() >= RECHECK_ROW
                {
                    match st.app.still_reads(reader, owner).await {
                        Ok(true) => st.seated_at = Instant::now(),
                        Ok(false) => return None,
                        // nothing is shown to somebody who cannot be checked: the client comes back
                        Err(e) => {
                            tracing::warn!(error = %report(&e), "event stream could not check its reader; ending");
                            return None;
                        }
                    }
                }
                if let Some(event) = st.buf.pop_front() {
                    st.cursor = event.seq;
                    return Some((event, st));
                }
                match st
                    .app
                    .ports
                    .store()
                    .list_events(st.id, st.cursor, 500)
                    .await
                {
                    Ok(events) if !events.is_empty() => {
                        st.buf.extend(events);
                        continue;
                    }
                    Ok(_) => {}
                    Err(e) => {
                        tracing::warn!(error = %report(&e), "event stream read failed; retrying")
                    }
                }
                // Caught up. A thread that was deleted has no log left to follow: end the stream,
                // as a thread that never was would not have been opened. The client reconnects
                // and is told the thread is not found.
                if st.look_for_the_row || st.looked_at.elapsed() >= RECHECK_ROW {
                    st.look_for_the_row = false;
                    st.looked_at = Instant::now();
                    match st.app.ports.store().get_thread(None, st.id).await {
                        Ok(None) => return None,
                        Ok(Some(_)) => {}
                        Err(e) => {
                            tracing::warn!(error = %report(&e), "event stream could not look for its thread; retrying")
                        }
                    }
                }
                // Caught up and the process is going away: end the stream so the client
                // reconnects (with `Last-Event-ID`) to another replica and shutdown can drain.
                if st.app.is_shutting_down() {
                    return None;
                }
                let tick = tokio::time::sleep_until(Instant::now() + st.app.cfg.stream_poll);
                tokio::pin!(tick);
                loop {
                    tokio::select! {
                        topic = st.wake.next(), if st.wake_open => match topic {
                            Some(Topic::Thread(t)) if t == st.id => {
                                st.look_for_the_row = true;
                                break;
                            }
                            Some(Topic::Resync) => {
                                st.look_for_the_row = true;
                                break;
                            }
                            Some(
                                Topic::Thread(_)
                                | Topic::Outbox
                                | Topic::Inbox
                                | Topic::OwnTools(_),
                            ) => {}
                            None => st.wake_open = false,
                        },
                        () = &mut tick => break,
                    }
                }
            }
        })
        .boxed()
    }
}
