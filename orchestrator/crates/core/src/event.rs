use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::access_tier::AccessTier;
use crate::approvals::{ToolApprovalAnswered, ToolApprovalAsked};
use crate::ask::{AskFinishedData, AskStartedData};
use crate::child_sessions::{
    ChildSessionCloseAskedData, ChildSessionClosedData, ChildSessionOpenedData,
    ChildSessionReportedData, ChildSessionStartAskedData, ChildSessionStartEndedData,
    ChildSessionStateData, SessionBy,
};
use crate::description::ThreadDescribedData;
use crate::edge_client::ClientKind;
use crate::fork::ThreadForkedData;
use crate::gate::{CheckResult, CiReport, ReworkData};
use crate::ids::{AgentId, ThreadId, UserId};
use crate::import::ThreadImportedData;
use crate::locale::LocaleHint;
use crate::mention::Mention;
use crate::pick::ModelPick;
use crate::questions::{QuestionsAnsweredData, QuestionsAskedData};
use crate::reasoning::AgentReasoningData;
use crate::share::{ThreadSharedData, ThreadUnsharedData};
use crate::step::AgentStepData;
use crate::team::{
    FanInData, HandoffDecidedData, HandoffProposedData, TeamCappedData, TeamCheckpointData,
    TeamFormedData, TeamMemberAddedData, TeamMemberRemovedData, TeamSummaryData, TurnFinishedData,
    TurnStartedData,
};
use crate::thread::ThreadState;
use crate::title::ThreadTitledData;
use crate::tools::ToolsData;
use crate::trusted::TrustedRequestData;
use crate::ui::{UiActionData, UiSurfaceData};
use crate::ui_catalog::UiCatalogData;
use crate::usage::{ModelUsageData, ModelUsageTotalData};

/// Contract `EventKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// A message from the user.
    UserMessage,
    /// A message from an agent.
    AgentMessage,
    /// What an agent's model thought before it answered (ADR 0044): not the agent's words.
    AgentReasoning,
    /// A task state change reported by the agent.
    AgentStatus,
    /// A produced artifact.
    Artifact,
    /// The thread entered a new state.
    ThreadState,
    /// Something went wrong.
    Error,
    /// An agent sent (part of) an A2UI surface (ADR 0013).
    UiSurface,
    /// The user acted on an A2UI surface (ADR 0013).
    UiAction,
    /// A CI provider reported a completed check on the pushed commit (ADR 0017).
    CiResult,
    /// A source of the verification gate answered (ADR 0018).
    CheckResult,
    /// The gate failed and the agent was sent back to work (ADR 0018).
    Rework,
    /// A message on a finished thread started its next job (ADR 0020).
    JobStarted,
    /// The person's screen sent a version of its UI component catalog (ADR 0023).
    UiCatalog,
    /// A step of the agent's work started, moved or ended (ADR 0025).
    AgentStep,
    /// The thread has a new title: a person renamed it.
    ThreadTitled,
    /// The thread began as a copy of another (ADR 0029): a fork or an edited message.
    ThreadForked,
    /// The thread began as a conversation read from a file (`thread-import/v1`): the words are a
    /// record, never a `user_message` or an `agent_message`.
    ThreadImported,
    /// The thread has a new description: the model wrote one, or a person wrote or cleared it
    /// (ADR 0035).
    ThreadDescribed,
    /// The suggestions offered under the final answer of a job (ADR 0035, amended 2026-11-28): at
    /// most three short next things the person could say, which fill the message box and never
    /// send (ADR 0013, rule 7).
    ThreadSuggested,
    /// MCP servers were attached to the thread (ADR 0024): the ids of those newly attached.
    ToolsAttached,
    /// MCP servers were detached from the thread (ADR 0024): the ids of those detached.
    ToolsDetached,
    /// The job's agent asked another agent, one the person mentioned, to do part of the work
    /// (ADR 0026).
    AskStarted,
    /// An asked agent's ask ended (ADR 0026): once, whatever way it ended.
    AskFinished,
    /// The owner shared the thread, widened or narrowed the share, or made a new link
    /// (ADR 0040). The log holds the digest of the link's nonce, never the nonce.
    ThreadShared,
    /// The owner took the link down (ADR 0040).
    ThreadUnshared,
    /// The tokens of one model call an agent made (`usage/v1`, ADR 0056).
    ModelUsage,
    /// A task's token totals, as it ended or paused (`usage/v1`, ADR 0056).
    ModelUsageTotal,
    /// A helper session the agent started became a child thread (`child-sessions/v1`, ADR 0072):
    /// once per session, in the parent's log.
    ChildSessionOpened,
    /// A round of a child session ended (ADR 0072): once per round, in the parent's log.
    ChildSessionReported,
    /// A child session closed (ADR 0072): once per session, in the parent's log.
    ChildSessionClosed,
    /// A person asked the parent to start a session (ADR 0072, S3): in the parent's log, with no
    /// text.
    ChildSessionStartAsked,
    /// A start a person asked for ended, opened or failed (ADR 0072, S3): in the parent's log.
    ChildSessionStartEnded,
    /// A person asked to close the session (ADR 0072, S3): in the child's log.
    ChildSessionCloseAsked,
    /// The session's state changed (ADR 0072, S3): in the child's log.
    ChildSessionState,
    /// An agent asked the client to draw a trusted component (`trusted-components/v1`, ADR 0083):
    /// the component and the agent's hints, never a secret. The client draws it; the agent never
    /// does.
    TrustedRequest,
    /// An agent paused with a question set (`questions/v1`, ADR 0129): the set, as data. The
    /// client draws it; the agent never does.
    QuestionsAsked,
    /// The person answered a set, and the answer passed the checks and was sent (`questions/v1`,
    /// ADR 0129): the outcome and the answer.
    QuestionsAnswered,
    /// An agent holds a tool call until the person decides (`approvals/v1`, ADR 0135): the call,
    /// what it asks and its arguments. The client draws it; the agent never does.
    ToolApprovalAsked,
    /// The decision on a held call (`approvals/v1`, ADR 0135), and who gave it: the person, or the
    /// permission mode that answered for them.
    ToolApprovalAnswered,
    /// The team was formed: the lead and its members, a copy of the preset (ADR 0074).
    TeamFormed,
    /// A member was added to the team mid-chat (ADR 0074).
    TeamMemberAdded,
    /// A member was removed from the team mid-chat (ADR 0074).
    TeamMemberRemoved,
    /// A member's turn started (ADR 0074).
    TurnStarted,
    /// A member's turn ended: completed, failed or stopped (ADR 0074).
    TurnFinished,
    /// A member proposed a hand-off to one or more members (ADR 0074).
    HandoffProposed,
    /// A pending hand-off was decided: by the person, a timer or its expiry (ADR 0074).
    HandoffDecided,
    /// The member that fanned out got its turn with the results (ADR 0074).
    FanIn,
    /// A hand-off went over `maxHandoffs` and was not routed (ADR 0074).
    TeamCapped,
    /// A member asked for a checkpoint, or a preset rule paused the team (ADR 0074).
    TeamCheckpoint,
    /// A model's summary of a range of a thread's events, kept for the team's members (ADR 0074).
    TeamSummary,
    /// A limit held a run: it was deferred to the turn of its window, or stopped mid-run
    /// (`docs/api/limits.md`, [`RunLimitedData`]).
    RunLimited,
    /// A comment on a message was written, resolved, reopened or deleted (`comments`): ids and counts, never
    /// the text.
    CommentChanged,
    /// The thread's memory switch changed (ADR 0091): whether its agent may use the person's notes.
    MemorySwitched,
    /// An agent saved or forgot one of the person's notes in this thread (ADR 0091): the note's id,
    /// never its words.
    MemoryNoted,
    /// What became of a message that waited in a chat of a shared project (ADR 0139).
    MessageWaited,
    /// A person's line in a shared project suggested where their words belong, or the person decided
    /// (ADR 0139): the whole proposal, each time.
    ProjectProposal,
}

