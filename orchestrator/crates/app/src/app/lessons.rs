//! What agents learned with a person and in a project (`docs/api/memory-v1/lessons.md`): listed and deleted by
//! the person. **Off unless the `memory` section is written**, as the notes of [`super::memory`] are, and empty while
//! no agent offers `memory/v1` or the deployment signs no assertion.
//!
//! Nothing of it is kept here. Each call asks the agents, signed as the person, and each agent decides again what
//! they may see. An agent holds what it learned itself and what all of a place share, so a place with several
//! agents is asked of each, and a lesson two of them name is one, by its id.
//!
//! **An agent that did not answer is named** (`unanswered`), and never taken for one that holds nothing.
//!
//! A lesson names a conversation by the agent's own context. It becomes a thread only when the thread is one the
//! person may open; any other is counted and not named.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;

use futures::StreamExt as _;
use orch_core::{
    AgentId, IdentityGrant, ProjectClaim, ProjectId, ProjectReaders, ProjectThreads, ThreadId,
    Timestamp, UserId, report,
};
use orch_ports::{
    AgentClient, AgentError, AgentListing, IdGen, Lesson, LessonAnswer, LessonCall, LessonPlace,
    MAX_LESSON_ARGUMENT_BYTES, PersonStamp, Ports, Principal, RegistryEntry, ThreadStore,
};

use super::projects::project_id;
use super::{App, CARD_READS_AT_ONCE};
use crate::{AppError, Permission, Requester as _, Resource};

/// The lessons of a page when the caller names no limit.
pub const DEFAULT_LESSON_PAGE: usize = 50;
/// The most lessons of one page.
pub const MAX_LESSON_PAGE: usize = 100;
/// The pages read of one agent, of 50 each by the contract's default: a bound on what one answer can cost.
const PAGES_OF_AN_AGENT: usize = 20;
/// The conversations named of one lesson, the newest.
const NAMED_SOURCES: usize = 20;
/// The contexts looked up in one query.
const CONTEXTS_AT_ONCE: usize = 500;
/// How long one agent may take for all of a call.
const AGENT_TIME: Duration = Duration::from_secs(15);

/// A place, as a caller names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LessonsOf {
    /// What all agents of the person share.
    Person,
    /// What one agent learned with the person.
    Agent(AgentId),
    /// What the agents of a project learned in it.
    Project(ProjectId),
}

impl LessonsOf {
    /// The place `kind` (`person`, `agent` or `project`), with the id of the last two.
    ///
    /// # Errors
    /// [`AppError::Invalid`] for a kind that is none, and an id that is missing or has no place;
    /// [`AppError::NotFound`] for an id that is none.
    pub fn parse(kind: &str, id: Option<&str>) -> Result<Self, AppError> {
        match (kind, id) {
            ("person", None) => Ok(LessonsOf::Person),
            ("agent", Some(id)) if fits(id) => Ok(LessonsOf::Agent(AgentId::new(id))),
            ("project", Some(id)) => project_id(id)
                .map(LessonsOf::Project)
                .map_err(|_| AppError::NotFound),
            ("agent", Some(_)) => Err(AppError::NotFound),
            _ => Err(AppError::Invalid(
                "`place` is person, or agent or project with a `placeId`".to_owned(),
            )),
        }
    }
}

/// A place that can hold lessons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LessonsPlace {
    /// The place.
    pub of: LessonsOf,
    /// What it is called: the agent's name, or the project's.
    pub name: Option<String>,
    /// How many it holds.
    pub count: u64,
}

/// The places of a person.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LessonsPlaces {
    /// The person's own first, then their projects, then their agents, by name.
    pub places: Vec<LessonsPlace>,
    /// The agents that could not be asked.
    pub unanswered: Vec<AgentId>,
    /// Whether nothing is missing: see [`LessonsPage::complete`].
    pub complete: bool,
}

/// A conversation of a lesson that the person may open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LessonThread {
    /// The thread.
    pub thread: ThreadId,
    /// The agent that learned it there.
    pub agent: AgentId,
    /// When.
    pub at: Timestamp,
}

