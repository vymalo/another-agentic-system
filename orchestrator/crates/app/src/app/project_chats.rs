//! The chats of a shared project (ADR 0139): who is let in, and how they are started, listed and erased. What waits and
//! whose turn it is are [`orch_core::Input::FromPerson`]'s and [`orch_core::Input::NextWaiting`]'s.
//!
//! **One door.** A chat belongs to a key of its project ([`ProjectThreads`]), so every check that asks whether a thread
//! is the caller's own refuses it. [`App::readable`] and [`App::writable`] are the only two that let a person in, and
//! they read the people of the project at every call. What a person may do in a chat beside reading and sending it is an
//! allow-list ([`may_submit`]): tools, comments, forks, links and changing a team stay refused.

use std::borrow::Cow;
use std::collections::BTreeSet;

use orch_core::{
    Actor, AgentId, CloudAgentId, Command, EventBody, EventDraft, Input, Job, Origin, Project,
    ProjectAgentKind, ProjectChat, ProjectChatWith, ProjectFate, ProjectId, ProjectPerson,
    ProjectPersonId, ProjectReaders, ProjectRefusal, ProjectRole, ProjectThreads, ThreadId,
    ThreadRecord, ThreadState, TransitionError, UserId, may_start_waiting, report,
};
use orch_ports::{
    Clock, IdGen, MainThread, NewEvent, NewThreadRecord, OutboxKind, OutboxPayload, PersonFiles,
    Ports, Principal, ProjectChange, ThreadListing, ThreadStore, Topic,
};

use super::project_agents::ProjectOpening;
use super::projects::SeenProject;
use super::{App, ApplyOutcome, LOG_PAGE};
use crate::{Access, AppError, Permission, Requester, Resource};

/// The chats of one answer when the caller does not say.
const PAGE: u32 = 20;
/// The most chats of one answer.
const MAX_PAGE: u32 = 100;
/// The threads [`App::settle_projects`] reads at once.
const SETTLED_AT_ONCE: u32 = 200;
/// How long after the next try a project is still shown as stopped: the pass that tries, and the agent's answer.
const SHOWN_AFTER_A_TRY: jiff::SignedDuration = jiff::SignedDuration::from_mins(2);

/// A person of a project at one of its chats.
#[derive(Debug, Clone)]
pub(crate) struct Seat {
    pub(crate) project: Project,
    pub(crate) me: ProjectPerson,
}

impl Seat {
    /// `input` as this person's, by the name the log and the readers know them by: their id in the project.
    pub(crate) fn sends(&self, mut input: Input, at: orch_core::Timestamp) -> Input {
        let me = UserId::new(&self.me.id.to_string());
        name_person(&mut input, &me);
        Input::FromPerson {
            person: self.me.id,
            at,
            held: self.project.paused().is_some(),
            manages: self.me.role.manages(),
            input: Box::new(input),
        }
    }
}

fn name_person(input: &mut Input, me: &UserId) {
    match input {
        Input::UserMessage { user, .. }
        | Input::StopAndSend { user, .. }
        | Input::UiAction { user, .. }
        | Input::Approval { user, .. }
        | Input::Cancel { user }
        | Input::Rename { user, .. }
        | Input::SetDescription { user, .. } => *user = me.clone(),
        Input::WithTerms { input, .. } | Input::Unattended { input, .. } => name_person(input, me),
        _ => {}
    }
}

/// What a person of a project may put into one of its chats.
pub(crate) fn may_submit(input: &Input) -> bool {
    if let Input::UserMessage { origin, .. } | Input::StopAndSend { origin, .. } = input
        && *origin == Origin::Schedule
    {
        return false;
    }
    matches!(
        input,
        Input::UserMessage { .. }
            | Input::StopAndSend { .. }
            | Input::UiAction { .. }
            | Input::Approval { .. }
            | Input::Cancel { .. }
            | Input::Rename { .. }
            | Input::SetDescription { .. }
    )
}

/// A chat of a project, as its people see it.
#[derive(Debug, Clone)]
pub struct ProjectThread {
    /// The thread.
    pub record: ThreadRecord,
    /// Who reads it.
    pub readers: ProjectReaders,
    /// Whom of the project's own agents and teams it is with. `None` for a normal chat.
    pub with: Option<ProjectChatWith>,
    /// Who started it.
    pub started_by: ProjectPersonId,
    /// How many messages wait for their turn.
    pub waiting: usize,
}

impl ProjectThread {
    /// `record` as a chat; `None` for a thread that is none, such as a helper session of one.
    fn of(record: ThreadRecord) -> Option<Self> {
        let threads = ProjectThreads::parse(&record.owner)?;
        let chat = record.job.project.as_ref()?;
        Some(ProjectThread {
            readers: threads.readers(),
            with: chat.with.clone(),
            started_by: chat.started_by,
            waiting: chat.waiting.len(),
            record,
        })
    }

    /// Whether the agent works.
    pub fn running(&self) -> bool {
        matches!(
            self.record.state,
            ThreadState::Queued | ThreadState::Working | ThreadState::Verifying
        )
    }
}

/// Whose words an agent of a shared project works on, for a server that keeps something of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRun {
    /// The project.
    pub project: ProjectId,
    /// The person who asked, in the project now.
    pub person: UserId,
}

/// One page of a project's chats, newest first.
#[derive(Debug, Clone, Default)]
pub struct ProjectThreadPage {
    /// The chats.
    pub items: Vec<ProjectThread>,
    /// What to give back for the next page. `None` on the last one.
    pub next_cursor: Option<String>,
}

/// Where the next page starts, in the shared chats and in the person's own: `<id or ->.<id or ->`.
fn read_cursor(cursor: &str) -> Result<[Option<ThreadId>; 2], AppError> {
    let one = |part: &str| match part {
        "-" => Ok(None),
        id => id
            .parse::<ThreadId>()
            .map(Some)
            .map_err(|_| AppError::Invalid("no such cursor".to_owned())),
    };
    let (shared, own) = cursor
        .split_once('.')
        .ok_or_else(|| AppError::Invalid("no such cursor".to_owned()))?;
    Ok([one(shared)?, one(own)?])
}