impl EventKind {
    /// The wire spelling (also the SSE `event:` name).
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::UserMessage => "user_message",
            EventKind::AgentMessage => "agent_message",
            EventKind::AgentReasoning => "agent_reasoning",
            EventKind::AgentStatus => "agent_status",
            EventKind::Artifact => "artifact",
            EventKind::ThreadState => "thread_state",
            EventKind::Error => "error",
            EventKind::UiSurface => "ui_surface",
            EventKind::UiAction => "ui_action",
            EventKind::CiResult => "ci_result",
            EventKind::CheckResult => "check_result",
            EventKind::Rework => "rework",
            EventKind::JobStarted => "job_started",
            EventKind::UiCatalog => "ui_catalog",
            EventKind::AgentStep => "agent_step",
            EventKind::ThreadTitled => "thread_titled",
            EventKind::ThreadForked => "thread_forked",
            EventKind::ThreadImported => "thread_imported",
            EventKind::ThreadDescribed => "thread_described",
            EventKind::ThreadSuggested => "thread_suggested",
            EventKind::ToolsAttached => "tools_attached",
            EventKind::ToolsDetached => "tools_detached",
            EventKind::AskStarted => "ask_started",
            EventKind::AskFinished => "ask_finished",
            EventKind::ThreadShared => "thread_shared",
            EventKind::ThreadUnshared => "thread_unshared",
            EventKind::ModelUsage => "model_usage",
            EventKind::ModelUsageTotal => "model_usage_total",
            EventKind::ChildSessionOpened => "child_session_opened",
            EventKind::ChildSessionReported => "child_session_reported",
            EventKind::ChildSessionClosed => "child_session_closed",
            EventKind::ChildSessionStartAsked => "child_session_start_asked",
            EventKind::ChildSessionStartEnded => "child_session_start_ended",
            EventKind::ChildSessionCloseAsked => "child_session_close_asked",
            EventKind::ChildSessionState => "child_session_state",
            EventKind::TrustedRequest => "trusted_request",
            EventKind::QuestionsAsked => "questions_asked",
            EventKind::QuestionsAnswered => "questions_answered",
            EventKind::ToolApprovalAsked => "tool_approval_asked",
            EventKind::ToolApprovalAnswered => "tool_approval_answered",
            EventKind::TeamFormed => "team_formed",
            EventKind::TeamMemberAdded => "team_member_added",
            EventKind::TeamMemberRemoved => "team_member_removed",
            EventKind::TurnStarted => "turn_started",
            EventKind::TurnFinished => "turn_finished",
            EventKind::HandoffProposed => "handoff_proposed",
            EventKind::HandoffDecided => "handoff_decided",
            EventKind::FanIn => "fan_in",
            EventKind::TeamCapped => "team_capped",
            EventKind::TeamCheckpoint => "team_checkpoint",
            EventKind::TeamSummary => "team_summary",
            EventKind::RunLimited => "run_limited",
            EventKind::CommentChanged => "comment_changed",
            EventKind::MemorySwitched => "memory_switched",
            EventKind::MemoryNoted => "memory_noted",
            EventKind::MessageWaited => "message_waited",
            EventKind::ProjectProposal => "project_proposal",
        }
    }
}

/// Contract `Actor.type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorType {
    /// A human.
    User,
    /// A delegated agent.
    Agent,
    /// The orchestrator itself.
    System,
}

/// Contract `Actor`: who produced an event.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Actor {
    /// Kind of actor.
    #[serde(rename = "type")]
    pub r#type: ActorType,
    /// User e-mail, agent id, or `orchestrator`.
    pub name: String,
    /// Agent revision that produced the event, when known (ADR 0008 echo).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

impl Actor {
    /// The user actor.
    pub fn user(user: &UserId) -> Self {
        Actor {
            r#type: ActorType::User,
            name: user.to_string(),
            revision: None,
        }
    }

    /// An agent actor, with the revision when known.
    pub fn agent(agent: &AgentId, revision: Option<String>) -> Self {
        Actor {
            r#type: ActorType::Agent,
            name: agent.to_string(),
            revision,
        }
    }

    /// The orchestrator.
    pub fn system() -> Self {
        Actor {
            r#type: ActorType::System,
            name: "orchestrator".to_owned(),
            revision: None,
        }
    }
}

/// Contract `agent_status.status` (mirrors A2A `TaskState`; note the contract spelling
/// `input_required` / `canceled`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    /// Accepted by the agent.
    Submitted,
    /// Being worked on.
    Working,
    /// Waiting for user input.
    InputRequired,
    /// Waiting for the user to authenticate somewhere (A2A `auth-required`). The thread is
    /// blocked and resumable exactly as for [`AgentStatus::InputRequired`]; the detail names
    /// what to authenticate to.
    AuthRequired,
    /// Finished successfully.
    Completed,
    /// Failed.
    Failed,
    /// Cancelled.
    Canceled,
}