/// A lesson with the threads it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedLesson {
    /// The lesson. Its own `sources` are the agent's contexts, and are not for a client.
    pub lesson: Lesson,
    /// The threads, the newest first.
    pub threads: Vec<LessonThread>,
}

/// A page of a place, the last changed first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LessonsPage {
    /// The lessons.
    pub lessons: Vec<ListedLesson>,
    /// What to ask the next page with; `None` on the last.
    pub next: Option<String>,
    /// The agents that could not be asked, of those the person may use: what only they hold is missing.
    pub unanswered: Vec<AgentId>,
    /// Whether nothing is missing: every agent answered, no source of agents was out of reach, and none holds
    /// more than is read of one.
    pub complete: bool,
}

/// What a deletion did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LessonsForgotten {
    /// How many went. Of a lesson that several agents hold, the most that one of them deleted.
    pub forgotten: u64,
    /// The agents that could not be asked, of those the person may use: what they hold stays until the same
    /// call reaches them.
    pub unanswered: Vec<AgentId>,
    /// Whether every agent that may hold some answered.
    pub complete: bool,
}

/// Who asks which agents, for what.
struct Asked {
    person: UserId,
    claim: Option<ProjectClaim>,
    place: LessonPlace,
    agents: Vec<RegistryEntry>,
    /// Whether every source of agents could be read.
    all_agents: bool,
    /// The agents the person may use: only those are named to them. A project's other agents are other people's.
    named: BTreeSet<AgentId>,
    /// The keys of the threads the person may open there.
    owners: Vec<UserId>,
}

/// What the agents of a place hold.
pub(super) struct Held {
    pub(super) lessons: Vec<Lesson>,
    pub(super) unanswered: Vec<AgentId>,
    pub(super) complete: bool,
}

/// Whether an agent takes `text` as an id, a search or a cursor.
fn fits(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_LESSON_ARGUMENT_BYTES && !text.contains('\0')
}

/// Whether every source of agents could be read.
fn all_read(listing: &AgentListing) -> bool {
    let mut missing = listing.unavailable().peekable();
    let all = missing.peek().is_none();
    for source in missing {
        tracing::warn!(source = %source.name, "a source of agents could not be read; the lessons of its agents are missing");
    }
    all
}

/// Where a page starts: after the lesson that changed at the time, and has the id.
fn read_cursor(cursor: &str) -> Result<(Timestamp, &str), AppError> {
    cursor
        .split_once('_')
        .and_then(|(at, id)| {
            let at = Timestamp::from_microsecond(at.parse().ok()?).ok()?;
            Some((at, id))
        })
        .ok_or_else(|| AppError::Invalid("no such cursor".to_owned()))
}

/// The lessons of several agents as one list, the last changed first.
fn merged(held: impl IntoIterator<Item = Vec<Lesson>>) -> Vec<Lesson> {
    let mut by_id: BTreeMap<String, Lesson> = BTreeMap::new();
    for lesson in held.into_iter().flatten() {
        match by_id.entry(lesson.id.clone()) {
            std::collections::btree_map::Entry::Vacant(free) => {
                free.insert(lesson);
            }
            std::collections::btree_map::Entry::Occupied(mut kept) => {
                let kept = kept.get_mut();
                let (mut one, other) = if (lesson.tier, lesson.updated) > (kept.tier, kept.updated)
                {
                    (lesson, kept.clone())
                } else {
                    (kept.clone(), lesson)
                };
                for source in other.sources {
                    if !one.sources.contains(&source) {
                        one.sources.push(source);
                    }
                }
                let contexts: BTreeSet<&str> =
                    one.sources.iter().map(|s| s.context.as_str()).collect();
                let named = u32::try_from(contexts.len()).unwrap_or(u32::MAX);
                one.conversations = one.conversations.max(other.conversations).max(named);
                one.created = one.created.min(other.created);
                one.updated = one.updated.max(other.updated);
                // deleting it asks every agent, so one that refuses is enough to keep it
                one.can_forget &= other.can_forget;
                *kept = one;
            }
        }
    }
    let mut all: Vec<Lesson> = by_id.into_values().collect();
    all.sort_by(|a, b| (b.updated, &a.id).cmp(&(a.updated, &b.id)));
    all
}