fn write_cursor(cursors: [Option<ThreadId>; 2]) -> String {
    let [shared, own] = cursors.map(|id| id.map_or_else(|| "-".to_owned(), |id| id.to_string()));
    format!("{shared}.{own}")
}

fn present(project: &Project, person: ProjectPersonId) -> Result<&ProjectPerson, AppError> {
    project
        .people
        .iter()
        .find(|p| p.id == person && p.left_at.is_none())
        .ok_or_else(|| ProjectRefusal::NotFound.into())
}

/// Whether the people of `project` may set its agents to work now.
fn takes_words(project: Option<&Project>) -> bool {
    project.is_some_and(|project| !project.closing && project.paused().is_none())
}

fn is_in(project: Option<&Project>, person: ProjectPersonId) -> bool {
    project.is_some_and(|project| present(project, person).is_ok())
}

/// Who sent something that waits in `chat` and is not in `project` any more.
fn gone_of(project: Option<&Project>, chat: &ProjectChat) -> Vec<ProjectPersonId> {
    let mut gone: Vec<ProjectPersonId> = chat
        .waiting
        .iter()
        .map(|message| message.person)
        .filter(|person| !is_in(project, *person))
        .collect();
    gone.dedup();
    gone
}

/// The title a chat of a project gets with `events`. It starts empty, so its first message's words are its title only now, as
/// they are any other thread's from the start. A person's line is not listed and has none.
pub(super) fn first_title(record: &ThreadRecord, events: &[NewEvent]) -> Option<String> {
    let chat = matches!(
        ProjectThreads::parse(&record.owner),
        Some(ProjectThreads::Everyone(_) | ProjectThreads::OnlyMe(..))
    );
    if !chat || !record.title.is_empty() {
        return None;
    }
    events.iter().find_map(|event| match &event.body {
        EventBody::UserMessage(said) => {
            Some(orch_core::starting_title(&said.text)).filter(|words| !words.is_empty())
        }
        _ => None,
    })
}

impl<P: Ports> App<P> {
    /// The seat of the caller at the threads `owner` names, read now. [`AppError::NotFound`] for everybody the project
    /// does not let in, an API key and a deployment without projects included.
    async fn seat(&self, access: &Access<'_>, owner: &UserId) -> Result<Seat, AppError> {
        if access.is_api_key() {
            return Err(AppError::NotFound);
        }
        self.seat_of(access.user(), owner).await
    }

    pub(super) async fn seat_of(&self, user: &UserId, owner: &UserId) -> Result<Seat, AppError> {
        let threads = ProjectThreads::parse(owner).ok_or(AppError::NotFound)?;
        let projects = self.cfg.projects.as_ref().ok_or(AppError::NotFound)?;
        let project = projects
            .find(threads.project())
            .await?
            .ok_or(AppError::NotFound)?;
        if project.closing {
            return Err(AppError::NotFound);
        }
        let me = project
            .person_of(user)
            .map_err(|_| AppError::NotFound)?
            .clone();
        if !threads.read_by(me.id) {
            return Err(AppError::NotFound);
        }
        Ok(Seat { project, me })
    }

    /// Whether `user` was the one reader of the threads `owner` names, and has left since: they still read them.
    async fn read_theirs_once(&self, user: &UserId, owner: &UserId) -> Result<bool, AppError> {
        let Some(ProjectThreads::OnlyMe(project, person)) = ProjectThreads::parse(owner) else {
            return Ok(false);
        };
        let Some(projects) = &self.cfg.projects else {
            return Ok(false);
        };
        Ok(projects.find(project).await?.is_some_and(|project| {
            project
                .people
                .iter()
                .any(|p| p.id == person && p.user.as_ref() == Some(user))
        }))
    }

    /// Whether `user`, who opened the stream of a chat under `owner`, still reads it now. Always for a thread that is no
    /// project's.
    pub(super) async fn still_reads(
        &self,
        user: &UserId,
        owner: &UserId,
    ) -> Result<bool, AppError> {
        if !ProjectThreads::is_key(owner) {
            return Ok(true);
        }
        match self.seat_of(user, owner).await {
            Ok(_) => Ok(true),
            Err(AppError::NotFound) => self.read_theirs_once(user, owner).await,
            Err(error) => Err(error),
        }
    }

    /// `thread` for reading: the caller's own, or a chat of a project they are in and may read. As
    /// [`for_reading`](Self::for_reading) for everybody else.
    pub(super) async fn readable(
        &self,
        access: &Access<'_>,
        permission: Permission,
        thread: ThreadRecord,
    ) -> Result<ThreadRecord, AppError> {
        if !ProjectThreads::is_key(&thread.owner) {
            return self.for_reading(access, permission, thread);
        }
        if !access.has(permission) {
            return Err(AppError::missing_permission(permission));
        }
        match self.seat(access, &thread.owner).await {
            Ok(_) => Ok(thread),
            Err(AppError::NotFound)
                if !access.is_api_key()
                    && self.read_theirs_once(access.user(), &thread.owner).await? =>
            {
                Ok(thread)
            }
            Err(refused) => Err(refused),
        }
    }

    /// The thread `id` for sending to it, with the caller's seat when it is a chat of a project. The caller holds what they
    /// may do there to [`may_submit`]. A helper session of a chat takes nothing from a person.
    pub(super) async fn writable(
        &self,
        access: &Access<'_>,
        id: ThreadId,
    ) -> Result<(ThreadRecord, Option<Seat>), AppError> {
        if !access.has(Permission::ThreadWrite) {
            return Err(AppError::missing_permission(Permission::ThreadWrite));
        }
        let thread = self
            .ports
            .store()
            .get_thread(None, id)
            .await?
            .ok_or(AppError::NotFound)?;
        if !ProjectThreads::is_key(&thread.owner) {
            return Ok((self.for_writing(access, thread)?, None));
        }
        let seat = self.seat(access, &thread.owner).await?;
        if thread.job.project.is_none() {
            return Err(AppError::NotFound);
        }
        // others read what is written here, so a blocked person changes nothing of it, a title included
        self.check_block_of(access).await?;
        Ok((thread, Some(seat)))
    }