/// Which surface a user message came in through (ADR 0019). Closed (ADR 0004): a new surface that
/// speaks for a user adds a variant.
///
/// [`Origin::Agui`] is the default, and the log does not spell it: an event without an `origin`
/// reads as `agui`, so every log written before the field existed reads as it always did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// The chat, over AG-UI (the web, or any AG-UI consumer).
    #[default]
    Agui,
    /// An MCP client (Claude Code, opencode, ...), through the MCP server.
    Mcp,
    /// One of the person's schedules fired (issue #414): the prompt they wrote, sent at the time
    /// they chose. The web labels it.
    Schedule,
}

impl Origin {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::Agui => "agui",
            Origin::Mcp => "mcp",
            Origin::Schedule => "schedule",
        }
    }

    /// Whether this is the default, which the log leaves out.
    pub fn is_default(&self) -> bool {
        *self == Origin::default()
    }

    /// Whether a `user_message` of this origin is the person's own words: what an asked agent is
    /// told the person said ([`PersonSaid`](crate::PersonSaid), ADR 0026 amended 2026-10-17). Both
    /// origins are: the chat is the person, and an MCP client is a program holding the person's
    /// token. A webhook writes no `user_message` (it writes a `ci_result`), so nothing is left out
    /// today; an origin added later that is not a person's is decided here, and the match asks for
    /// it.
    pub const fn is_person(self) -> bool {
        match self {
            Origin::Agui | Origin::Mcp | Origin::Schedule => true,
        }
    }
}

/// How a person's message reached a job that was running when they sent it (ADR 0036). Closed
/// (ADR 0004).
///
/// The **core** decides it and writes it on the `user_message`; a caller never sets it. It is
/// absent on every message that was sent to a thread nothing was running on, and in every log
/// written before the field existed, which therefore reads as it always did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    /// Sent while a job was `queued` or `working`, and no stop was on its way: the message goes
    /// to the running task when its agent can read it there, and after the turn otherwise.
    Steer,
    /// Sent with "Stop & send", or while a stop was on its way (ADR 0036): the running task is
    /// cancelled and the next job starts with the text.
    Interrupt,
    /// Sent in a chat of a shared project while the agent answers somebody else, or while the project is paused
    /// (ADR 0139): the message waits for its turn, and a `message_waited` says what became of it.
    Wait,
}

impl Delivery {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Delivery::Steer => "steer",
            Delivery::Interrupt => "interrupt",
            Delivery::Wait => "wait",
        }
    }
}

/// The start of the idempotency key of every message a GitHub App delivery writes: `github-app:<hook>:<delivery>`.
pub const GITHUB_APP_KEY_PREFIX: &str = "github-app:";

/// What a message of a thread is to the person reading it. Closed.
///
/// A message a person typed is [`MessageKind::User`]. Every other message is [`MessageKind::Background`], and its
/// [`MessageSource`] says where it came from. A client shows a user message as the person's own and a background
/// message discreetly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    /// A message a person typed.
    User,
    /// A message nobody typed in this thread: it has a [`MessageSource`].
    Background,
}

impl MessageKind {
    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            MessageKind::User => "user",
            MessageKind::Background => "background",
        }
    }
}

/// Where a background message came from. Closed: a new source of messages adds a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageSource {
    /// A notification, such as a GitHub delivery.
    Notification,
    /// A message from another actor, such as another agent.
    Actor,
    /// The result of a background task or a sub-agent.
    TaskResult,
}

impl MessageSource {
    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            MessageSource::Notification => "notification",
            MessageSource::Actor => "actor",
            MessageSource::TaskResult => "task_result",
        }
    }
}

/// `data` of a `user_message`.
///
/// `message_id` and `run_id` are set when the message came from a surface that names them (an
/// AG-UI message id and run id); both are absent, never `null`, otherwise. `origin` is absent for
/// a message from the chat (`agui`) and `mcp` for one an MCP client sent. `delivery` is absent
/// unless the message was sent while a job was running ([`Delivery`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserMessageData {
    /// Message text.
    pub text: String,
    /// The id the surface gave this message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    /// The id of the run this message started or continued.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
    /// The surface the message came in through; absent (the default, `agui`) in older logs.
    #[serde(default, skip_serializing_if = "Origin::is_default")]
    pub origin: Origin,
    /// How it reached the running job, when one was running ([`Delivery`]); absent otherwise and
    /// in older logs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<Delivery>,
    /// The agents the person mentioned in `text`, as the composer sent them and the orchestrator
    /// checked them (ADR 0026, `mentions/v1`); omitted when there are none, and in every log
    /// written before the field existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentions: Vec<Mention>,
    /// The typed parts the person sent beside the text (ADR 0128): data and file references,
    /// never bytes. Omitted when there are none, and in every log written before the field
    /// existed. The text stays the person's words only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<crate::MessagePart>,
    /// The access tier this message was sent under (ADR 0061, `access-tier/v1`): how much the agent
    /// may do on its own for it. It is the tier the person named, or, for a message that names
    /// none, the one the application decided (the job's tier for an answer or an MCP message to an
    /// unfinished job, the replaced message's for an edit, the highest tier within the person's role
    /// cap for a person who has one). Omitted when the message was sent under none (a person with
    /// no cap who named none, an agent that lists no tier), and in every log written before the
    /// field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<AccessTier>,
    /// The cap of the person's role on the agent (`max_tier`) when the message could be given no
    /// `tier` because the agent's card offered none then: what the orchestrator's own messages
    /// for this one (a rework, a steer that became a delegation, the action of a surface) are
    /// sent under at most, by the card they are sent to. Omitted for a message that has a `tier`,
    /// for a person with no cap, and in every log written before the field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier_cap: Option<AccessTier>,
    /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
    #[serde(flatten)]
    pub network: crate::NetworkPin,
    /// The interface locale this message was sent with (ADR 0085, `locale/v1`): the BCP 47 tag of
    /// the language the person was reading, as the client named it. It is recorded because **the
    /// log is the state**: a hint that changes the agent's words must be replayable, so a
    /// redelivery carries it, a fork's first message and an edit continue it, and an export shows
    /// what the agent was told. It stays a hint: the interface shows nothing of it (no frame, no
    /// activity), and the agent may ignore it. Omitted when the message named none, and in every
    /// log written before the field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<LocaleHint>,
    /// The model and the reasoning effort this message was sent with (ADR 0086, `model-pick/v1`):
    /// the pick as it was resolved (the message's own over the thread's default) and checked
    /// against the agent's live card. Recorded because **the log is the state**: a redelivery, a
    /// fork's first message and an edit carry it. Omitted when the message named none, and in every
    /// log written before the field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<ModelPick>,
    /// The kind of client the message was sent from, as the edge in front of the orchestrator
    /// stamped it on the request (`x-edge-kind`, [`ClientKind`]): what usage is split by. Only the
    /// kind: the device the edge stamps is personal data and is never written to the log
    /// ([`crate::EdgeClient`]). Omitted for a message that did not come through the edge, for a
    /// kind not in the closed set, and in every log written before the field existed.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::edge_client::lenient_kind"
    )]
    pub client_kind: Option<ClientKind>,
    /// Where a background message came from ([`MessageSource`]); absent for a message a person typed, and in every
    /// log written before the field existed, which [`UserMessageData::source_of`] reads by the actor and the
    /// idempotency key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<MessageSource>,
    /// Where a notification message came from ([`crate::HookOrigin`]): the repository, the number and the kind of
    /// event of the delivery that wrote this message, not of the thread's first trigger. Only a `notification`
    /// message has one; the delivery's body text and its sender are never here. Absent for any other message, and in
    /// every log written before the field existed (a reader derives only what is certain, and no row is rewritten).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<Box<crate::HookOrigin>>,
}