impl<P: Ports> App<P> {
    /// The places of the caller that can hold lessons, with how many each holds: their own, their projects and
    /// their agents. One that holds none is there with 0; an agent that keeps no lessons is not there.
    ///
    /// # Errors
    /// [`AppError::Memory`] for a deployment with no memory, [`AppError::Forbidden`] for an API key.
    pub async fn list_my_lesson_places(&self, who: &Principal) -> Result<LessonsPlaces, AppError> {
        self.lessons_on(who)?;
        let mine = self.asked(who, &LessonsOf::Person).await?;
        let mut unanswered = BTreeSet::new();
        let mut complete = mine.all_agents;
        let (mut shared, mut agents) = (0, Vec::new());
        for (entry, answer) in self.ask_all(&mine, &LessonCall::Counts).await {
            match answer {
                Ok(Some(LessonAnswer::Counts { person, own })) => {
                    // all of them read the one place
                    shared = shared.max(person);
                    agents.extend(own.map(|count| LessonsPlace {
                        of: LessonsOf::Agent(entry.endpoint.id.clone()),
                        name: Some(entry.name.clone()),
                        count,
                    }));
                }
                Ok(None) => {}
                Ok(Some(_)) | Err(_) => {
                    unanswered.insert(entry.endpoint.id.clone());
                }
            }
        }
        agents.sort_by(|a, b| a.name.cmp(&b.name));
        let mut places = vec![LessonsPlace {
            of: LessonsOf::Person,
            name: None,
            count: shared,
        }];
        if self.cfg.projects.is_some() {
            for seen in self.list_projects(who).await? {
                let of = LessonsOf::Project(seen.project.id);
                let asked = self.asked(who, &of).await?;
                let held = self.held(&asked, None).await;
                unanswered.extend(held.unanswered);
                complete &= held.complete;
                places.push(LessonsPlace {
                    of,
                    name: Some(seen.project.name),
                    count: held.lessons.len() as u64,
                });
            }
        }
        places.append(&mut agents);
        Ok(LessonsPlaces {
            places,
            complete: complete && unanswered.is_empty(),
            unanswered: unanswered.into_iter().collect(),
        })
    }

    /// The lessons of `place`, the last changed first, `limit` of them after `cursor`. `limit` is clamped to
    /// `1..=`[`MAX_LESSON_PAGE`] (default [`DEFAULT_LESSON_PAGE`]). Of each agent the last changed 20 pages count.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a project the caller is not in and an agent they may not use,
    /// [`AppError::Invalid`] for a search or a cursor that is none, and those of
    /// [`list_my_lesson_places`](Self::list_my_lesson_places).
    pub async fn list_my_lessons(
        &self,
        who: &Principal,
        place: &LessonsOf,
        search: Option<&str>,
        cursor: Option<&str>,
        limit: Option<usize>,
    ) -> Result<LessonsPage, AppError> {
        self.lessons_on(who)?;
        if search.is_some_and(|text| !fits(text)) {
            return Err(AppError::Invalid(format!(
                "`search` is 1 to {MAX_LESSON_ARGUMENT_BYTES} bytes"
            )));
        }
        let after = cursor.map(read_cursor).transpose()?;
        let asked = self.asked(who, place).await?;
        let held = self.held(&asked, search).await;
        let limit = limit
            .unwrap_or(DEFAULT_LESSON_PAGE)
            .clamp(1, MAX_LESSON_PAGE);
        let mut rest = held.lessons.into_iter().filter(|lesson| {
            after.is_none_or(|(at, id)| {
                let changed = lesson.updated.as_microsecond();
                let at = at.as_microsecond();
                changed < at || (changed == at && lesson.id.as_str() > id)
            })
        });
        let page: Vec<Lesson> = rest.by_ref().take(limit).collect();
        let next = page
            .last()
            .filter(|_| rest.next().is_some())
            .map(|last| format!("{}_{}", last.updated.as_microsecond(), last.id));
        Ok(LessonsPage {
            lessons: self.with_threads(&asked.owners, page).await?,
            next,
            unanswered: held.unanswered,
            complete: held.complete,
        })
    }

