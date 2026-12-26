use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::child_sessions::{ChildOf, SessionState};
use crate::edge_client::ClientKind;
use crate::fork::ForkedFrom;
use crate::gate::{Job, JobView, Snapshot};
use crate::ids::{AgentId, ThreadId, UserId};
use crate::share::{ThreadShare, Visibility};

/// MVP subset of the job lifecycle (contract `ThreadState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreadState {
    /// Accepted, not yet picked up by the agent.
    Queued,
    /// The agent is working.
    Working,
    /// The agent finished and the verification gate is checking its work (ADR 0018). Only a
    /// thread under an active gate is ever here; it is implied by the `check_result` events,
    /// never announced by a `thread_state` event.
    Verifying,
    /// Waiting for the user (or for a retry after a delivery failure).
    Blocked,
    /// A team that is stopped, whose hand-off expired or whose checkpoint the person continued
    /// (ADR 0074): the job is over, the thread is not finished and nothing runs. It waits for the
    /// person, and a new message from them starts the next job. Only a team thread is ever here.
    Idle,
    /// Finished successfully.
    Done,
    /// Finished unsuccessfully.
    Failed,
    /// Cancelled by the user.
    Cancelled,
}

impl ThreadState {
    /// `idle`, `done`, `failed` and `cancelled`: the current job is over. The thread is not: a user
    /// message starts the next job (ADR 0020); every other input is refused or dropped. Only `idle`
    /// is not a finished job: see [`ThreadState::is_finished`].
    pub fn is_terminal(self) -> bool {
        match self {
            ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => true,
            ThreadState::Queued
            | ThreadState::Working
            | ThreadState::Verifying
            | ThreadState::Blocked => false,
        }
    }

    /// `done`, `failed` and `cancelled`: the job ended with a result. A team thread that is `idle`
    /// is over for now but not finished: it waits for the person.
    pub fn is_finished(self) -> bool {
        self.is_terminal() && self != ThreadState::Idle
    }

    /// The wire / database spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            ThreadState::Queued => "queued",
            ThreadState::Working => "working",
            ThreadState::Verifying => "verifying",
            ThreadState::Blocked => "blocked",
            ThreadState::Idle => "idle",
            ThreadState::Done => "done",
            ThreadState::Failed => "failed",
            ThreadState::Cancelled => "cancelled",
        }
    }
}

/// Contract `AgentTarget`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTarget {
    /// Configuration key of the agent.
    pub agent_id: AgentId,
    /// Channel or exact revision; only valid when the agent offers releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

/// Contract `Agent.releases` (release-channels extension, ADR 0008).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Releases {
    /// Channel used when the user picks none.
    pub default_channel: String,
    /// Channel name to revision.
    pub channels: BTreeMap<String, String>,
    /// Exact revisions that can be selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revisions: Option<Vec<String>>,
}

impl Releases {
    /// Whether `selector` names a channel or a revision.
    pub fn accepts(&self, selector: &str) -> bool {
        self.channels.contains_key(selector)
            || self
                .revisions
                .as_ref()
                .is_some_and(|r| r.iter().any(|x| x == selector))
    }

    /// The revision a selector resolves to, when it is a channel or a known revision.
    pub fn resolve(&self, selector: &str) -> Option<String> {
        if let Some(rev) = self.channels.get(selector) {
            return Some(rev.clone());
        }
        self.revisions
            .as_ref()
            .and_then(|r| r.iter().find(|x| x.as_str() == selector).cloned())
    }
}

/// What kind of GitHub event started a hook thread (contract `HookEvent`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HookEvent {
    /// An issue was opened or labelled.
    Issue,
    /// A pull request, or a review of one.
    PullRequest,
    /// A comment on an issue or on a pull request.
    Comment,
}

impl HookEvent {
    /// The word the store keeps.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Issue => "issue",
            Self::PullRequest => "pull_request",
            Self::Comment => "comment",
        }
    }

    /// The reading of a stored word.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "issue" => Some(Self::Issue),
            "pull_request" => Some(Self::PullRequest),
            "comment" => Some(Self::Comment),
            _ => None,
        }
    }

    /// The kind of an `X-GitHub-Event` name: `issues` is an issue, a comment event a comment, the rest a pull
    /// request.
    pub fn of_github_event(event: &str) -> Self {
        match event {
            "issues" => Self::Issue,
            "issue_comment" | "pull_request_review_comment" => Self::Comment,
            _ => Self::PullRequest,
        }
    }
}

/// Where a hook thread came from (contract `HookOrigin`): the repository and the number of the issue or pull
/// request, and the kind of event that started it. The App's own id is never here: it is part of a webhook
/// address.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HookOrigin {
    /// `owner/name`.
    pub repository: String,
    /// The issue or pull request number, when the event has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<i64>,
    /// The kind of event.
    pub event: HookEvent,
}

/// `owner/name` as a delivery names a repository: both parts non-empty ASCII letters, digits, `.`, `_` or `-`, at most
/// 140 bytes in all. Anything else is untrusted text that no client is shown.
pub fn is_safe_repository(raw: &str) -> bool {
    raw.len() <= 140
        && raw.split_once('/').is_some_and(|(owner, name)| {
            let part = |p: &str| {
                !p.is_empty()
                    && p.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
            };
            part(owner) && part(name)
        })
}