impl UserMessageData {
    /// The source of this message, derived when the log does not say: the one it names, else `notification` for a
    /// message written under a GitHub delivery's `key`, else `actor` for a message whose actor is an agent, else
    /// none (a message a person typed). Nothing is rewritten: an old log reads the same way.
    pub fn source_of(&self, actor: &Actor, key: Option<&str>) -> Option<MessageSource> {
        self.source
            .or_else(|| {
                key.is_some_and(|k| k.starts_with(GITHUB_APP_KEY_PREFIX))
                    .then_some(MessageSource::Notification)
            })
            .or_else(|| (actor.r#type == ActorType::Agent).then_some(MessageSource::Actor))
    }

    /// The kind of this message: `background` when it has a source, else `user`.
    pub fn kind_of(&self, actor: &Actor, key: Option<&str>) -> MessageKind {
        if self.source_of(actor, key).is_some() {
            MessageKind::Background
        } else {
            MessageKind::User
        }
    }

    /// A message from the chat with no surface-assigned ids.
    pub fn new(text: impl Into<String>) -> Self {
        UserMessageData {
            text: text.into(),
            message_id: None,
            run_id: None,
            origin: Origin::default(),
            delivery: None,
            mentions: Vec::new(),
            parts: Vec::new(),
            tier: None,
            tier_cap: None,
            network: crate::NetworkPin::default(),
            locale: None,
            pick: None,
            client_kind: None,
            source: None,
            hook: None,
        }
    }
}

/// What an agent's words are for within its turn (ADR 0031).
///
/// The adapter reads it off the A2A status the text came in: words stated on a `working` status
/// are said while the agent is still going (the sentence before a tool call), and words stated
/// on a status that ends the turn (`completed`, `input_required`, `auth_required`) are what the
/// turn ends with. A message that came as a plain A2A `Message` says nothing about it, and the
/// field is absent (as in every log written before it existed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessagePurpose {
    /// Working text: said while the agent works, before a tool call or between steps.
    Working,
    /// The turn's answer: the words that end the turn.
    Answer,
}

impl MessagePurpose {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            MessagePurpose::Working => "working",
            MessagePurpose::Answer => "answer",
        }
    }
}

/// How an answer was announced, when it was not by the status that ends the turn (ADR 0031).
///
/// Written by the `turn_output` thread tool ([`Input::Answer`](crate::Input::Answer)): an agent
/// that announces its answer and goes on working. It is a closed enum, so a new way is a new
/// variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerVia {
    /// The agent called the `turn_output` thread tool.
    TurnOutput,
}

impl AnswerVia {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            AnswerVia::TurnOutput => "turn_output",
        }
    }
}

/// `data` of an `agent_message`.
///
/// `purpose` and `via` are absent when nothing says (a plain A2A `Message`, and every log written
/// before ADR 0031), never `null`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMessageData {
    /// Message text.
    pub text: String,
    /// Stable message id (a partial is replaced by the next message with the same id).
    pub message_id: String,
    /// `false` for a streamed partial.
    #[serde(rename = "final")]
    pub is_final: bool,
    /// What the words are for in the turn, when the agent's protocol says ([`MessagePurpose`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<MessagePurpose>,
    /// How an answer was announced, when it was not by the turn's last status ([`AnswerVia`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<AnswerVia>,
    /// The agent was stopped while it wrote this: the words are the reply's beginning, not all of
    /// it. Absent when `false`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
}

impl AgentMessageData {
    /// A final message that says nothing about its purpose: what a plain A2A `Message` is.
    pub fn plain(message_id: impl Into<String>, text: impl Into<String>) -> Self {
        AgentMessageData {
            text: text.into(),
            message_id: message_id.into(),
            is_final: true,
            purpose: None,
            via: None,
            stopped: false,
        }
    }
}

/// `data` of an `agent_status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStatusData {
    /// The status.
    pub status: AgentStatus,
    /// Detail text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// The access tier the agent says it works under (ADR 0061, `access-tier/v1`): the echo in
    /// the task's metadata, as the agent sent it. Recorded, never compared with what was asked.
    /// Omitted when the agent did not echo one, in every log written before the field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<AccessTier>,
    /// The network tier the agent says it works under (ADR 0062, `network-tier/v1`), as for `tier`.
    #[serde(
        rename = "networkTier",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub network_tier: Option<crate::NetworkTier>,
}

/// `data` of an `artifact`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactData {
    /// Artifact name.
    pub name: String,
    /// Media type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    /// Location.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uri: Option<String>,
    /// Inline text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The file this artifact is, when an agent handed one over and the artifact store kept it
    /// (ADR 0032). Then `mime_type` is the type the worker sniffed, and the bytes are in the store,
    /// never in the log. Absent for an artifact of text or a link, and for a file that was refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<FileRef>,
}

/// A file kept in the artifact store, as the log refers to it (ADR 0032): the content's hash (the
/// second half of the store's key `threads/<thread>/<sha256>`, the thread being the event's), its
/// size and the name the agent gave it. A decision reads this, never the bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRef {
    /// The SHA-256 of the content, 64 lowercase hexadecimal digits.
    pub sha256: String,
    /// The size in bytes.
    pub size: u64,
    /// The file's name as the agent gave it, cleaned of path parts and control characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
}