    /// Deletes the lesson `id` of `place` at every agent that may hold it, with its evidence. **Idempotent**: one
    /// that is not there is a success with 0.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] when an agent says that the caller may not delete it, and those of
    /// [`list_my_lessons`](Self::list_my_lessons).
    pub async fn forget_my_lesson(
        &self,
        who: &Principal,
        place: &LessonsOf,
        id: &str,
    ) -> Result<LessonsForgotten, AppError> {
        self.lessons_on(who)?;
        if !fits(id) {
            return Err(AppError::NotFound);
        }
        let asked = self.asked(who, place).await?;
        let call = LessonCall::Forget {
            place: asked.place,
            id: id.to_owned(),
        };
        self.forget(&asked, &call).await
    }

    /// Deletes every lesson of `place` that the caller may delete, at every agent.
    ///
    /// # Errors
    /// Those of [`forget_my_lesson`](Self::forget_my_lesson).
    pub async fn forget_my_lessons(
        &self,
        who: &Principal,
        place: &LessonsOf,
    ) -> Result<LessonsForgotten, AppError> {
        self.lessons_on(who)?;
        let asked = self.asked(who, place).await?;
        let call = LessonCall::ForgetAll { place: asked.place };
        self.forget(&asked, &call).await
    }

    /// What all agents learned with `who` outside a project: what they share, and what each keeps for itself.
    pub(super) async fn learned_with(&self, who: &Principal) -> Result<Held, AppError> {
        let shared = self.asked(who, &LessonsOf::Person).await?;
        let own = Asked {
            person: shared.person.clone(),
            claim: None,
            place: LessonPlace::Own,
            agents: shared.agents.clone(),
            all_agents: shared.all_agents,
            named: shared.named.clone(),
            owners: shared.owners.clone(),
        };
        let (shared, own) = futures::join!(self.held(&shared, None), self.held(&own, None));
        let mut unanswered = shared.unanswered;
        unanswered.extend(own.unanswered);
        Ok(Held {
            lessons: merged([shared.lessons, own.lessons]),
            unanswered,
            complete: shared.complete && own.complete,
        })
    }

    /// Every lesson of `place`, once `who` may see it.
    pub(super) async fn learned_in(
        &self,
        who: &Principal,
        place: &LessonsOf,
    ) -> Result<Held, AppError> {
        let asked = self.asked(who, place).await?;
        Ok(self.held(&asked, None).await)
    }

    /// Those of `lessons` that came from `thread`, kept under `owner`, among others or alone.
    pub(super) async fn learned_from(
        &self,
        thread: ThreadId,
        owner: &UserId,
        mut lessons: Vec<Lesson>,
    ) -> Result<Vec<Lesson>, AppError> {
        let sources = lessons.iter().flat_map(|lesson| &lesson.sources);
        let contexts: BTreeSet<String> = sources.map(|source| source.context.clone()).collect();
        let contexts: Vec<String> = contexts.into_iter().collect();
        let mut of_it = BTreeSet::new();
        for some in contexts.chunks(CONTEXTS_AT_ONCE) {
            let owners = std::slice::from_ref(owner);
            let found = self.ports().store().threads_of_contexts(owners, some);
            let found = found.await?.into_iter();
            of_it.extend(
                found
                    .filter(|one| one.thread_id == thread)
                    .map(|one| one.context_id),
            );
        }
        lessons.retain(|lesson| lesson.sources.iter().any(|s| of_it.contains(&s.context)));
        Ok(lessons)
    }

    fn lessons_on(&self, who: &Principal) -> Result<(), AppError> {
        self.memory_store()?;
        self.person_for_memory(who)
    }