impl HookOrigin {
    /// Whether this origin may be shown: a safe repository ([`is_safe_repository`]) and a positive number when
    /// there is one. A client is never shown an origin that fails it.
    pub fn is_sound(&self) -> bool {
        is_safe_repository(&self.repository) && self.number.is_none_or(|n| n > 0)
    }

    /// The text a store keeps in `hook_origin`.
    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The reading of [`to_text`](Self::to_text); `None` for a text that is not one.
    pub fn from_text(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// A thread as stored. Serialises to the contract `Thread` (the version stays internal). The
/// owner's organisation of their list (`pinned`, `archived`, `nestedUnder`) is written only when
/// it is set; the readers of a shared thread are served a projection that has none of it
/// (ADR 0042).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadRecord {
    /// Thread id.
    pub id: ThreadId,
    /// Owner: the e-mail of the person the thread belongs to. Serialised, so that a person who may
    /// read other people's threads (an administrator, ADR 0033) can tell theirs from the rest.
    pub owner: UserId,
    /// Title.
    pub title: String,
    /// What the thread is about now, in a sentence or two (ADR 0035); absent until the model or
    /// a person writes one, and again when a person clears it.
    pub description: Option<String>,
    /// Target agent and release.
    pub target: AgentTarget,
    /// Current state.
    pub state: ThreadState,
    /// The job ledger. Serialised as the contract `Thread.job`, the part of it clients see, and
    /// only under an active gate; the servers attached to the thread (`job.tools`) are the contract
    /// `Thread.tools`, whatever the gate, and the memory switch (`job.memory`) is `Thread.memory`, present when on.
    pub job: Job,
    /// Optimistic-concurrency version (never serialised).
    pub version: i64,
    /// Where the thread was forked from (ADR 0029); `None` for a thread that was not.
    pub forked_from: Option<ForkedFrom>,
    /// The thread's share (ADR 0040): who may read it besides its owner, and the nonce the link
    /// is built on; `None` for a thread that is private. Never serialised with the thread: the
    /// link is the owner's alone, and the application says it (`share` of `GET /api/threads/{id}`).
    pub share: Option<ThreadShare>,
    /// When the owner pinned the thread (ADR 0042); `None` while it is not. Kept on the row and
    /// never in the log, so that no fork, export or reader of a shared thread sees it.
    pub pinned_at: Option<Timestamp>,
    /// When the owner archived the thread; `None` while it is not.
    pub archived_at: Option<Timestamp>,
    /// The thread this one is nested under in the owner's list, one level deep; `None` for a row of
    /// the list's own. Display grouping only: the lineage is [`ThreadRecord::forked_from`].
    pub rail_parent: Option<ThreadId>,
    /// The thread this one is a child of, and the session it is (ADR 0072): set when the thread is
    /// made for a helper session of an agent's, never changed, `None` for every other thread.
    /// Serialised as `childOf` with the helper's name and state from the thread's own ledger.
    pub child_of: Option<ChildOf>,
    /// The thread's place among the owner's top-level threads: a key of [`crate::rank`], compared
    /// bytewise, ties broken by id (newest first). Never serialised.
    pub rail_rank: String,
    /// Whether the thread is a temporary chat (`vymalo.temporary`, ADR 0067): fixed when it is
    /// created, never changed, and inherited by an edit or a fork of it. The retention sweep
    /// erases it 24 hours after its last change, whatever `retention.threads.days` says, and the
    /// memory feature reads the flag to keep itself off in it. Its usage is kept.
    pub temporary: bool,
    /// Whether the thread is the owner's main thread with its agent: the one long chat of a Kombi,
    /// at most one for each owner and agent (the store's rule), made by
    /// `ThreadStore::open_main_thread` and never changed. Serialised as `main`, only when true.
    pub main: bool,
    /// What a GitHub App webhook asked for, when this thread is the run it started (the kind `hook`): fixed
    /// when the thread is created and never changed. A hook thread has no row in the owner's list or in the
    /// search, and `listHookThreads` is the one place that lists it. Serialised as `hook`, only when set.
    pub hook: Option<HookOrigin>,
    /// Sequence number of the last event, 0 when empty.
    pub last_seq: i64,
    /// Creation time.
    pub created_at: Timestamp,
    /// Last change time.
    pub updated_at: Timestamp,
}

impl ThreadRecord {
    /// Whether somebody other than its owner has written in the thread: a webhook made it, or wrote in it since,
    /// or in the thread it was forked or opened from ([`Job::outside_words`](crate::Job::outside_words)).
    pub fn has_outside_words(&self) -> bool {
        self.hook.is_some() || self.job.outside_words
    }
}

impl Serialize for ThreadRecord {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Wire<'a> {
            id: ThreadId,
            owner: &'a UserId,
            title: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            description: Option<&'a str>,
            target: &'a AgentTarget,
            state: ThreadState,
            #[serde(skip_serializing_if = "Option::is_none")]
            job: Option<JobView>,
            #[serde(skip_serializing_if = "<[String]>::is_empty")]
            tools: &'a [String],
            #[serde(skip_serializing_if = "is_false")]
            memory: bool,
            #[serde(skip_serializing_if = "Option::is_none")]
            forked_from: Option<&'a ForkedFrom>,
            #[serde(skip_serializing_if = "is_false")]
            pinned: bool,
            #[serde(skip_serializing_if = "is_false")]
            archived: bool,
            #[serde(skip_serializing_if = "Option::is_none")]
            nested_under: Option<ThreadId>,
            #[serde(skip_serializing_if = "Option::is_none")]
            child_of: Option<ChildOfView<'a>>,
            #[serde(skip_serializing_if = "Option::is_none")]
            client_kind: Option<ClientKind>,
            #[serde(skip_serializing_if = "is_false")]
            temporary: bool,
            #[serde(skip_serializing_if = "is_false")]
            main: bool,
            #[serde(skip_serializing_if = "Option::is_none")]
            hook: Option<&'a HookOrigin>,
            last_seq: i64,
            created_at: Timestamp,
            updated_at: Timestamp,
        }
        /// `childOf` of the contract: the parent and the session this thread is, with what the
        /// thread's own ledger knows of the helper.
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct ChildOfView<'a> {
            thread_id: ThreadId,
            session: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            agent: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            state: Option<SessionState>,
            #[serde(skip_serializing_if = "Option::is_none")]
            keep_open: Option<bool>,
            #[serde(skip_serializing_if = "is_false")]
            closing: bool,
            #[serde(skip_serializing_if = "is_false")]
            close_asked: bool,
        }
        let child = self.job.child.as_ref();
        Wire {
            id: self.id,
            owner: &self.owner,
            title: &self.title,
            description: self.description.as_deref(),
            target: &self.target,
            state: self.state,
            job: self.job.view(),
            tools: &self.job.tools,
            memory: self.job.memory,
            forked_from: self.forked_from.as_ref(),
            pinned: self.pinned_at.is_some(),
            archived: self.archived_at.is_some(),
            nested_under: self.rail_parent,
            child_of: self.child_of.as_ref().map(|of| ChildOfView {
                thread_id: of.thread,
                session: &of.session,
                agent: child.map(|c| c.agent.as_str()),
                state: child.map(|c| c.state),
                keep_open: child.map(|c| c.keep_open),
                closing: child.is_some_and(|c| c.closing),
                close_asked: child.is_some_and(|c| c.close_asked),
            }),
            // the kind only: the device is personal data and stays in the ledger
            client_kind: self.job.thread_edge_client.as_ref().and_then(|c| c.kind),
            temporary: self.temporary,
            main: self.main,
            hook: self.hook.as_ref(),
            last_seq: self.last_seq,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
        .serialize(serializer)
    }
}