impl FileRef {
    /// Where the file is served, relative to the API's origin
    /// (`GET /api/threads/{threadId}/artifacts/{sha256}`, ADR 0032): the `href` of the projected
    /// artifact. The thread is the event's.
    pub fn href(&self, thread: crate::ThreadId) -> String {
        format!("/api/threads/{thread}/artifacts/{}", self.sha256)
    }
}

/// How much of a kept file a person can look at without downloading it (ADR 0032, decision 8 and
/// 10): the types the API serves inline. Everything else is an attachment only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preview {
    /// An image: png, jpeg, gif, webp or svg (the API sanitizes an SVG).
    Image,
    /// Plain text: `text/plain` or `application/json`.
    Text,
}

impl Preview {
    /// The preview of `media_type` (a lower-case `type/subtype` as the worker kept it), or `None`
    /// when the file is an attachment only.
    pub fn of(media_type: &str) -> Option<Preview> {
        match media_type {
            "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/svg+xml" => {
                Some(Preview::Image)
            }
            "text/plain" | "application/json" => Some(Preview::Text),
            _ => None,
        }
    }

    /// The word the projection uses (`vymalo.artifact.preview`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Preview::Image => "image",
            Preview::Text => "text",
        }
    }
}

/// `data` of a `thread_state`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadStateData {
    /// The state the thread entered.
    pub state: ThreadState,
}

/// `data` of an `error`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorData {
    /// What went wrong.
    pub message: String,
    /// Whether retrying (e.g. sending another message) can help.
    pub retryable: bool,
}

/// The round of a child session a job follows, on the `job_started` that starts it (ADR 0072).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobRound {
    /// The round's number, from 1.
    pub number: u32,
    /// Who started the round, when the agent said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<SessionBy>,
}

/// `data` of a `job_started`: the thread's next job began (ADR 0020). The first job of a thread
/// has no such event; it starts with the thread, except a child thread's first job, which is a
/// round the orchestrator follows (`round`, ADR 0072) and says so with a `job_started` of job 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobStartedData {
    /// The number of the job that started, from 2 (1 for a child's first round).
    pub job: u32,
    /// The round of a child session this job follows without having sent it (ADR 0072); absent
    /// for a job a message started, and in every log written before the member existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<JobRound>,
}

/// The kind-specific payload of an event (contract `EventData`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventBody {
    /// See [`UserMessageData`].
    UserMessage(UserMessageData),
    /// See [`AgentMessageData`].
    AgentMessage(AgentMessageData),
    /// See [`AgentReasoningData`].
    AgentReasoning(AgentReasoningData),
    /// See [`AgentStatusData`].
    AgentStatus(AgentStatusData),
    /// See [`ArtifactData`].
    Artifact(ArtifactData),
    /// See [`ThreadStateData`].
    ThreadState(ThreadStateData),
    /// See [`ErrorData`].
    Error(ErrorData),
    /// See [`UiSurfaceData`].
    UiSurface(UiSurfaceData),
    /// See [`UiActionData`].
    UiAction(UiActionData),
    /// See [`CiReport`].
    CiResult(CiReport),
    /// See [`CheckResult`].
    CheckResult(CheckResult),
    /// See [`ReworkData`].
    Rework(ReworkData),
    /// See [`JobStartedData`].
    JobStarted(JobStartedData),
    /// See [`UiCatalogData`].
    UiCatalog(UiCatalogData),
    /// See [`AgentStepData`].
    AgentStep(AgentStepData),
    /// See [`ThreadTitledData`].
    ThreadTitled(ThreadTitledData),
    /// See [`ThreadForkedData`].
    ThreadForked(ThreadForkedData),
    /// See [`ThreadImportedData`].
    ThreadImported(ThreadImportedData),
    /// See [`ThreadDescribedData`].
    ThreadDescribed(ThreadDescribedData),
    /// See [`ThreadSuggestedData`].
    ThreadSuggested(crate::suggestions::ThreadSuggestedData),
    /// See [`ToolsData`].
    ToolsAttached(ToolsData),
    /// See [`ToolsData`].
    ToolsDetached(ToolsData),
    /// See [`AskStartedData`].
    AskStarted(AskStartedData),
    /// See [`AskFinishedData`].
    AskFinished(AskFinishedData),
    /// See [`ThreadSharedData`].
    ThreadShared(ThreadSharedData),
    /// See [`ThreadUnsharedData`].
    ThreadUnshared(ThreadUnsharedData),
    /// See [`ModelUsageData`]; boxed, because it is the largest payload and every event in memory
    /// would be as large.
    ModelUsage(Box<ModelUsageData>),
    /// See [`ModelUsageTotalData`].
    ModelUsageTotal(ModelUsageTotalData),
    /// See [`ChildSessionOpenedData`].
    ChildSessionOpened(ChildSessionOpenedData),
    /// See [`ChildSessionReportedData`].
    ChildSessionReported(ChildSessionReportedData),
    /// See [`ChildSessionClosedData`].
    ChildSessionClosed(ChildSessionClosedData),
    /// See [`ChildSessionStartAskedData`].
    ChildSessionStartAsked(ChildSessionStartAskedData),
    /// See [`ChildSessionStartEndedData`].
    ChildSessionStartEnded(ChildSessionStartEndedData),
    /// See [`ChildSessionCloseAskedData`].
    ChildSessionCloseAsked(ChildSessionCloseAskedData),
    /// See [`ChildSessionStateData`].
    ChildSessionState(ChildSessionStateData),
    /// See [`TrustedRequestData`].
    TrustedRequest(TrustedRequestData),
    /// See [`QuestionsAskedData`].
    QuestionsAsked(QuestionsAskedData),
    /// See [`QuestionsAnsweredData`].
    QuestionsAnswered(QuestionsAnsweredData),
    /// See [`ToolApprovalAsked`].
    ToolApprovalAsked(ToolApprovalAsked),
    /// See [`ToolApprovalAnswered`].
    ToolApprovalAnswered(ToolApprovalAnswered),
    /// See [`TeamFormedData`].
    TeamFormed(TeamFormedData),
    /// See [`TeamMemberAddedData`].
    TeamMemberAdded(TeamMemberAddedData),
    /// See [`TeamMemberRemovedData`].
    TeamMemberRemoved(TeamMemberRemovedData),
    /// See [`TurnStartedData`].
    TurnStarted(TurnStartedData),
    /// See [`TurnFinishedData`].
    TurnFinished(TurnFinishedData),
    /// See [`HandoffProposedData`].
    HandoffProposed(HandoffProposedData),
    /// See [`HandoffDecidedData`].
    HandoffDecided(HandoffDecidedData),
    /// See [`FanInData`].
    FanIn(FanInData),
    /// See [`TeamCappedData`].
    TeamCapped(TeamCappedData),
    /// See [`RunLimitedData`].
    RunLimited(crate::run_limit::RunLimitedData),
    /// See [`CommentChangedData`](crate::CommentChangedData).
    CommentChanged(crate::comment::CommentChangedData),
    /// See [`MemorySwitchedData`](crate::MemorySwitchedData).
    MemorySwitched(crate::memory::MemorySwitchedData),
    /// See [`MemoryNotedData`](crate::MemoryNotedData).
    MemoryNoted(crate::memory::MemoryNotedData),
    /// See [`MessageWaitedData`](crate::MessageWaitedData).
    MessageWaited(crate::project_chat::MessageWaitedData),
    /// See [`ProjectProposal`](crate::ProjectProposal).
    ProjectProposal(crate::project_line::ProjectProposal),
    /// See [`TeamCheckpointData`].
    TeamCheckpoint(TeamCheckpointData),
    /// See [`TeamSummaryData`].
    TeamSummary(TeamSummaryData),
}