    /// Whom to ask for `place`, once the caller may see it.
    async fn asked(&self, who: &Principal, place: &LessonsOf) -> Result<Asked, AppError> {
        let person = who.user().clone();
        if let LessonsOf::Project(id) = place {
            let seen = self.get_project(who, &id.to_string()).await;
            let seen = seen.map_err(|e| match e {
                AppError::Project(_) => AppError::NotFound,
                e => e,
            })?;
            let (listing, _) = self.listing_for(&person).await;
            let of = |readers| ProjectThreads::of(*id, seen.me.id, readers).owner();
            return Ok(Asked {
                claim: Some(ProjectClaim {
                    id: *id,
                    role: seen.me.role,
                    memory: None,
                }),
                place: LessonPlace::Project(*id),
                // every one: an agent that left the project keeps what it learned there
                all_agents: all_read(&listing),
                named: self.usable(who, &listing.entries),
                agents: listing.entries,
                owners: vec![of(ProjectReaders::Everyone), of(ProjectReaders::OnlyMe)],
                person,
            });
        }
        let (listing, _) = self.listing_for(&person).await;
        let all_agents = all_read(&listing);
        let named = self.usable(who, &listing.entries);
        let mut agents = listing.entries;
        agents.retain(|entry| named.contains(&entry.endpoint.id));
        let place = match place {
            LessonsOf::Agent(id) => {
                agents.retain(|entry| entry.endpoint.id == *id);
                if agents.is_empty() {
                    return Err(AppError::NotFound);
                }
                LessonPlace::Own
            }
            LessonsOf::Person | LessonsOf::Project(_) => LessonPlace::Person,
        };
        Ok(Asked {
            claim: None,
            place,
            agents,
            all_agents,
            named,
            owners: vec![person.clone()],
            person,
        })
    }

    /// Those of `entries` that the caller may use.
    fn usable(&self, who: &Principal, entries: &[RegistryEntry]) -> BTreeSet<AgentId> {
        let access = self.access(who);
        let may = |entry: &&RegistryEntry| {
            access.allows(
                Permission::AgentRead,
                &Resource::Agent {
                    id: &entry.endpoint.id,
                    audience: &entry.audience,
                },
            )
        };
        let usable = entries.iter().filter(may);
        usable.map(|entry| entry.endpoint.id.clone()).collect()
    }

    /// Asks one agent; one that takes too long did not answer.
    async fn ask_one<T>(
        &self,
        entry: &RegistryEntry,
        work: impl Future<Output = Result<T, AgentError>>,
    ) -> Result<T, AgentError> {
        let answer = tokio::time::timeout(AGENT_TIME, work)
            .await
            .unwrap_or_else(|_| Err(AgentError::unreachable("its memory did not answer in time")));
        if let Err(error) = &answer
            && !matches!(error, AgentError::Unsupported(_))
        {
            tracing::warn!(agent = %entry.endpoint.id, error = %report(error), "an agent's lessons could not be asked for");
        }
        answer
    }

    async fn lesson_call(
        &self,
        entry: &RegistryEntry,
        asked: &Asked,
        call: LessonCall,
    ) -> Result<Option<LessonAnswer>, AgentError> {
        // a call of no chat: the thread is one made up for it
        let thread = ThreadId(self.ports().ids().new_id());
        let person = PersonStamp {
            thread,
            sub: asked.person.as_str().to_owned(),
            device: None,
            kind: None,
        };
        let agent = entry.endpoint.id.clone();
        let grant =
            IdentityGrant::main(thread, 1, agent, asked.person.clone()).with_project(asked.claim);
        self.ports()
            .agents()
            .lesson_call(&entry.endpoint, &person, &grant, call)
            .await
    }