impl ThreadRecord {
    /// Who may read the thread besides its owner, before any cap the deployment puts on it.
    pub fn visibility(&self) -> Visibility {
        self.share
            .as_ref()
            .map_or(Visibility::Private, |s| s.level.visibility())
    }

    /// The state and job [`transition`](crate::transition) works on.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            state: self.state,
            job: self.job.clone(),
        }
    }
}

/// Where an agent is listed from (contract `Agent.source`; ADR 0022).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentSource {
    /// The deployment's own list (`AGENTS_FILE`), fixed for the life of the process.
    #[default]
    Static,
    /// A registry the orchestrator reads live (the platform's `agent-registry/v1`).
    Registry,
}

/// Contract `Agent`: a listed agent, with its live release data when it offers any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInfo {
    /// Configuration key, e.g. `coder`.
    pub id: AgentId,
    /// Display name.
    pub name: String,
    /// Other names the agent answers to (ADR 0049): a request, a mention or a thread that names one
    /// of them is about this agent. The id above is the one a client creates threads with.
    /// Omitted when there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<AgentId>,
    /// Description from the live card, when readable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// URL of the agent card. Absent for an agent hosted in the orchestrator's own process,
    /// which has no card URL (ADR 0015).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_url: Option<String>,
    /// Present only when the live card advertises the release-channels extension (ADR 0008).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub releases: Option<Releases>,
    /// Where the agent is listed from.
    #[serde(default)]
    pub source: AgentSource,
    /// Labels the registry keeps on the agent, for the UI to show and to filter by; they route,
    /// authorise and select nothing. Omitted when there are none (a static agent has none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// What the live card lists for a pick (`model-pick/v1`, `reasoning/v1`), so a screen draws
    /// the chips it can actually use. Omitted when the card lists neither (ADR 0086).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<crate::AgentPick>,
    /// The media types the live card takes in a message (its `defaultInputModes`, as the card wrote
    /// them), present **only when the card also lists `file-refs/v1`** (ADR 0128): the signal that a
    /// person may attach a file to a message to this agent, and which types. Absent for a card that
    /// does not list the extension, and for one that could not be read. Read live like the rest of
    /// the card (ADR 0008); whether a deployment takes parts at all is `chat.parts`, not this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_modes: Option<Vec<String>>,
}