impl EventBody {
    /// This body without what a person said in it, for one whose account is erased while other people keep the
    /// conversation (ADR 0139): the event stays, so the log has no gap. `None` when it holds no words of theirs.
    pub fn without_words(&self) -> Option<EventBody> {
        match self {
            EventBody::UserMessage(said) => Some(EventBody::UserMessage(UserMessageData {
                text: String::new(),
                mentions: Vec::new(),
                parts: Vec::new(),
                ..said.clone()
            })),
            EventBody::UiAction(action) => Some(EventBody::UiAction(UiActionData {
                context: serde_json::Map::new(),
                ..action.clone()
            })),
            EventBody::QuestionsAnswered(answered) => {
                Some(EventBody::QuestionsAnswered(crate::QuestionsAnsweredData {
                    answers: adam_questions::Answers {
                        ask_id: answered.ask_id.clone(),
                        ..adam_questions::Answers::default()
                    },
                    ..answered.clone()
                }))
            }
            EventBody::ThreadImported(said) => {
                Some(EventBody::ThreadImported(said.without_words()))
            }
            EventBody::ThreadTitled(titled) if titled.source == crate::TitledBy::User => {
                Some(EventBody::ThreadTitled(ThreadTitledData {
                    title: String::new(),
                    source: titled.source,
                }))
            }
            // the reason of a refusal is typed by the person
            EventBody::ToolApprovalAnswered(answered)
                if matches!(
                    answered.decision,
                    crate::ToolApprovalDecision::Refuse { reason: Some(_) }
                ) =>
            {
                Some(EventBody::ToolApprovalAnswered(
                    crate::ToolApprovalAnswered {
                        decision: crate::ToolApprovalDecision::Refuse { reason: None },
                        ..answered.clone()
                    },
                ))
            }
            _ => None,
        }
    }

    /// The kind tag of this body.
    pub fn kind(&self) -> EventKind {
        match self {
            EventBody::UserMessage(_) => EventKind::UserMessage,
            EventBody::AgentMessage(_) => EventKind::AgentMessage,
            EventBody::AgentReasoning(_) => EventKind::AgentReasoning,
            EventBody::AgentStatus(_) => EventKind::AgentStatus,
            EventBody::Artifact(_) => EventKind::Artifact,
            EventBody::ThreadState(_) => EventKind::ThreadState,
            EventBody::Error(_) => EventKind::Error,
            EventBody::UiSurface(_) => EventKind::UiSurface,
            EventBody::UiAction(_) => EventKind::UiAction,
            EventBody::CiResult(_) => EventKind::CiResult,
            EventBody::CheckResult(_) => EventKind::CheckResult,
            EventBody::Rework(_) => EventKind::Rework,
            EventBody::JobStarted(_) => EventKind::JobStarted,
            EventBody::UiCatalog(_) => EventKind::UiCatalog,
            EventBody::AgentStep(_) => EventKind::AgentStep,
            EventBody::ThreadTitled(_) => EventKind::ThreadTitled,
            EventBody::ThreadForked(_) => EventKind::ThreadForked,
            EventBody::ThreadImported(_) => EventKind::ThreadImported,
            EventBody::ThreadDescribed(_) => EventKind::ThreadDescribed,
            EventBody::ThreadSuggested(_) => EventKind::ThreadSuggested,
            EventBody::ToolsAttached(_) => EventKind::ToolsAttached,
            EventBody::ToolsDetached(_) => EventKind::ToolsDetached,
            EventBody::AskStarted(_) => EventKind::AskStarted,
            EventBody::AskFinished(_) => EventKind::AskFinished,
            EventBody::ThreadShared(_) => EventKind::ThreadShared,
            EventBody::ThreadUnshared(_) => EventKind::ThreadUnshared,
            EventBody::ModelUsage(_) => EventKind::ModelUsage,
            EventBody::ModelUsageTotal(_) => EventKind::ModelUsageTotal,
            EventBody::ChildSessionOpened(_) => EventKind::ChildSessionOpened,
            EventBody::ChildSessionReported(_) => EventKind::ChildSessionReported,
            EventBody::ChildSessionClosed(_) => EventKind::ChildSessionClosed,
            EventBody::ChildSessionStartAsked(_) => EventKind::ChildSessionStartAsked,
            EventBody::ChildSessionStartEnded(_) => EventKind::ChildSessionStartEnded,
            EventBody::ChildSessionCloseAsked(_) => EventKind::ChildSessionCloseAsked,
            EventBody::ChildSessionState(_) => EventKind::ChildSessionState,
            EventBody::TrustedRequest(_) => EventKind::TrustedRequest,
            EventBody::QuestionsAsked(_) => EventKind::QuestionsAsked,
            EventBody::QuestionsAnswered(_) => EventKind::QuestionsAnswered,
            EventBody::ToolApprovalAsked(_) => EventKind::ToolApprovalAsked,
            EventBody::ToolApprovalAnswered(_) => EventKind::ToolApprovalAnswered,
            EventBody::TeamFormed(_) => EventKind::TeamFormed,
            EventBody::TeamMemberAdded(_) => EventKind::TeamMemberAdded,
            EventBody::TeamMemberRemoved(_) => EventKind::TeamMemberRemoved,
            EventBody::TurnStarted(_) => EventKind::TurnStarted,
            EventBody::TurnFinished(_) => EventKind::TurnFinished,
            EventBody::HandoffProposed(_) => EventKind::HandoffProposed,
            EventBody::HandoffDecided(_) => EventKind::HandoffDecided,
            EventBody::FanIn(_) => EventKind::FanIn,
            EventBody::TeamCapped(_) => EventKind::TeamCapped,
            EventBody::TeamCheckpoint(_) => EventKind::TeamCheckpoint,
            EventBody::TeamSummary(_) => EventKind::TeamSummary,
            EventBody::RunLimited(_) => EventKind::RunLimited,
            EventBody::CommentChanged(_) => EventKind::CommentChanged,
            EventBody::MemorySwitched(_) => EventKind::MemorySwitched,
            EventBody::MemoryNoted(_) => EventKind::MemoryNoted,
            EventBody::MessageWaited(_) => EventKind::MessageWaited,
            EventBody::ProjectProposal(_) => EventKind::ProjectProposal,
        }
    }