    async fn ask_all<'a>(
        &self,
        asked: &'a Asked,
        call: &LessonCall,
    ) -> Vec<(&'a RegistryEntry, Result<Option<LessonAnswer>, AgentError>)> {
        // collected first: a lazy closure over a borrow does not go in a spawned task
        let asks = asked.agents.iter().map(|entry| async move {
            let answer = self.lesson_call(entry, asked, call.clone());
            (entry, self.ask_one(entry, answer).await)
        });
        futures::stream::iter(asks.collect::<Vec<_>>())
            .buffered(CARD_READS_AT_ONCE)
            .collect()
            .await
    }

    /// Every lesson of the place, and the agents that could not be asked.
    async fn held(&self, asked: &Asked, search: Option<&str>) -> Held {
        let asks = asked.agents.iter().map(|entry| async move {
            let all = self.all_of(entry, asked, search);
            (entry, self.ask_one(entry, all).await)
        });
        let answers: Vec<_> = futures::stream::iter(asks.collect::<Vec<_>>())
            .buffered(CARD_READS_AT_ONCE)
            .collect()
            .await;
        let (mut unanswered, mut found) = (Vec::new(), Vec::new());
        let mut whole = asked.all_agents;
        let mut silent = false;
        for (entry, answer) in answers {
            match answer {
                Ok((lessons, all)) => {
                    found.push(lessons);
                    whole &= all;
                }
                Err(_) => {
                    silent = true;
                    unanswered.extend(asked.named.get(&entry.endpoint.id).cloned());
                }
            }
        }
        Held {
            lessons: merged(found),
            complete: whole && !silent,
            unanswered,
        }
    }

    /// The pages of one agent, up to the bound, and whether that is all of them.
    async fn all_of(
        &self,
        entry: &RegistryEntry,
        asked: &Asked,
        search: Option<&str>,
    ) -> Result<(Vec<Lesson>, bool), AgentError> {
        let (mut all, mut cursor) = (Vec::new(), None);
        for _ in 0..PAGES_OF_AN_AGENT {
            let call = LessonCall::List {
                place: asked.place,
                search: search.map(str::to_owned),
                cursor: cursor.take(),
            };
            match self.lesson_call(entry, asked, call).await? {
                None => return Ok((Vec::new(), true)),
                Some(LessonAnswer::Page { lessons, next }) => {
                    all.extend(lessons);
                    cursor = next;
                }
                Some(_) => return Err(AgentError::protocol("not a page of lessons")),
            }
            if cursor.is_none() {
                return Ok((all, true));
            }
        }
        tracing::warn!(agent = %entry.endpoint.id, listed = all.len(), "an agent holds more lessons of a place than are listed; the oldest are left out");
        Ok((all, false))
    }

    async fn forget(&self, asked: &Asked, call: &LessonCall) -> Result<LessonsForgotten, AppError> {
        let mut done = LessonsForgotten::default();
        let (mut refused, mut silent) = (false, false);
        for (entry, answer) in self.ask_all(asked, call).await {
            match answer {
                Ok(Some(LessonAnswer::Forgotten(gone))) => {
                    done.forgotten = done.forgotten.max(gone)
                }
                Ok(None) => {}
                Err(AgentError::Unsupported(_)) => refused = true,
                Ok(Some(_)) | Err(_) => {
                    silent = true;
                    done.unanswered
                        .extend(asked.named.get(&entry.endpoint.id).cloned());
                }
            }
        }
        if refused {
            return Err(AppError::Forbidden {
                permission: Permission::ThreadRead,
                detail: "only the owner or a manager of the project deletes this lesson".to_owned(),
            });
        }
        done.complete = asked.all_agents && !silent;
        Ok(done)
    }

    /// `page` with the threads of `owners` its lessons came from.
    async fn with_threads(
        &self,
        owners: &[UserId],
        page: Vec<Lesson>,
    ) -> Result<Vec<ListedLesson>, AppError> {
        let named = |lesson: &Lesson| {
            let mut sources = lesson.sources.clone();
            sources.sort_by_key(|source| std::cmp::Reverse(source.at));
            sources.truncate(NAMED_SOURCES);
            sources
        };
        let contexts: BTreeSet<String> = page
            .iter()
            .flat_map(named)
            .map(|source| source.context)
            .collect();
        let mut threads: HashMap<String, Vec<(ThreadId, AgentId)>> = HashMap::new();
        if !contexts.is_empty() {
            let contexts: Vec<String> = contexts.into_iter().collect();
            let found = self
                .ports()
                .store()
                .threads_of_contexts(owners, &contexts)
                .await?;
            for one in found {
                let of = threads.entry(one.context_id).or_default();
                of.push((one.thread_id, one.agent_id));
            }
        }
        Ok(page
            .into_iter()
            .map(|lesson| ListedLesson {
                threads: named(&lesson)
                    .into_iter()
                    .flat_map(|source| {
                        let of = threads.get(&source.context).into_iter().flatten();
                        of.map(move |(thread, agent)| LessonThread {
                            thread: *thread,
                            agent: agent.clone(),
                            at: source.at,
                        })
                    })
                    .collect(),
                lesson,
            })
            .collect())
    }
}
