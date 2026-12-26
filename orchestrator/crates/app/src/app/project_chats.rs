//! The chats of a shared project (ADR 0139): who is let in, and how they are started, listed and erased. What waits and
//! whose turn it is are [`orch_core::Input::FromPerson`]'s and [`orch_core::Input::NextWaiting`]'s.
//!
//! **One door.** A chat belongs to a key of its project ([`ProjectThreads`]), so every check that asks whether a thread
//! is the caller's own refuses it. [`App::readable`] and [`App::writable`] are the only two that let a person in, and
//! they read the people of the project at every call. What a person may do in a chat beside reading and sending it is an
//! allow-list ([`may_submit`]): tools, comments, forks, links and teams of a chat stay refused.

use orch_core::{
    AgentId, AgentTarget, Input, Job, Project, ProjectChat, ProjectId, ProjectPerson,
    ProjectPersonId, ProjectReaders, ProjectRefusal, ProjectRole, ProjectThreads, ThreadId,
    ThreadRecord, ThreadState, UserId, may_start_waiting,
};
use orch_ports::{
    Clock, IdGen, NewThreadRecord, Ports, Principal, ThreadListing, ThreadStore, Topic,
};

use super::projects::SeenProject;
use super::{App, ApplyOutcome, LOG_PAGE};
use crate::{Access, AppError, Permission, Requester, Resource};

/// The chats of one answer when the caller does not say.
const PAGE: u32 = 20;
/// The most chats of one answer.
const MAX_PAGE: u32 = 100;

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

impl<P: Ports> App<P> {
    /// The seat of the caller at the threads `owner` names, read now. [`AppError::NotFound`] for everybody the project
    /// does not let in, an API key and a deployment without projects included.
    async fn seat(&self, access: &Access<'_>, owner: &UserId) -> Result<Seat, AppError> {
        if access.is_api_key() {
            return Err(AppError::NotFound);
        }
        self.seat_of(access.user(), owner).await
    }

    async fn seat_of(&self, user: &UserId, owner: &UserId) -> Result<Seat, AppError> {
        let threads = ProjectThreads::parse(owner).ok_or(AppError::NotFound)?;
        let projects = self.cfg.projects.as_ref().ok_or(AppError::NotFound)?;
        let project = projects
            .find(threads.project())
            .await?
            .ok_or(AppError::NotFound)?;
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
        let (record, seat) = self.writable(&self.access(who), thread).await?;
        let asker = record.job.project.as_ref().map(|chat| chat.asker);
        match seat {
            Some(seat) if asker != Some(seat.me.id) => Err(ProjectRefusal::Forbidden.into()),
            _ => Ok(()),
        }
    }

    /// What starts the next waiting message of `thread`, when one could start now: who is gone and whether the project is
    /// paused, as they are now. A project that is gone starts nothing.
    pub(super) async fn next_waiting(
        &self,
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
        let gone = chat
            .waiting
            .iter()
            .map(|message| message.person)
            .filter(|person| {
                !project
                    .as_ref()
                    .is_some_and(|project| present(project, *person).is_ok())
            })
            .collect();
        Ok(Some(Input::NextWaiting {
            gone,
            now: self.ports.clock().now(),
            held: project.is_none_or(|project| project.paused().is_some()),
        }))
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
        let Some(project) = projects.find(threads.project()).await? else {
            return Ok(false);
        };
        // a helper session has no asker of its own: it lives as long as the chat that started it
        Ok(thread
            .job
            .project
            .as_ref()
            .is_none_or(|chat| present(&project, chat.asker).is_ok()))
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
        let SeenProject { project, me } = self.get_project(who, id).await?;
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

    /// `createProjectThread`: an empty chat with the agent a job starts on when nobody names one. The first message is the
    /// app's to send.
    ///
    /// # Errors
    /// [`ProjectRefusal::Invalid`] for a title that cannot be used, and those of [`App::list_projects`] and
    /// [`open_project_thread`](Self::open_project_thread).
    pub async fn create_project_thread(
        &self,
        who: &Principal,
        id: &str,
        readers: ProjectReaders,
        title: Option<&str>,
    ) -> Result<ProjectThread, AppError> {
        self.projects_for_change(who).await?;
        let SeenProject { project, me } = self.get_project(who, id).await?;
        let title = title
            .map(orch_core::check_title)
            .transpose()
            .map_err(|_| ProjectRefusal::Invalid("title"))?;
        let agent = self.default_agent(who).await.ok_or(AppError::NotFound)?;
        let threads = ProjectThreads::of(project.id, me.id, readers);
        let mut record = self
            .open_project_thread(who, threads, me.id, &agent)
            .await?;
        if let Some(title) = title {
            // the person's word, which nothing replaces: logged as a rename is
            let rename = Input::Rename {
                user: UserId::new(&me.id.to_string()),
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
        let access = self.access(who);
        access
            .check(Permission::ThreadWrite, &Resource::Anything)
            .map_err(|_| AppError::missing_permission(Permission::ThreadWrite))?;
        let agent = self.agents.canonical(agent);
        let target = AgentTarget {
            agent_id: agent.clone(),
            release: None,
        };
        self.validate_target(&access, &target).await?;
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
        job.project = Some(Box::new(ProjectChat::new(person)));
        let commit = self.build_commit(
            &target,
            ThreadState::Done,
            Some(job),
            Vec::new(),
            None,
            None,
            now,
        );
        let id = ThreadId(self.ports.ids().new_id());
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
            main: false,
            hook: None,
            now,
        };
        let (thread, events) = self.ports.store().create_thread(new, commit).await?;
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
                    let cancel = Input::Cancel {
                        user: UserId::new(&person.to_string()),
                    };
                    self.apply(thread.id, cancel, None, None, None).await?;
                }
                if chat.waiting.iter().any(|m| m.person == person) {
                    self.turn_in(thread.id, vec![person], true).await?;
                }
            }
        }
        Ok(())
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

    /// Starts what waits in the chats of `project`, once it is not paused any more. What it could not reach starts with the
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
        let name = person.to_string();
        let shared = ProjectThreads::Everyone(project.id).owner();
        for thread in self.all_threads(&shared).await? {
            // the job's own copy of the last question
            self.turn_in(thread.id, vec![person], true).await?;
            let mut after = 0;
            loop {
                let store = self.ports.store();
                let page = store.list_events(thread.id, after, LOG_PAGE).await?;
                let Some(last) = page.last() else { break };
                after = last.seq;
                let bare: Vec<_> = page
                    .iter()
                    .filter(|event| event.actor.name == name)
                    .filter_map(|event| Some((event.seq, event.body.without_words()?)))
                    .collect();
                if !bare.is_empty() {
                    store.redact_events(thread.id, &bare).await?;
                }
            }
        }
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

    /// Erases every thread of `project`, or says how many work and erases none.
    ///
    /// # Errors
    /// [`ProjectRefusal::Busy`] while a chat of it works.
    pub(super) async fn erase_project_threads(&self, project: &Project) -> Result<u64, AppError> {
        if self.working_in(project).await? > 0 {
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