    /// The `data` JSON object. Optional fields are omitted, never `null`.
    pub fn data_value(&self) -> Value {
        let value = match self {
            EventBody::UserMessage(d) => serde_json::to_value(d),
            EventBody::AgentMessage(d) => serde_json::to_value(d),
            EventBody::AgentReasoning(d) => serde_json::to_value(d),
            EventBody::AgentStatus(d) => serde_json::to_value(d),
            EventBody::Artifact(d) => serde_json::to_value(d),
            EventBody::ThreadState(d) => serde_json::to_value(d),
            EventBody::Error(d) => serde_json::to_value(d),
            EventBody::UiSurface(d) => serde_json::to_value(d),
            EventBody::UiAction(d) => serde_json::to_value(d),
            EventBody::CiResult(d) => serde_json::to_value(d),
            EventBody::CheckResult(d) => serde_json::to_value(d),
            EventBody::Rework(d) => serde_json::to_value(d),
            EventBody::JobStarted(d) => serde_json::to_value(d),
            EventBody::UiCatalog(d) => serde_json::to_value(d),
            EventBody::AgentStep(d) => serde_json::to_value(d),
            EventBody::ThreadTitled(d) => serde_json::to_value(d),
            EventBody::ThreadForked(d) => serde_json::to_value(d),
            EventBody::ThreadImported(d) => serde_json::to_value(d),
            EventBody::ThreadDescribed(d) => serde_json::to_value(d),
            EventBody::ThreadSuggested(d) => serde_json::to_value(d),
            EventBody::ToolsAttached(d) => serde_json::to_value(d),
            EventBody::ToolsDetached(d) => serde_json::to_value(d),
            EventBody::AskStarted(d) => serde_json::to_value(d),
            EventBody::AskFinished(d) => serde_json::to_value(d),
            EventBody::ThreadShared(d) => serde_json::to_value(d),
            EventBody::ThreadUnshared(d) => serde_json::to_value(d),
            EventBody::ModelUsage(d) => serde_json::to_value(d),
            EventBody::ModelUsageTotal(d) => serde_json::to_value(d),
            EventBody::ChildSessionOpened(d) => serde_json::to_value(d),
            EventBody::ChildSessionReported(d) => serde_json::to_value(d),
            EventBody::ChildSessionClosed(d) => serde_json::to_value(d),
            EventBody::ChildSessionStartAsked(d) => serde_json::to_value(d),
            EventBody::ChildSessionStartEnded(d) => serde_json::to_value(d),
            EventBody::ChildSessionCloseAsked(d) => serde_json::to_value(d),
            EventBody::ChildSessionState(d) => serde_json::to_value(d),
            EventBody::TrustedRequest(d) => serde_json::to_value(d),
            EventBody::QuestionsAsked(d) => serde_json::to_value(d),
            EventBody::QuestionsAnswered(d) => serde_json::to_value(d),
            EventBody::ToolApprovalAsked(d) => serde_json::to_value(d),
            EventBody::ToolApprovalAnswered(d) => serde_json::to_value(d),
            EventBody::TeamFormed(d) => serde_json::to_value(d),
            EventBody::TeamMemberAdded(d) => serde_json::to_value(d),
            EventBody::TeamMemberRemoved(d) => serde_json::to_value(d),
            EventBody::TurnStarted(d) => serde_json::to_value(d),
            EventBody::TurnFinished(d) => serde_json::to_value(d),
            EventBody::HandoffProposed(d) => serde_json::to_value(d),
            EventBody::HandoffDecided(d) => serde_json::to_value(d),
            EventBody::FanIn(d) => serde_json::to_value(d),
            EventBody::TeamCapped(d) => serde_json::to_value(d),
            EventBody::TeamCheckpoint(d) => serde_json::to_value(d),
            EventBody::TeamSummary(d) => serde_json::to_value(d),
            EventBody::RunLimited(d) => serde_json::to_value(d),
            EventBody::CommentChanged(d) => serde_json::to_value(d),
            EventBody::MemorySwitched(d) => serde_json::to_value(d),
            EventBody::MemoryNoted(d) => serde_json::to_value(d),
            EventBody::MessageWaited(d) => serde_json::to_value(d),
            EventBody::ProjectProposal(d) => serde_json::to_value(d),
        };
        // Plain structs of strings/bools/enums always serialise.
        value.unwrap_or(Value::Null)
    }