    /// `input` as it goes to the core: a person's own, or one of a person of a project at their seat.
    pub(super) fn sent_by(&self, seat: Option<&Seat>, input: Input) -> Input {
        match seat {
            Some(seat) => seat.sends(input, self.ports.clock().now()),
            None => input,
        }
    }

    /// Whose files a person's upload to `thread` joins: their own, or the chat's when it is a project's, so that every
    /// reader of the chat opens them.
    pub(crate) async fn files_of(
        &self,
        access: &Access<'_>,
        thread: ThreadId,
        write: bool,
    ) -> Result<UserId, AppError> {
        match self.ports.store().get_thread(None, thread).await? {
            Some(record) if ProjectThreads::is_key(&record.owner) => {
                let owner = record.owner.clone();
                if write {
                    self.seat(access, &owner).await?;
                    self.check_block_of(access).await?;
                } else {
                    self.readable(access, Permission::ThreadRead, record)
                        .await?;
                }
                Ok(owner)
            }
            _ => Ok(access.user().clone()),
        }
    }

    /// Whether `who` may answer what the agent asks in `thread`: in a chat of a project the person who asked it, and nobody
    /// else (ADR 0139). In their own thread everybody may.
    pub(crate) async fn may_answer(
        &self,
        who: &impl Requester,
        thread: ThreadId,
    ) -> Result<(), AppError> {
        if !self.has_projects() {
            return Ok(());
        }
        let (record, seat) = self.writable(&self.access(who), thread).await?;
        let asker = record.job.project.as_ref().map(|chat| chat.asker);
        match seat {
            Some(seat) if asker != Some(seat.me.id) => Err(ProjectRefusal::Forbidden.into()),
            _ => Ok(()),
        }
    }

    /// The team thread `id` for the caller's answer to a hand-off or a checkpoint, and the name the log knows them by: its
    /// owner, or in a chat of a project the person who asked. `goes_on`: the answer starts an agent's work, which a paused
    /// project does not.
    pub(super) async fn answerable(
        &self,
        who: &impl Requester,
        id: ThreadId,
        goes_on: bool,
    ) -> Result<(ThreadRecord, UserId), AppError> {
        let access = self.access(who);
        let (record, seat) = self.writable(&access, id).await?;
        let Some(seat) = seat else {
            // `for_writing` is the owner's scope; this says it again where the rule is stated.
            if &record.owner != who.user() {
                return Err(AppError::NotFound);
            }
            return Ok((record, who.user().clone()));
        };
        let asker = record.job.project.as_ref().map(|chat| chat.asker);
        if asker != Some(seat.me.id) {
            return Err(TransitionError::NotTheAsker.into());
        }
        if goes_on && seat.project.paused().is_some() {
            return Err(TransitionError::ProjectPaused.into());
        }
        Ok((record, UserId::new(&seat.me.id.to_string())))
    }

    /// What starts the next waiting message of `thread`, when one could start now: who is gone and whether the project is
    /// paused, as they are now. A project that is gone starts nothing.
    ///
    /// Nothing starts either while words of the last asker are still on their way to the agent (a follow-up the agent could
    /// not take into the task that just ended): they are that person's next job, and must not run as somebody else's.
    /// [`settle_project_thread`](Self::settle_project_thread) asks again once they are out of the way.
    pub(super) async fn next_waiting(
        &self,
        thread: ThreadId,
        owner: &UserId,
        snapshot: &orch_core::Snapshot,
    ) -> Result<Option<Input>, AppError> {
        if !may_start_waiting(snapshot) {
            return Ok(None);
        }
        let (Some(threads), Some(projects), Some(chat)) = (
            ProjectThreads::parse(owner),
            self.cfg.projects.as_ref(),
            snapshot.job.project.as_ref(),
        ) else {
            return Ok(None);
        };
        let project = projects.find(threads.project()).await?;
        let held = !takes_words(project.as_ref())
            || (snapshot.state.is_terminal() && self.has_unsent_words(thread).await?);
        Ok(Some(Input::NextWaiting {
            gone: gone_of(project.as_ref(), chat),
            now: self.ports.clock().now(),
            held,
        }))
    }