    /// Rebuilds a body from its kind and `data` (used when reading the log back).
    pub fn from_parts(kind: EventKind, data: Value) -> Result<Self, serde_json::Error> {
        Ok(match kind {
            EventKind::UserMessage => EventBody::UserMessage(serde_json::from_value(data)?),
            EventKind::AgentMessage => EventBody::AgentMessage(serde_json::from_value(data)?),
            EventKind::AgentReasoning => EventBody::AgentReasoning(serde_json::from_value(data)?),
            EventKind::AgentStatus => EventBody::AgentStatus(serde_json::from_value(data)?),
            EventKind::Artifact => EventBody::Artifact(serde_json::from_value(data)?),
            EventKind::ThreadState => EventBody::ThreadState(serde_json::from_value(data)?),
            EventKind::Error => EventBody::Error(serde_json::from_value(data)?),
            EventKind::UiSurface => EventBody::UiSurface(serde_json::from_value(data)?),
            EventKind::UiAction => EventBody::UiAction(serde_json::from_value(data)?),
            EventKind::CiResult => EventBody::CiResult(serde_json::from_value(data)?),
            EventKind::CheckResult => EventBody::CheckResult(serde_json::from_value(data)?),
            EventKind::Rework => EventBody::Rework(serde_json::from_value(data)?),
            EventKind::JobStarted => EventBody::JobStarted(serde_json::from_value(data)?),
            EventKind::UiCatalog => EventBody::UiCatalog(serde_json::from_value(data)?),
            EventKind::AgentStep => EventBody::AgentStep(serde_json::from_value(data)?),
            EventKind::ThreadTitled => EventBody::ThreadTitled(serde_json::from_value(data)?),
            EventKind::ThreadForked => EventBody::ThreadForked(serde_json::from_value(data)?),
            EventKind::ThreadImported => EventBody::ThreadImported(serde_json::from_value(data)?),
            EventKind::ThreadDescribed => EventBody::ThreadDescribed(serde_json::from_value(data)?),
            EventKind::ThreadSuggested => EventBody::ThreadSuggested(serde_json::from_value(data)?),
            EventKind::ToolsAttached => EventBody::ToolsAttached(serde_json::from_value(data)?),
            EventKind::ToolsDetached => EventBody::ToolsDetached(serde_json::from_value(data)?),
            EventKind::AskStarted => EventBody::AskStarted(serde_json::from_value(data)?),
            EventKind::AskFinished => EventBody::AskFinished(serde_json::from_value(data)?),
            EventKind::ThreadShared => EventBody::ThreadShared(serde_json::from_value(data)?),
            EventKind::ThreadUnshared => EventBody::ThreadUnshared(serde_json::from_value(data)?),
            EventKind::ModelUsage => EventBody::ModelUsage(serde_json::from_value(data)?),
            EventKind::ModelUsageTotal => EventBody::ModelUsageTotal(serde_json::from_value(data)?),
            EventKind::ChildSessionOpened => {
                EventBody::ChildSessionOpened(serde_json::from_value(data)?)
            }
            EventKind::ChildSessionReported => {
                EventBody::ChildSessionReported(serde_json::from_value(data)?)
            }
            EventKind::ChildSessionClosed => {
                EventBody::ChildSessionClosed(serde_json::from_value(data)?)
            }
            EventKind::ChildSessionStartAsked => {
                EventBody::ChildSessionStartAsked(serde_json::from_value(data)?)
            }
            EventKind::ChildSessionStartEnded => {
                EventBody::ChildSessionStartEnded(serde_json::from_value(data)?)
            }
            EventKind::ChildSessionCloseAsked => {
                EventBody::ChildSessionCloseAsked(serde_json::from_value(data)?)
            }
            EventKind::ChildSessionState => {
                EventBody::ChildSessionState(serde_json::from_value(data)?)
            }
            EventKind::TrustedRequest => EventBody::TrustedRequest(serde_json::from_value(data)?),
            EventKind::QuestionsAsked => EventBody::QuestionsAsked(serde_json::from_value(data)?),
            EventKind::QuestionsAnswered => {
                EventBody::QuestionsAnswered(serde_json::from_value(data)?)
            }
            EventKind::ToolApprovalAsked => {
                EventBody::ToolApprovalAsked(serde_json::from_value(data)?)
            }
            EventKind::ToolApprovalAnswered => {
                EventBody::ToolApprovalAnswered(serde_json::from_value(data)?)
            }
            EventKind::TeamFormed => EventBody::TeamFormed(serde_json::from_value(data)?),
            EventKind::TeamMemberAdded => EventBody::TeamMemberAdded(serde_json::from_value(data)?),
            EventKind::TeamMemberRemoved => {
                EventBody::TeamMemberRemoved(serde_json::from_value(data)?)
            }
            EventKind::TurnStarted => EventBody::TurnStarted(serde_json::from_value(data)?),
            EventKind::TurnFinished => EventBody::TurnFinished(serde_json::from_value(data)?),
            EventKind::HandoffProposed => EventBody::HandoffProposed(serde_json::from_value(data)?),
            EventKind::HandoffDecided => EventBody::HandoffDecided(serde_json::from_value(data)?),
            EventKind::FanIn => EventBody::FanIn(serde_json::from_value(data)?),
            EventKind::TeamCapped => EventBody::TeamCapped(serde_json::from_value(data)?),
            EventKind::TeamCheckpoint => EventBody::TeamCheckpoint(serde_json::from_value(data)?),
            EventKind::TeamSummary => EventBody::TeamSummary(serde_json::from_value(data)?),
            EventKind::RunLimited => EventBody::RunLimited(serde_json::from_value(data)?),
            EventKind::CommentChanged => EventBody::CommentChanged(serde_json::from_value(data)?),
            EventKind::MemorySwitched => EventBody::MemorySwitched(serde_json::from_value(data)?),
            EventKind::MemoryNoted => EventBody::MemoryNoted(serde_json::from_value(data)?),
            EventKind::MessageWaited => EventBody::MessageWaited(serde_json::from_value(data)?),
            EventKind::ProjectProposal => EventBody::ProjectProposal(serde_json::from_value(data)?),
        })
    }
}

/// One entry of a thread's append-only event log (contract `Event`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Strictly increasing within a thread, starting at 1.
    pub seq: i64,
    /// Owning thread.
    pub thread_id: ThreadId,
    /// When the event was recorded.
    pub at: Timestamp,
    /// Who produced it.
    pub actor: Actor,
    /// The payload.
    pub body: EventBody,
}

impl Event {
    /// The kind tag.
    pub fn kind(&self) -> EventKind {
        self.body.kind()
    }
}

/// Exact wire shape `{seq, threadId, at, kind, actor, data}`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventWire {
    seq: i64,
    thread_id: ThreadId,
    at: Timestamp,
    kind: EventKind,
    actor: Actor,
    data: Value,
}

impl Serialize for Event {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        EventWire {
            seq: self.seq,
            thread_id: self.thread_id,
            at: self.at,
            kind: self.body.kind(),
            actor: self.actor.clone(),
            data: self.body.data_value(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Event {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = EventWire::deserialize(deserializer)?;
        let body = EventBody::from_parts(wire.kind, wire.data).map_err(serde::de::Error::custom)?;
        Ok(Event {
            seq: wire.seq,
            thread_id: wire.thread_id,
            at: wire.at,
            actor: wire.actor,
            body,
        })
    }
}