    /// `input` for the thread as it is in `record`: a message of somebody else waits while words of the last asker are still
    /// on their way, as in [`next_waiting`](Self::next_waiting).
    pub(super) async fn behind_unsent_words<'i>(
        &self,
        record: &ThreadRecord,
        mut input: Cow<'i, Input>,
    ) -> Result<Cow<'i, Input>, AppError> {
        if let Input::FromPerson {
            person,
            held: false,
            ..
        } = &*input
            && record.state.is_terminal()
            && record
                .job
                .project
                .as_ref()
                .is_some_and(|chat| chat.asker != *person)
            && self.has_unsent_words(record.id).await?
            && let Input::FromPerson { held, .. } = input.to_mut()
        {
            *held = true;
        }
        Ok(input)
    }

    /// Whether a message or an answer of a person of `thread` has not reached the agent and is not given up.
    async fn has_unsent_words(&self, thread: ThreadId) -> Result<bool, AppError> {
        let open = self.ports.store().list_open_outbox(thread).await?;
        Ok(open.iter().any(|row| {
            row.sent_at.is_none()
                && matches!(
                    row.payload,
                    OutboxPayload::Delegate { .. }
                        | OutboxPayload::Steer { .. }
                        | OutboxPayload::Action { .. }
                        | OutboxPayload::Approval { .. }
                )
        }))
    }

    /// Goes through every thread of a project that works, is blocked or has messages that wait, and does what nobody else
    /// may be there to do: see [`settle_project_thread`](Self::settle_project_thread). Safe to run anywhere, any number of
    /// times.
    ///
    /// # Errors
    /// The store's failures; what one thread fails with is logged and does not stop the others.
    pub async fn settle_projects(&self) -> Result<(), AppError> {
        if self.cfg.projects.is_none() {
            return Ok(());
        }
        let mut after = None;
        loop {
            let store = self.ports.store();
            let page = store
                .unsettled_project_threads(after, SETTLED_AT_ONCE)
                .await?;
            for id in &page {
                match self.settle_project_thread(*id).await {
                    Ok(()) | Err(AppError::NotFound) => {}
                    Err(error) => {
                        tracing::warn!(thread = %id, error = %report(&error), "a chat of a shared project could not be settled; the next pass tries again");
                    }
                }
            }
            match page.last() {
                Some(last) if page.len() == SETTLED_AT_ONCE as usize => after = Some(*last),
                _ => return Ok(()),
            }
        }
    }

    /// Brings `id` in line with its project as it is now: a run whose asker is out of it is stopped, what waited too long and
    /// what gone people sent is dropped, the next message that waits starts, and a thread of a project that is gone goes too.
    /// Nothing for a thread that is no project's.
    pub(crate) async fn settle_project_thread(&self, id: ThreadId) -> Result<(), AppError> {
        let Some(projects) = &self.cfg.projects else {
            return Ok(());
        };
        let Some(thread) = self.ports.store().get_thread(None, id).await? else {
            return Ok(());
        };
        let Some(threads) = ProjectThreads::parse(&thread.owner) else {
            return Ok(());
        };
        let project = projects.find(threads.project()).await?;
        let Some(chat) = &thread.job.project else {
            return Ok(());
        };
        let closed = project.as_ref().is_none_or(|project| project.closing);
        if thread.state.is_terminal() {
            if project.is_none() {
                self.erase_threads_of(&thread.owner).await?;
                return Ok(());
            }
        } else if closed
            || !is_in(project.as_ref(), chat.asker)
            || !self.is_with_its_own(&thread).await?
        {
            self.stop_asker(&thread, chat.asker).await?;
        }
        let gone = gone_of(project.as_ref(), chat);
        let now = self.ports.clock().now();
        if !gone.is_empty() || chat.waiting.iter().any(|message| message.is_expired(now)) {
            // drops them; the same commit starts what may start
            self.turn_in(id, gone, true).await?;
        } else if may_start_waiting(&thread.snapshot())
            && takes_words(project.as_ref())
            && !(thread.state.is_terminal() && self.has_unsent_words(id).await?)
        {
            self.turn_in(id, Vec::new(), true).await?;
        } else if chat.makes_way(now) {
            self.stop_asker(&thread, chat.asker).await?;
        } else if chat.stopped.as_ref().is_some_and(|run| run.is_due(now))
            && takes_words(project.as_ref())
            && self.ports.store().list_open_outbox(id).await?.is_empty()
        {
            self.apply(id, Input::GoOn { now, anew: false }, None, None, None)
                .await?;
        }
        Ok(())
    }

    /// Shows the people of the project of `thread` that a limit stopped it, until a little after the next try: what is not
    /// refused again by then stands in nobody's way. A failure is logged, for this changes nothing but what is shown.
    pub(crate) async fn show_stopped(&self, thread: &ThreadRecord) {
        let (Some(projects), Some(threads)) =
            (&self.cfg.projects, ProjectThreads::parse(&thread.owner))
        else {
            return;
        };
        let Some(run) = thread.job.project.as_ref().and_then(|c| c.stopped.as_ref()) else {
            return;
        };
        let why = run.why;
        let until = self.ports.clock().now() + run.wait() + SHOWN_AFTER_A_TRY;
        let change: ProjectChange = Box::new(move |project| {
            project.stand_still(why, until);
            Ok(ProjectFate::Keep)
        });
        if let Err(error) = projects.change(threads.project(), change).await {
            tracing::warn!(thread = %thread.id, error = %report(&error), "what stopped a shared project could not be kept");
        }
    }

    /// Asks the agent of `thread` to stop what `asker` asked, unless it is asked already.
    async fn stop_asker(
        &self,
        thread: &ThreadRecord,
        asker: ProjectPersonId,
    ) -> Result<(), AppError> {
        let open = self.ports.store().list_open_outbox(thread.id).await?;
        if open.iter().any(|row| row.kind == OutboxKind::Cancel) {
            return Ok(());
        }
        let cancel = Input::Cancel {
            user: UserId::new(&asker.to_string()),
        };
        self.apply(thread.id, cancel, None, None, None).await?;
        Ok(())
    }

    /// Whether what the person who asked in `thread` sent may still go to the agent: they are in the project now. Always for a
    /// thread that is no project's.
    pub(crate) async fn asker_is_in(&self, thread: &ThreadRecord) -> Result<bool, AppError> {
        if !ProjectThreads::is_key(&thread.owner) {
            return Ok(true);
        }
        let (Some(threads), Some(projects)) = (
            ProjectThreads::parse(&thread.owner),
            self.cfg.projects.as_ref(),
        ) else {
            return Ok(false);
        };
        let Some(project) = projects
            .find(threads.project())
            .await?
            .filter(|project| !project.closing)
        else {
            return Ok(false);
        };
        // a helper session has no asker of its own: it lives as long as the chat that started it
        Ok(thread
            .job
            .project
            .as_ref()
            .is_none_or(|chat| present(&project, chat.asker).is_ok()))
    }

    /// Whose account a run in `thread` counts as: the thread's owner, or in a chat of a project the person who asked. The key
    /// of the chat when nobody is known behind it any more.
    pub(crate) async fn run_by(&self, thread: &ThreadRecord) -> Result<UserId, AppError> {
        let (Some(threads), Some(projects), Some(chat)) = (
            ProjectThreads::parse(&thread.owner),
            self.cfg.projects.as_ref(),
            thread.job.project.as_ref(),
        ) else {
            return Ok(thread.owner.clone());
        };
        let project = projects.find(threads.project()).await?;
        Ok(project
            .and_then(|project| {
                project
                    .people
                    .into_iter()
                    .find(|p| p.id == chat.asker)
                    .and_then(|p| p.user)
            })
            .unwrap_or_else(|| thread.owner.clone()))
    }

    /// For whom an agent works in `thread`, a chat of a shared project or a helper session of one, as the project is now.
    /// `None` when that is nobody who may read what the project keeps: the person who asked has left, the project closes, or
    /// `thread` is a person's line or no project's.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn project_run(&self, thread: &ThreadRecord) -> Result<Option<ProjectRun>, AppError> {
        let (Some(threads), Some(projects)) = (
            ProjectThreads::parse(&thread.owner),
            self.cfg.projects.as_ref(),
        ) else {
            return Ok(None);
        };
        if matches!(threads, ProjectThreads::Line(..)) {
            return Ok(None);
        }
        let Some(asker) = self.asker_of(thread).await? else {
            return Ok(None);
        };
        let project = projects.find(threads.project()).await?;
        Ok(project
            .filter(|project| !project.closing)
            .and_then(|project| {
                let person = present(&project, asker).ok()?.user.clone()?;
                Some(ProjectRun {
                    project: project.id,
                    person,
                })
            }))
    }

    /// Who asked in the chat `thread`, or in the chat a helper session of it came from.
    async fn asker_of(&self, thread: &ThreadRecord) -> Result<Option<ProjectPersonId>, AppError> {
        let mut seen = BTreeSet::from([thread.id]);
        let mut next = Cow::Borrowed(thread);
        loop {
            if let Some(chat) = &next.job.project {
                return Ok(Some(chat.asker));
            }
            let Some(of) = &next.child_of else {
                return Ok(None);
            };
            // The parent is one of the same project's, or it says nothing about this one.
            let parent = self.ports.store().get_thread(None, of.thread).await?;
            match parent.filter(|p| p.owner == thread.owner && seen.insert(p.id)) {
                Some(parent) => next = Cow::Owned(parent),
                None => return Ok(None),
            }
        }
    }

    /// Whether the deployment has shared projects.
    pub(crate) fn has_projects(&self) -> bool {
        self.cfg.projects.is_some()
    }

    /// The chats of `project` that `person` reads, newest first: the shared ones and their own. Their line is none of them.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`] for a person who is not in it any more, [`AppError::Invalid`] for a cursor that is none.
    pub(crate) async fn project_threads_of(
        &self,
        project: &Project,
        person: ProjectPersonId,
        readers: Option<ProjectReaders>,
        limit: u32,
        cursor: Option<&str>,
    ) -> Result<ProjectThreadPage, AppError> {
        let person = present(project, person)?.id;
        let limit = limit.clamp(1, MAX_PAGE);
        let mut cursors = cursor.map(read_cursor).transpose()?.unwrap_or_default();
        let kinds = [ProjectReaders::Everyone, ProjectReaders::OnlyMe];
        let mut found: Vec<(usize, ThreadRecord)> = Vec::new();
        for (index, kind) in kinds.into_iter().enumerate() {
            if readers.is_some_and(|only| only != kind) {
                continue;
            }
            let owner = ProjectThreads::of(project.id, person, kind).owner();
            let listing = ThreadListing::recent(cursors[index], limit + 1, false);
            let page = self.ports.store().list_threads(&owner, listing).await?;
            found.extend(page.into_iter().map(|thread| (index, thread)));
        }
        found.sort_by_key(|(_, thread)| std::cmp::Reverse(thread.id));
        let more = found.len() > limit as usize;
        found.truncate(limit as usize);
        for (index, thread) in &found {
            cursors[*index] = Some(thread.id);
        }
        Ok(ProjectThreadPage {
            items: found
                .into_iter()
                .filter_map(|(_, thread)| ProjectThread::of(thread))
                .collect(),
            next_cursor: more.then(|| write_cursor(cursors)),
        })
    }

    /// The chat `id` of `project`, when `person` reads it; `None` for a chat they cannot read and for one that is not there.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`] for a person who is not in the project any more, and the store's failures.
    pub(crate) async fn project_thread_of(
        &self,
        project: &Project,
        person: ProjectPersonId,
        id: ThreadId,
    ) -> Result<Option<ProjectThread>, AppError> {
        let person = present(project, person)?.id;
        let Some(record) = self.ports.store().get_thread(None, id).await? else {
            return Ok(None);
        };
        let theirs = ProjectThreads::parse(&record.owner).is_some_and(|threads| {
            threads.project() == project.id
                && threads.read_by(person)
                && !matches!(threads, ProjectThreads::Line(..))
        });
        Ok(if theirs {
            ProjectThread::of(record)
        } else {
            None
        })
    }

    /// `listProjectThreads`.
    ///
    /// # Errors
    /// Those of [`App::get_project`] and [`AppError::Invalid`] for a cursor that is none.
    pub async fn project_threads(
        &self,
        who: &Principal,
        id: &str,
        readers: Option<ProjectReaders>,
        limit: Option<u32>,
        cursor: Option<&str>,
    ) -> Result<ProjectThreadPage, AppError> {
        let SeenProject { project, me, .. } = self.get_project(who, id).await?;
        self.project_threads_of(&project, me.id, readers, limit.unwrap_or(PAGE), cursor)
            .await
    }

    /// `getProjectAccess`: what the caller is to the project, and who reads the chat `thread` when one is named.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`] for a chat of another project and one the caller cannot read too, and those of
    /// [`App::get_project`].
    pub async fn project_access(
        &self,
        who: &Principal,
        id: &str,
        thread: Option<&str>,
    ) -> Result<(SeenProject, Option<ProjectReaders>), AppError> {
        let seen = self.get_project(who, id).await?;
        let Some(thread) = thread else {
            return Ok((seen, None));
        };
        let thread = thread
            .parse::<ThreadId>()
            .map_err(|_| ProjectRefusal::NotFound)?;
        let chat = self
            .project_thread_of(&seen.project, seen.me.id, thread)
            .await?
            .ok_or(ProjectRefusal::NotFound)?;
        Ok((seen, Some(chat.readers)))
    }

    /// `createProjectThread`: an empty chat with `with`, an agent or a team of the project's own, or with the agent a job
    /// starts on when nobody is named. The first message is the app's to send.
    ///
    /// # Errors
    /// [`ProjectRefusal::Invalid`] for a title that cannot be used, and those of [`App::list_projects`],
    /// `opening_with` and [`open_project_thread`](Self::open_project_thread).
    pub async fn create_project_thread(
        &self,
        who: &Principal,
        id: &str,
        readers: ProjectReaders,
        title: Option<&str>,
        with: Option<(ProjectAgentKind, &str)>,
    ) -> Result<ProjectThread, AppError> {
        self.projects_for_change(who).await?;
        let SeenProject { project, me, .. } = self.get_project(who, id).await?;
        let title = title
            .map(orch_core::check_title)
            .transpose()
            .map_err(|_| ProjectRefusal::Invalid("title"))?;
        let opening = match with {
            Some((kind, named)) => self.opening_with(who, &project, kind, named).await?,
            None => {
                let agent = self.default_agent(who).await.ok_or(AppError::NotFound)?;
                ProjectOpening::with_nobody_named(agent)
            }
        };
        let threads = ProjectThreads::of(project.id, me.id, readers);
        self.open_titled(who, threads, me.id, opening, title).await
    }

    /// [`open_project_chat`](Self::open_project_chat) under `title`.
    pub(super) async fn open_titled(
        &self,
        who: &Principal,
        threads: ProjectThreads,
        person: ProjectPersonId,
        opening: ProjectOpening,
        title: Option<String>,
    ) -> Result<ProjectThread, AppError> {
        let mut record = self
            .open_project_chat(who, threads, person, opening)
            .await?;
        if let Some(title) = title {
            // the person's word, which nothing replaces: logged as a rename is
            let rename = Input::Rename {
                user: UserId::new(&person.to_string()),
                title,
            };
            if let ApplyOutcome::Applied { thread, .. } =
                self.apply(record.id, rename, None, None, None).await?
            {
                record = thread;
            }
        }
        ProjectThread::of(record)
            .ok_or_else(|| AppError::internal("a chat of a project was made without its people"))
    }

    /// Makes an empty thread of a project, `done`, so that the first message is its next job: a chat, or a person's line. The
    /// caller has checked that `person` is `who`, in the project now. Nothing of `who` is on it: no tool server of theirs, no
    /// linked account, no agent of their own.
    pub(crate) async fn open_project_thread(
        &self,
        who: &Principal,
        threads: ProjectThreads,
        person: ProjectPersonId,
        agent: &AgentId,
    ) -> Result<ThreadRecord, AppError> {
        let opening = ProjectOpening::with_nobody_named(agent.clone());
        self.open_project_chat(who, threads, person, opening).await
    }

    /// [`open_project_thread`](Self::open_project_thread) with whom a person named, checked by the caller as `opening_with`
    /// does. A team is in the first commit, so that no message ever finds a chat of one agent.
    async fn open_project_chat(
        &self,
        who: &Principal,
        threads: ProjectThreads,
        person: ProjectPersonId,
        opening: ProjectOpening,
    ) -> Result<ThreadRecord, AppError> {
        self.check_opening(&opening)?;
        let ProjectOpening {
            mut target,
            team,
            with,
            copied,
        } = opening;
        let access = self.access(who);
        access
            .check(Permission::ThreadWrite, &Resource::Anything)
            .map_err(|_| AppError::missing_permission(Permission::ThreadWrite))?;
        let agent = self.agents.canonical(&target.agent_id);
        target.agent_id = agent.clone();
        if CloudAgentId::parse(agent.as_str()).is_err() {
            self.validate_target(&access, &target).await?;
        } else if self.resolve_agent(&agent).await?.is_none() {
            // its maker's, and lent: the registry alone says whether it is there
            return Err(ProjectRefusal::AgentNotFound.into());
        }
        self.check_signup(&access, who).await?;
        let owner = threads.owner();
        self.check_thread_limit(&access, &owner).await?;
        self.check_own_agent_proof(&access, who, &agent).await?;
        // an agent each person has their own of: the project has its own too
        let route = self.ensure_own_agent(&owner, &agent).await?;
        let started = self
            .check_sandbox(&access, who, &agent, route.as_ref())
            .await?;
        let now = self.ports.clock().now();
        let mut job = Job::with_gate(self.resolve_gate(&agent, None)?);
        job.route = route;
        started.keep_on(&mut job);
        job.thread_edge_client = who.edge_client.clone();
        // the words of several people: an agent is never told that one of them speaks
        job.outside_words = true;
        let mut chat = ProjectChat::new(person);
        chat.with = with;
        job.project = Some(Box::new(chat));
        let id = ThreadId(self.ports.ids().new_id());
        // the files first: the log is what names them
        if let Some(copied) = &copied {
            self.copy_files_into_project(copied, &owner, id).await?;
        }
        let formed = team.map(|formed| EventDraft {
            actor: Actor::system(),
            body: EventBody::TeamFormed(formed),
        });
        let began = formed
            .into_iter()
            .chain(copied.into_iter().flat_map(|copied| copied.log))
            .map(Command::Append)
            .collect();
        let commit = self.build_commit(
            &target,
            ThreadState::Done,
            Some(job),
            began,
            None,
            None,
            now,
        );
        let line = matches!(threads, ProjectThreads::Line(..));
        let new = NewThreadRecord {
            id,
            owner,
            title: String::new(),
            description: None,
            target,
            context_id: None,
            rail_parent: None,
            child_of: None,
            temporary: false,
            main: line,
            hook: None,
            now,
        };
        let (thread, events) = if line {
            // two of their devices at once open the same one
            match self.ports.store().open_main_thread(new, commit).await? {
                MainThread::Created { thread, events } => (thread, events),
                MainThread::Existing(thread) => return Ok(thread),
            }
        } else {
            self.ports.store().create_thread(new, commit).await?
        };
        self.count_clients(Some(who.edge_client.as_ref().and_then(|c| c.kind)), &events);
        self.notify(Topic::Thread(id)).await;
        Ok(thread)
    }

    /// Every key the threads of `project` are kept under, those of the people who left included.
    fn thread_owners(project: &Project) -> Vec<UserId> {
        let mut owners = vec![ProjectThreads::Everyone(project.id).owner()];
        for person in &project.people {
            owners.extend(Self::own_keys(project.id, person.id));
        }
        owners
    }

    /// Stops what `person` asked in the chats of `project` and drops what they had waiting, once they are out of it. The
    /// dispatcher asks again before it sends what this did not see.
    pub(super) async fn sweep_project_person(
        &self,
        project: &Project,
        person: ProjectPersonId,
    ) -> Result<(), AppError> {
        for owner in Self::thread_owners(project) {
            for thread in self.all_threads(&owner).await? {
                let Some(chat) = &thread.job.project else {
                    continue;
                };
                if chat.asker == person && !thread.state.is_terminal() {
                    self.stop_asker(&thread, person).await?;
                }
                if chat.waiting.iter().any(|m| m.person == person) {
                    self.turn_in(thread.id, vec![person], true).await?;
                }
            }
        }
        Ok(())
    }

    /// Stops what an agent or a team that `project` does not have any more works on. What this does not reach is the next
    /// pass's to stop ([`settle_projects`](Self::settle_projects)), and the dispatcher sends nothing more to it meanwhile.
    pub(super) async fn stop_what_is_not_lent(&self, project: &Project) {
        let stop = async {
            for owner in Self::thread_owners(project) {
                for thread in self.all_threads(&owner).await? {
                    if !thread.state.is_terminal() && !self.is_with_its_own(&thread).await? {
                        self.settle_project_thread(thread.id).await?;
                    }
                }
            }
            Ok::<(), AppError>(())
        };
        if let Err(error) = stop.await {
            tracing::warn!(project = %project.id, error = %report(&error), "the runs of an agent that is out of a shared project could not all be stopped; the next pass tries again");
        }
    }

    /// Stops what `user` asked in every project they are in, as [`sweep_project_person`](Self::sweep_project_person) does.
    pub(super) async fn sweep_projects_of(&self, user: &UserId) -> Result<(), AppError> {
        let Some(projects) = &self.cfg.projects else {
            return Ok(());
        };
        for project in projects.of_person(user).await? {
            let me = project.person_of(user).map(|me| me.id);
            if let Ok(me) = me {
                self.sweep_project_person(&project, me).await?;
            }
        }
        Ok(())
    }

    /// Starts what waits in the chats of `project`, and goes on with what a limit stopped, once it is not paused any more. What it could not reach starts with the
    /// next message of its chat.
    pub(crate) async fn wake_project(&self, id: ProjectId) -> Result<(), AppError> {
        let Some(projects) = &self.cfg.projects else {
            return Ok(());
        };
        let Some(project) = projects.find(id).await?.filter(|p| p.paused().is_none()) else {
            return Ok(());
        };
        for owner in Self::thread_owners(&project) {
            for thread in self.all_threads(&owner).await? {
                if may_start_waiting(&thread.snapshot()) {
                    // whoever is gone is found as the commit is made
                    self.turn_in(thread.id, Vec::new(), true).await?;
                } else if thread
                    .job
                    .project
                    .is_some_and(|chat| chat.stopped.is_some())
                {
                    let now = self.ports.clock().now();
                    self.apply(thread.id, Input::GoOn { now, anew: true }, None, None, None)
                        .await?;
                }
            }
        }
        Ok(())
    }

    /// Drops what `gone` sent in `thread`; the commit itself starts what may start.
    async fn turn_in(
        &self,
        thread: ThreadId,
        gone: Vec<ProjectPersonId>,
        held: bool,
    ) -> Result<ApplyOutcome, AppError> {
        let next = Input::NextWaiting {
            gone,
            now: self.ports.clock().now(),
            held,
        };
        self.apply(thread, next, None, None, None).await
    }

    /// The keys of the threads of `project` that an erase of `user`'s account deletes: all of an owner's, and what only they
    /// read of anybody else.
    fn erased_with(project: &Project, user: &UserId) -> Vec<UserId> {
        let me = project
            .people
            .iter()
            .find(|p| p.user.as_ref() == Some(user));
        match me {
            Some(me) if me.left_at.is_none() && me.role == ProjectRole::Owner => {
                Self::thread_owners(project)
            }
            Some(me) => Self::own_keys(project.id, me.id).to_vec(),
            None => Vec::new(),
        }
    }

    fn own_keys(project: ProjectId, person: ProjectPersonId) -> [UserId; 2] {
        [
            ProjectThreads::OnlyMe(project, person).owner(),
            ProjectThreads::Line(project, person).owner(),
        ]
    }

    /// How many threads an erase of `user`'s account cannot delete in `project` now.
    pub(super) async fn working_of(
        &self,
        project: &Project,
        user: &UserId,
    ) -> Result<usize, AppError> {
        let mut working = 0;
        for owner in Self::erased_with(project, user) {
            working += self.working_threads(&owner).await?;
        }
        let me = project
            .people
            .iter()
            .find(|p| p.user.as_ref() == Some(user));
        if let Some(me) = me {
            let shared = ProjectThreads::Everyone(project.id).owner();
            for thread in self.all_threads(&shared).await? {
                working += usize::from(self.works_for(&thread, me.id).await?);
            }
        }
        Ok(working)
    }

    /// Erases what only `person`, who is out of `project`, reads, and the words of what they wrote where everyone does. The
    /// caller has swept their runs and what they had waiting.
    pub(super) async fn erase_words_of(
        &self,
        project: &Project,
        person: ProjectPersonId,
    ) -> Result<(), AppError> {
        for owner in Self::own_keys(project.id, person) {
            self.erase_threads_of(&owner).await?;
        }
        let shared = ProjectThreads::Everyone(project.id).owner();
        let threads = self.all_threads(&shared).await?;
        for thread in &threads {
            // a run of theirs that has not ended yet would write their words again, and holds them meanwhile
            if self.works_for(thread, person).await? {
                return Err(ProjectRefusal::Busy.into());
            }
        }
        for thread in threads {
            self.redact_words(&shared, thread.id, person).await?;
        }
        Ok(())
    }

    /// Whether the agent of `thread` works on what `person` asked, or has something of theirs still to get.
    async fn works_for(
        &self,
        thread: &ThreadRecord,
        person: ProjectPersonId,
    ) -> Result<bool, AppError> {
        let asks = thread
            .job
            .project
            .as_ref()
            .is_some_and(|chat| chat.asker == person);
        Ok(asks && (!thread.state.is_terminal() || self.has_unsent_words(thread.id).await?))
    }

    /// Takes what `person` wrote out of the log of `thread`, out of what was sent to its agent and out of its job, with the
    /// files no other person's message names.
    async fn redact_words(
        &self,
        owner: &UserId,
        thread: ThreadId,
        person: ProjectPersonId,
    ) -> Result<(), AppError> {
        let name = person.to_string();
        let store = self.ports.store();
        let mut theirs = BTreeSet::new();
        let mut others = BTreeSet::new();
        let mut bare = Vec::new();
        // whether the title is their words; `None` while there is no title
        let mut titled = None;
        let mut after = 0;
        loop {
            let page = store.list_events(thread, after, LOG_PAGE).await?;
            let Some(last) = page.last() else { break };
            after = last.seq;
            for event in &page {
                let mine = event.actor.name == name;
                let files = if mine { &mut theirs } else { &mut others };
                match &event.body {
                    EventBody::ThreadTitled(new) => {
                        let theirs = mine && new.source == orch_core::TitledBy::User;
                        titled = (!new.title.is_empty()).then_some(theirs);
                    }
                    EventBody::UserMessage(said) => {
                        if titled.is_none() && !orch_core::starting_title(&said.text).is_empty() {
                            titled = Some(mine);
                        }
                        let named = said.parts.iter().filter_map(|part| part.file_sha256());
                        files.extend(named.map(str::to_owned));
                    }
                    EventBody::ThreadImported(said) => {
                        files.extend(said.file_hashes().map(str::to_owned));
                    }
                    _ => {}
                }
                if mine && let Some(body) = event.body.without_words() {
                    bare.push((event.seq, body));
                }
            }
        }
        // The files first: the log is what names them, so a store that fails here is asked again.
        for sha256 in theirs.difference(&others) {
            let key = super::person_files::key_of(owner, thread, sha256)?;
            match self.ports.files().delete(&key).await {
                Ok(()) | Err(orch_ports::ArtifactError::NotConfigured) => {}
                Err(error) => return Err(super::person_files::port_error(error)),
            }
        }
        for some in bare.chunks(LOG_PAGE as usize) {
            store.redact_events(thread, some).await?;
        }
        if bare.is_empty() {
            return Ok(());
        }
        // last, so that no reading of the log from before it passes for one of now
        self.apply(
            thread,
            Input::WordsErased {
                person,
                title: titled == Some(true),
            },
            None,
            None,
            None,
        )
        .await?;
        Ok(())
    }

    /// Erases every thread under `owner` with its files; how many there were.
    async fn erase_threads_of(&self, owner: &UserId) -> Result<u64, AppError> {
        let erased = match self.erase_all_threads(owner).await {
            Ok((threads, _)) => threads,
            Err(AppError::Account(super::AccountRefusal::Busy { .. })) => {
                return Err(ProjectRefusal::Busy.into());
            }
            Err(error) => return Err(error),
        };
        self.erase_account_files(owner).await?;
        self.ports.store().forget_purge_owner(owner).await?;
        Ok(erased)
    }

    /// How many threads of `project` cannot be deleted now.
    pub(super) async fn working_in(&self, project: &Project) -> Result<usize, AppError> {
        let mut working = 0;
        for owner in Self::thread_owners(project) {
            working += self.working_threads(&owner).await?;
        }
        Ok(working)
    }

    /// Erases every thread of `project`, which is closing: nobody is let into its chats, so none starts. Asks the agents that
    /// still work to stop.
    ///
    /// # Errors
    /// [`ProjectRefusal::Busy`] while a chat of it works; nothing is erased then, and the caller asks again.
    pub(super) async fn erase_project_threads(&self, project: &Project) -> Result<u64, AppError> {
        if self.working_in(project).await? > 0 {
            for owner in Self::thread_owners(project) {
                for thread in self.all_threads(&owner).await? {
                    self.settle_project_thread(thread.id).await?;
                }
            }
            return Err(ProjectRefusal::Busy.into());
        }
        let mut erased = 0;
        for owner in Self::thread_owners(project) {
            erased += self.erase_threads_of(&owner).await?;
        }
        Ok(erased)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_is_read_back_as_written_and_nothing_else_is_one() {
        let id = ThreadId(uuid::Uuid::from_u128(7));
        for cursors in [[None, None], [Some(id), None], [None, Some(id)]] {
            assert_eq!(read_cursor(&write_cursor(cursors)).unwrap(), cursors);
        }
        for bad in ["", "-", "x.-", "-.x", "-.-.-"] {
            assert!(read_cursor(bad).is_err(), "{bad}");
        }
    }
}
