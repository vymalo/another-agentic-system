//! The orchestrator as a library in an application (ADR 0076 decision 4): a composition root that
//! wires [`orch_app::App`] and its dispatcher to the SQLite thread store, with no HTTP server and no
//! `axum`, and offers the chat API's operations and the AG-UI projection as Rust calls.
//!
//! ```no_run
//! use orch_app::AgentDirectory;
//! use orch_core::{AgentId, UserId};
//! use orch_embed::Embedded;
//! use orch_ports::AgentEndpoint;
//!
//! # async fn run<A: orch_ports::AgentClient>(
//! #     agents: A,
//! #     directory: AgentDirectory,
//! # ) -> Result<(), Box<dyn std::error::Error>> {
//! let embed = Embedded::open("orch.sqlite", UserId::new("me@example.com"), directory, agents).await?;
//! let thread = embed
//!     .create_thread(&AgentId::new("helper"), "hello")
//!     .await?;
//! let events = embed.collect_agui(thread.id).await?;
//! # Ok(())
//! # }
//! ```
//!
//! # What it composes
//!
//! | Port | Adapter here |
//! |---|---|
//! | `ThreadStore` (and `UsageLedger`, `ThreadSearch`, `PromptStore`, `UserToolServerStore`, `PendingAuthorizations`) | [`orch_store_sqlite::SqliteStore`] |
//! | `Wakeup` | [`orch_store_sqlite::SqliteWakeup`], in process |
//! | `AgentClient` | the caller's, generic ([`orch_ports::AgentClient`]) |
//! | `AgentRegistry` | the static [`orch_app::AgentDirectory`] the caller gives |
//! | `Clock`, `IdGen` | the system clock and UUIDv7 ids |
//! | `ChatModel` | the application's, through [`EmbedPorts`]; none by default: titles are the first words of the messages and no description task runs |
//! | `Authenticator` | [`orch_ports::RefuseAll`]: the application states the person, and no bearer is checked in process |
//! | `ArtifactStore` | none |
//! | `UserToolPorts` | off |
//! | `PersonFiles` | none: the application's own, through [`EmbedPorts::files`] (ADR 0128, amended) |
//!
//! It does not reimplement the application: a thread is created and a message submitted through
//! [`orch_app::App`], the dispatcher is [`orch_app::Dispatcher`], and the AG-UI stream folds the log
//! with [`orch_agui_projection::Projector`]. What it does not build yet is ADR 0076's local agent
//! adapter (slice E4: adam in process on adam's SQLite store), the application's title model, its
//! secret store and its filesystem artifact store.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::Arc;

use bytes::Bytes;
use futures::stream::{BoxStream, StreamExt};
use orch_agui_projection::{Audience, ChildMeta, Frame, LiveOverlay, Projector, ThreadMeta};
use orch_agui_proto as agui;
pub use orch_app::PersonFile;
use orch_app::{
    AgentDirectory, App, AppConfig, AppError, ApplyOutcome, Creation, Dispatcher, DispatcherConfig,
    FeedItem, GateError, Inbound, NewThread, TaskSettings,
};
use orch_core::client_version::ClientVersion;
use orch_core::{
    AgentId, AgentTarget, Event, EventKind, Input, MessagePart, ModelPick, Origin, TaskKind,
    ThreadId, ThreadRecord, ToolApprovalDecision, UserId,
};
use orch_ports::{
    AgentClient, ArtifactMeta, ArtifactStore, ChatModel, IdGen, NoArtifacts, NoModel,
    NoPersonFiles, NoUserTools, PersonFiles, PortSet, RefuseAll, SystemClock, UserToolPorts,
    UuidV7Ids,
};
use orch_store_sqlite::{SqliteStore, SqliteWakeup};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// `CUSTOM` name of the event that says the application's limit is reached (status 402 of the
/// cloud adapter). The value is `{status: 402, code, message}`. A client that does not know it
/// loses nothing else: it is not part of the message sequence.
pub const CUSTOM_LIMIT_REACHED: &str = "vymalo.limit_reached";

/// Why an application refuses to start work: its person has used what they may use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limit {
    /// A stable, machine-readable code the application matches on.
    pub code: String,
    /// What the person is told.
    pub message: String,
}

impl Limit {
    /// The AG-UI event that says it: one `CUSTOM` named [`CUSTOM_LIMIT_REACHED`].
    pub fn event(&self) -> agui::Event {
        agui::CustomEvent::new(
            CUSTOM_LIMIT_REACHED,
            serde_json::json!({"status": 402, "code": self.code, "message": self.message}),
        )
        .into()
    }
}

/// Decides, before work starts, whether the person may start it. The application implements it
/// (what is allowed is its own); the default allows everything.
pub trait Admission: std::fmt::Debug + Send + Sync {
    /// `Ok` to go on, or the [`Limit`] that stops it.
    ///
    /// # Errors
    /// The limit the person has reached.
    fn admit(&self, person: &UserId) -> Result<(), Limit>;
}

/// Events read per page when a whole thread is read or streamed.
const PAGE: u32 = 500;

/// The ports of an embedded application: SQLite, the caller's agent client and, unless the caller
/// supplies them through [`EmbedPorts`], no model, no artifact store and no servers of the person's
/// own. There is never an authenticator.
pub type Stack<A, M = NoModel, X = NoArtifacts, T = NoUserTools, F = NoPersonFiles> = PortSet<
    SqliteStore,
    SqliteWakeup,
    A,
    SystemClock,
    UuidV7Ids,
    M,
    orch_ports::FixedRegistry,
    RefuseAll,
    X,
    T,
    F,
>;

/// The application an [`Embedded`] holds, shared with its dispatcher.
pub type SharedApp<A, M = NoModel, X = NoArtifacts, T = NoUserTools, F = NoPersonFiles> =
    Arc<App<Stack<A, M, X, T, F>>>;

/// The application's own pieces, handed to [`Embedded::open_with`] through ports that already exist.
///
/// Each field defaults to the refusing port, so `EmbedPorts::default()` is what [`Embedded::open`]
/// builds. The secret store enters through `user_tools`: the application builds the bundle over its
/// own `SecretStore` with `orch-credential-broker` (this crate does not depend on it, nor on
/// `axum`), and hands it here.
#[derive(Debug, Clone)]
pub struct EmbedPorts<M = NoModel, X = NoArtifacts, T = NoUserTools, F = NoPersonFiles> {
    /// The model client the orchestrator asks for thread titles and descriptions (the app's
    /// gateway credentials live behind it).
    pub model: M,
    /// The file store behind the files agents hand over.
    pub artifacts: X,
    /// The person's own MCP servers and the credentials kept for them.
    pub user_tools: T,
    /// The utility tasks (titles, descriptions) that ask `model`. Empty by default: a task that is
    /// absent is off and the model is never asked (ADR 0035).
    pub tasks: BTreeMap<TaskKind, TaskSettings>,
    /// The lowest application version served (`server.minClientVersion` of a deployment): an
    /// operation made by a client that states a lower version, or none, is refused with
    /// [`EmbedError::ClientUpdateRequired`]. `None`: no gate.
    pub min_client_version: Option<ClientVersion>,
    /// Asked before a thread is created or a message is posted. `None`: always allowed.
    pub admission: Option<Arc<dyn Admission>>,
    /// Where the files a person attaches to a message are kept (ADR 0128, amended): the
    /// application's own adapter, such as a directory on the device. [`NoPersonFiles`] by default:
    /// no file can be attached, and a message with data parts only is still taken.
    pub files: F,
}

impl Default for EmbedPorts {
    fn default() -> Self {
        EmbedPorts {
            model: NoModel,
            artifacts: NoArtifacts,
            user_tools: NoUserTools::off(),
            tasks: BTreeMap::new(),
            min_client_version: None,
            admission: None,
            files: NoPersonFiles,
        }
    }
}

/// What an embedded orchestrator failed to do.
#[derive(Debug, thiserror::Error)]
pub enum EmbedError {
    /// The SQLite store refused to open, migrate or read.
    #[error(transparent)]
    Store(#[from] orch_ports::StoreError),
    /// The application refused the operation (a permission, a missing thread, invalid input).
    #[error(transparent)]
    App(#[from] AppError),
    /// The verification gate the configuration asks for cannot be honoured.
    #[error(transparent)]
    Gate(#[from] GateError),
    /// The client's version is below the minimum (426): the application should say "update".
    #[error("update the application: version {min} or later is needed")]
    ClientUpdateRequired {
        /// The lowest version served.
        min: ClientVersion,
    },
    /// The person has reached a limit (402); [`Limit::event`] is its AG-UI event.
    #[error("limit reached: {}", .0.message)]
    LimitReached(Limit),
}

/// The orchestrator embedded in an application: one thread log in SQLite, one dispatcher on the
/// caller's runtime, and the person the application states.
///
/// Dropping it cancels the dispatcher; [`shutdown`](Self::shutdown) waits for it to end.
pub struct Embedded<
    A: AgentClient,
    M: ChatModel = NoModel,
    X: ArtifactStore = NoArtifacts,
    T: UserToolPorts = NoUserTools,
    F: PersonFiles = NoPersonFiles,
> {
    app: SharedApp<A, M, X, T, F>,
    person: UserId,
    shutdown: CancellationToken,
    dispatcher: JoinHandle<()>,
    min_client_version: Option<ClientVersion>,
    client_version: Option<ClientVersion>,
    admission: Option<Arc<dyn Admission>>,
}

impl<A: AgentClient> Embedded<A> {
    /// Opens (or creates) the SQLite file at `path`, migrates it, builds the application over the
    /// given agents, and starts its dispatcher on the current Tokio runtime.
    ///
    /// The caller gives the person every operation is made for, the static directory of agents (the
    /// same entries must be the ones `agents` serves), and the `AgentClient` adapter.
    ///
    /// # Errors
    /// [`EmbedError::Store`] when the file cannot be opened (including a second process on the same
    /// file) or migrated, and [`EmbedError::Gate`] when the application's gate cannot be honoured.
    pub async fn open(
        path: impl AsRef<Path>,
        person: UserId,
        directory: AgentDirectory,
        agents: A,
    ) -> Result<Self, EmbedError> {
        Embedded::open_with(path, person, directory, agents, EmbedPorts::default()).await
    }
}

impl<A: AgentClient, M: ChatModel, X: ArtifactStore, T: UserToolPorts, F: PersonFiles>
    Embedded<A, M, X, T, F>
{
    /// [`open`](Embedded::open) with the application's own model client, file store and
    /// user-tool bundle in place of the refusing ones.
    ///
    /// # Errors
    /// As [`open`](Embedded::open).
    pub async fn open_with(
        path: impl AsRef<Path>,
        person: UserId,
        directory: AgentDirectory,
        agents: A,
        parts: EmbedPorts<M, X, T, F>,
    ) -> Result<Self, EmbedError> {
        let store = SqliteStore::open(path)?;
        store.migrate().await?;
        let registry = directory.fixed_registry();
        let ports = Stack {
            store,
            wakeup: SqliteWakeup::new(),
            agents,
            clock: SystemClock,
            ids: UuidV7Ids,
            model: parts.model,
            auth: RefuseAll,
            registry,
            artifacts: parts.artifacts,
            user_tools: parts.user_tools,
            // the application's own store of a person's files (ADR 0128, amended)
            files: parts.files,
            // an embedded application signs nothing: the statement rider is a deployment's (ADR 0087)
        };
        let config = AppConfig {
            stream_poll: std::time::Duration::from_millis(50),
            tasks: parts.tasks,
            ..AppConfig::default()
        };
        let app = Arc::new(App::new(ports, directory, config)?);
        let shutdown = CancellationToken::new();
        let dispatcher = Dispatcher::new(
            Arc::clone(&app),
            DispatcherConfig {
                poll_interval: std::time::Duration::from_millis(50),
                ..DispatcherConfig::default()
            },
            format!("embed:{person}"),
        );
        let dispatcher = tokio::spawn(dispatcher.run(shutdown.child_token()));
        Ok(Embedded {
            app,
            person,
            shutdown,
            dispatcher,
            min_client_version: parts.min_client_version,
            client_version: None,
            admission: parts.admission,
        })
    }

    /// The application, for an operation this root does not wrap.
    pub fn app(&self) -> &SharedApp<A, M, X, T, F> {
        &self.app
    }

    /// States the version of the application making the calls (`1.4.0`). Under a minimum
    /// ([`EmbedPorts::min_client_version`]) an unreadable version is as good as none.
    #[must_use]
    pub fn with_client_version(mut self, version: &str) -> Self {
        self.client_version = version.trim().parse().ok();
        self
    }

    /// The 426 gate: every operation passes it.
    fn gate(&self) -> Result<(), EmbedError> {
        match (&self.min_client_version, &self.client_version) {
            (Some(min), Some(stated)) if stated >= min => Ok(()),
            (Some(min), _) => Err(EmbedError::ClientUpdateRequired { min: min.clone() }),
            (None, _) => Ok(()),
        }
    }

    /// The 402 check: starting work asks the application's admission.
    fn admit(&self) -> Result<(), EmbedError> {
        match &self.admission {
            Some(admission) => admission
                .admit(&self.person)
                .map_err(EmbedError::LimitReached),
            None => Ok(()),
        }
    }

    /// The person every operation is made for.
    pub fn person(&self) -> &UserId {
        &self.person
    }

    /// Creates a thread whose first message is `text`, queued for the dispatcher.
    pub async fn create_thread(
        &self,
        agent: &AgentId,
        text: impl Into<String>,
    ) -> Result<ThreadRecord, EmbedError> {
        self.gate()?;
        self.admit()?;
        let request = new_thread(agent, text.into());
        Ok(self.app.create_thread(&self.person, request).await?)
    }

    /// A fresh thread id, time-ordered. A first message that names files needs it before the
    /// thread exists: a file is kept under the id of the thread it is sent to, so the application
    /// takes an id, [`store_file`](Self::store_file)s under it, then calls
    /// [`create_thread_with_parts`](Self::create_thread_with_parts) with the same id.
    #[must_use]
    pub fn new_thread_id(&self) -> ThreadId {
        ThreadId(UuidV7Ids.new_id())
    }

    /// [`create_thread`](Self::create_thread) under a thread id the application took
    /// ([`new_thread_id`](Self::new_thread_id)), with the typed `parts` of the first message: data
    /// parts and the files [`store_file`](Self::store_file) kept under this id ([`file_part`]).
    ///
    /// Nothing is written until every part passes the application's checks: the limits (16 parts,
    /// 10 files, 10 MiB a file, 100 MiB a message) and that each file is the person's own for this
    /// thread. A file of another thread, and one that was never kept, give the same
    /// [`AppError::Unprocessable`]. With no file store ([`EmbedPorts::files`]) a file is refused
    /// ([`AppError::Attachment`]) and data is still taken.
    ///
    /// # Errors
    /// As [`create_thread`](Self::create_thread), the checks above, and [`AppError::Contended`]
    /// when the person already holds a thread with this id.
    pub async fn create_thread_with_parts(
        &self,
        thread: ThreadId,
        agent: &AgentId,
        text: impl Into<String>,
        parts: Vec<MessagePart>,
    ) -> Result<ThreadRecord, EmbedError> {
        self.create_thread_with_pick(thread, agent, text, parts, None)
            .await
    }

    /// [`create_thread_with_parts`](Self::create_thread_with_parts) with the model and the
    /// reasoning effort the person picked for the first message (ADR 0086). The pick is checked
    /// against the agent's live card before anything is written: one the card does not offer is
    /// [`AppError::PickNotOffered`] (`model_not_offered`, `reasoning_not_offered`), and an agent whose
    /// card cannot be read is [`AppError::CardUnavailable`]. It is carried on the delegation, never
    /// dropped.
    ///
    /// # Errors
    /// As [`create_thread_with_parts`](Self::create_thread_with_parts), and the checks above.
    pub async fn create_thread_with_pick(
        &self,
        thread: ThreadId,
        agent: &AgentId,
        text: impl Into<String>,
        parts: Vec<MessagePart>,
        pick: Option<ModelPick>,
    ) -> Result<ThreadRecord, EmbedError> {
        self.gate()?;
        self.admit()?;
        let request = new_thread(agent, text.into());
        let inbound = Inbound {
            parts,
            pick: pick.and_then(ModelPick::into_option),
            ..Inbound::default()
        };
        match self
            .app
            .create_thread_as(&self.person, thread, request, inbound)
            .await?
        {
            Creation::Created { thread, .. } => Ok(thread),
            Creation::Exists => Err(AppError::Contended.into()),
        }
    }

    /// Appends `text` to a thread and queues its delegation.
    pub async fn post_message(
        &self,
        thread: ThreadId,
        text: impl Into<String>,
    ) -> Result<Event, EmbedError> {
        self.gate()?;
        self.admit()?;
        Ok(self
            .app
            .post_message(&self.person, thread, text.into(), None)
            .await?)
    }

    /// [`post_message`](Self::post_message) with the typed `parts` of the message, checked as
    /// [`create_thread_with_parts`](Self::create_thread_with_parts) checks them (for this thread).
    ///
    /// # Errors
    /// As [`post_message`](Self::post_message) and the checks of
    /// [`create_thread_with_parts`](Self::create_thread_with_parts).
    pub async fn post_message_with_parts(
        &self,
        thread: ThreadId,
        text: impl Into<String>,
        parts: Vec<MessagePart>,
    ) -> Result<Event, EmbedError> {
        self.gate()?;
        self.admit()?;
        self.send(thread, None, text.into(), parts, None).await
    }

    /// [`post_message`](Self::post_message) under the client's own message id: the application
    /// retries a send it is unsure of with the same id, and the thread holds the message once.
    /// The answer to the retry is the message already logged.
    pub async fn post_message_with_id(
        &self,
        thread: ThreadId,
        client_message_id: &str,
        text: impl Into<String>,
    ) -> Result<Event, EmbedError> {
        self.post_message_with_id_and_parts(thread, client_message_id, text, Vec::new())
            .await
    }

    /// [`post_message_with_id`](Self::post_message_with_id) with the typed `parts` of the message.
    ///
    /// # Errors
    /// As [`post_message_with_parts`](Self::post_message_with_parts).
    pub async fn post_message_with_id_and_parts(
        &self,
        thread: ThreadId,
        client_message_id: &str,
        text: impl Into<String>,
        parts: Vec<MessagePart>,
    ) -> Result<Event, EmbedError> {
        self.gate()?;
        // a retry is not new work: only the first send asks the admission
        if let Some(logged) = self.logged_message(thread, client_message_id).await? {
            return Ok(logged);
        }
        self.admit()?;
        self.send(thread, Some(client_message_id), text.into(), parts, None)
            .await
    }

    /// A message with the model and the reasoning effort the person picked for it (ADR 0086), under
    /// the client's own message id when it gives one (a retry with the same id is the message
    /// already logged). The pick is checked against the agent's live card before anything is
    /// written, as [`create_thread_with_pick`](Self::create_thread_with_pick) checks it.
    ///
    /// # Errors
    /// As [`post_message_with_id_and_parts`](Self::post_message_with_id_and_parts), and the checks of
    /// the pick.
    pub async fn post_message_with_pick(
        &self,
        thread: ThreadId,
        client_message_id: Option<&str>,
        text: impl Into<String>,
        parts: Vec<MessagePart>,
        pick: Option<ModelPick>,
    ) -> Result<Event, EmbedError> {
        self.gate()?;
        if let Some(id) = client_message_id
            && let Some(logged) = self.logged_message(thread, id).await?
        {
            return Ok(logged);
        }
        self.admit()?;
        self.send(thread, client_message_id, text.into(), parts, pick)
            .await
    }

    /// Submits one user message, under the client's id when it gave one.
    async fn send(
        &self,
        thread: ThreadId,
        client_message_id: Option<&str>,
        text: String,
        parts: Vec<MessagePart>,
        pick: Option<ModelPick>,
    ) -> Result<Event, EmbedError> {
        let input = Input::UserMessage {
            parts,
            user: self.person.clone(),
            text,
            message_id: client_message_id.map(str::to_owned),
            run_id: None,
            origin: Origin::default(),
            catalog: None,
            mentions: Vec::new(),
            tier: None,
            tier_cap: None,
            locale: None,
            pick: pick.and_then(ModelPick::into_option),
            // The device path (ADR 0087): an embedded orchestrator runs in the app that holds the
            // prompt key, so there is no cloud path to attest and no envelope to carry.
            signed_prompt: None,
            // and no token's client to name
            client: None,
            subject: None,
            // set by `submit` from the requester
            edge: None,
        };
        let key = client_message_id.map(|id| format!("embed-message:{thread}:{id}"));
        match self.app.submit(&self.person, thread, input, key).await? {
            ApplyOutcome::Applied { events, .. } => events
                .into_iter()
                .find(|e| e.kind() == EventKind::UserMessage)
                .ok_or_else(|| {
                    AppError::internal("the user message is missing from its commit").into()
                }),
            ApplyOutcome::Duplicate => match client_message_id {
                Some(id) => self.logged_message(thread, id).await?.ok_or_else(|| {
                    AppError::internal("a duplicate message is not in the log").into()
                }),
                None => Err(AppError::internal(
                    "a message without an idempotency key was reported as a duplicate",
                )
                .into()),
            },
            ApplyOutcome::Fenced => {
                Err(AppError::internal("a commit without a lease was reported as fenced").into())
            }
        }
    }

    /// The person's decision on the tool call the thread's agent holds (`approvals/v1`, ADR 0135),
    /// by the call's id: not a message, so no text can stand for it. Returns the `seq` of the
    /// `tool_approval_answered` event, which is in the log when this returns; the call is then
    /// sent to the agent by the dispatcher.
    ///
    /// The answer counts once. A second press, a retry after a lost answer and a second device
    /// find the call closed, and are refused with [`TransitionError::ApprovalNotOpen`](orch_core::TransitionError::ApprovalNotOpen)
    /// (`AppError::Transition`, class `Rejected`, which is a 409): it says who answered. It carries
    /// no idempotency key for that reason: a key would turn the loser's refusal into a silent
    /// duplicate that cannot say who answered. While a call waits, a message is refused with
    /// [`TransitionError::ApprovalPending`](orch_core::TransitionError::ApprovalPending) (also a
    /// 409), so text is never read as the answer.
    ///
    /// # Errors
    /// [`EmbedError::App`]: `NotFound` for a thread that is not the person's, the refusals above,
    /// and `Invalid` for an id or a reason out of the contract's bounds.
    pub async fn answer_approval(
        &self,
        thread: ThreadId,
        call_id: &str,
        decision: ToolApprovalDecision,
    ) -> Result<i64, EmbedError> {
        self.gate()?;
        let input = Input::Approval {
            user: self.person.clone(),
            call_id: call_id.to_owned(),
            decision,
            // set by `submit` from the job's tier and the person's role
            tier: None,
            tier_cap: None,
        };
        match self.app.submit(&self.person, thread, input, None).await? {
            ApplyOutcome::Applied { events, .. } => events
                .into_iter()
                .find(|e| e.kind() == EventKind::ToolApprovalAnswered)
                .map(|e| e.seq)
                .ok_or_else(|| AppError::internal("the answer is missing from its commit").into()),
            ApplyOutcome::Duplicate | ApplyOutcome::Fenced => Err(AppError::internal(
                "an answer without a key or a lease was reported as a duplicate or fenced",
            )
            .into()),
        }
    }

    /// Keeps a file of the person's for `thread` in the application's file store
    /// ([`EmbedPorts::files`]) and answers what to name it by ([`file_part`]). The type is read
    /// from the bytes; a declared one is a hint. The same bytes kept twice are one file.
    ///
    /// `thread` may be one that does not exist yet ([`new_thread_id`](Self::new_thread_id)).
    ///
    /// # Errors
    /// [`AppError::Attachment`] for an empty or too large file, a bad name or type, and for an
    /// embedding with no file store; [`AppError::Artifacts`] when the store fails.
    pub async fn store_file(
        &self,
        thread: ThreadId,
        filename: Option<&str>,
        media_type: Option<&str>,
        bytes: &[u8],
    ) -> Result<PersonFile, EmbedError> {
        self.gate()?;
        Ok(self
            .app
            .store_person_file(&self.person, thread, filename, media_type, bytes)
            .await?)
    }

    /// The meta and the bytes of the person's own file `sha256` of `thread`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the person holds no such file.
    pub async fn read_file(
        &self,
        thread: ThreadId,
        sha256: &str,
    ) -> Result<(ArtifactMeta, Bytes), EmbedError> {
        self.gate()?;
        Ok(self
            .app
            .read_person_file(&self.person, thread, sha256)
            .await?)
    }

    /// Removes one of the person's own files of `thread`, such as one taken out of a draft.
    /// Removing what is not there is `Ok`.
    ///
    /// # Errors
    /// As [`read_file`](Self::read_file) for a hash that is not one.
    pub async fn delete_file(&self, thread: ThreadId, sha256: &str) -> Result<(), EmbedError> {
        self.gate()?;
        Ok(self
            .app
            .delete_person_file(&self.person, thread, sha256)
            .await?)
    }

    async fn logged_message(
        &self,
        thread: ThreadId,
        client_message_id: &str,
    ) -> Result<Option<Event>, EmbedError> {
        Ok(self.events(thread).await?.into_iter().find(|event| {
            matches!(&event.body, orch_core::EventBody::UserMessage(m)
                if m.message_id.as_deref() == Some(client_message_id))
        }))
    }

    /// The thread as the log holds it.
    pub async fn read_thread(&self, thread: ThreadId) -> Result<ThreadRecord, EmbedError> {
        self.gate()?;
        Ok(self.app.get_thread(&self.person, thread).await?)
    }

    /// Every event of the thread, oldest first.
    pub async fn events(&self, thread: ThreadId) -> Result<Vec<Event>, EmbedError> {
        self.gate()?;
        let mut all = Vec::new();
        loop {
            let after = all.last().map_or(0, |event: &Event| event.seq);
            let page = self
                .app
                .list_events(&self.person, thread, after, PAGE)
                .await?;
            let full = page.len() >= PAGE as usize;
            all.extend(page);
            if !full {
                return Ok(all);
            }
        }
    }

    /// The thread's AG-UI events as they are written: the viewer projection of the log, from the
    /// beginning, ending at the run's `RUN_FINISHED` or `RUN_ERROR`.
    ///
    /// This is the same fold `orch-surface-agui` writes over an SSE response; live text that is
    /// not in the log (ADR 0027) is not mixed in, so a caller sees every frame once it is committed.
    /// [`stream_agui_live`](Self::stream_agui_live) mixes it in.
    pub async fn stream_agui(
        &self,
        thread: ThreadId,
    ) -> Result<BoxStream<'static, agui::Event>, EmbedError> {
        Ok(self
            .stream_agui_from(thread, 0)
            .await?
            .map(|frame| frame.event)
            .boxed())
    }

    /// Replay from a sequence number: the frames after the log event `after` (the `resume_id` of
    /// the last frame the application holds; 0 is the start). What the log says up to `after` is
    /// folded without being said, so a resumed stream first re-opens the run that is open
    /// (`RUN_STARTED` and its open invocations, [`Projector::resume_preamble`]) and then goes on
    /// exactly where the application stopped. A frame with `resume_id: Some(seq)` is a point to
    /// resume from.
    pub async fn stream_agui_from(
        &self,
        thread: ThreadId,
        after: i64,
    ) -> Result<BoxStream<'static, Frame>, EmbedError> {
        self.frames(thread, after, false).await
    }

    /// [`stream_agui`](Self::stream_agui) with the agent's live text and reasoning mixed in (ADR
    /// 0027, ADR 0044): the words of a reply and the reasoning before it while the agent writes them,
    /// as `orch-surface-agui` streams them to a browser (`LiveOverlay`). A live frame carries no
    /// `resume_id` and is never a point to resume from; the log's final message continues it, so the
    /// whole words arrive once. Pieces are lost when a reader is slow, and the log is the truth.
    pub async fn stream_agui_live(
        &self,
        thread: ThreadId,
    ) -> Result<BoxStream<'static, Frame>, EmbedError> {
        self.frames(thread, 0, true).await
    }

    /// [`stream_agui_live`](Self::stream_agui_live) from a sequence number, as
    /// [`stream_agui_from`](Self::stream_agui_from) resumes.
    pub async fn stream_agui_live_from(
        &self,
        thread: ThreadId,
        after: i64,
    ) -> Result<BoxStream<'static, Frame>, EmbedError> {
        self.frames(thread, after, true).await
    }

    /// The fold of the thread's feed, with the live text when `live`.
    async fn frames(
        &self,
        thread: ThreadId,
        after: i64,
        live: bool,
    ) -> Result<BoxStream<'static, Frame>, EmbedError> {
        self.gate()?;
        let record = self.read_thread(thread).await?;
        let projector = Projector::new(meta_of(&record));
        // Live text is handed to the overlay only once the log is folded up to what it held now: a
        // piece that came during the replay would be attributed to an old invocation.
        let held = if live {
            self.events(thread)
                .await?
                .last()
                .map_or(0, |event| event.seq)
        } else {
            0
        };
        let feed = self.app.thread_feed(&self.person, thread, 0).await?;
        let state = AguiState {
            feed,
            projector,
            overlay: live.then(LiveOverlay::new),
            held,
            folded: 0,
            pending: VecDeque::new(),
            done: false,
            after,
            writing: after <= 0,
        };
        Ok(futures::stream::unfold(state, |mut state| async move {
            loop {
                if let Some(frame) = state.pending.pop_front() {
                    if is_terminal(&frame.event) {
                        state.done = true;
                        state.pending.clear();
                    }
                    return Some((frame, state));
                }
                if state.done {
                    return None;
                }
                match state.feed.next().await? {
                    FeedItem::Event(event) => {
                        state.folded = event.seq;
                        let frames = state.projector.apply(&event, Audience::Viewer);
                        let frames = if state.writing {
                            frames
                        } else if event.seq > state.after {
                            state.writing = true;
                            let mut all = state.projector.resume_preamble();
                            all.extend(frames);
                            all
                        } else {
                            Vec::new()
                        };
                        let frames = match state.overlay.as_mut() {
                            Some(overlay) if state.writing => {
                                overlay.logged(&state.projector, frames)
                            }
                            _ => frames,
                        };
                        state.pending.extend(frames);
                    }
                    // The log is the truth; live text is a latency optimisation, said beside the
                    // projection only to a reader that asked for it (ADR 0027).
                    FeedItem::Live(piece) => {
                        if state.writing
                            && state.folded >= state.held
                            && let Some(overlay) = state.overlay.as_mut()
                        {
                            let said = overlay.live(&state.projector, &piece);
                            state.pending.extend(said);
                        }
                    }
                }
            }
        })
        .boxed())
    }

    /// [`stream_agui`](Self::stream_agui), collected to its end: every AG-UI event of the thread so
    /// far, stopping after the first run's terminal event.
    pub async fn collect_agui(&self, thread: ThreadId) -> Result<Vec<agui::Event>, EmbedError> {
        let mut stream = self.stream_agui(thread).await?;
        let mut events = Vec::new();
        while let Some(event) = stream.next().await {
            events.push(event);
        }
        Ok(events)
    }

    /// Cancels the dispatcher and waits for it to stop.
    pub async fn shutdown(mut self) {
        self.shutdown.cancel();
        let _ = (&mut self.dispatcher).await;
    }
}

impl<A: AgentClient, M: ChatModel, X: ArtifactStore, T: UserToolPorts, F: PersonFiles> Drop
    for Embedded<A, M, X, T, F>
{
    fn drop(&mut self) {
        self.shutdown.cancel();
        self.dispatcher.abort();
    }
}

/// The part that names a file [`Embedded::store_file`] kept: its hash, size, type and name.
#[must_use]
pub fn file_part(file: &PersonFile) -> MessagePart {
    MessagePart::File {
        sha256: file.sha256.clone(),
        size: file.size,
        media_type: file.media_type.clone(),
        filename: file.filename.clone(),
    }
}

fn new_thread(agent: &AgentId, text: String) -> NewThread {
    NewThread {
        title: None,
        target: AgentTarget {
            agent_id: agent.clone(),
            release: None,
        },
        text,
    }
}

/// The projection's fold over the thread's feed.
struct AguiState {
    feed: BoxStream<'static, FeedItem>,
    projector: Projector,
    /// The live words beside the projection, for a reader that asked for them.
    overlay: Option<LiveOverlay>,
    /// The log's last sequence number when the stream opened: live text waits until it is folded.
    held: i64,
    /// The sequence number of the last event folded.
    folded: i64,
    pending: VecDeque<Frame>,
    done: bool,
    after: i64,
    writing: bool,
}

/// A run ends with `RUN_FINISHED` or `RUN_ERROR`.
fn is_terminal(event: &agui::Event) -> bool {
    matches!(
        event,
        agui::Event::RunFinished(_) | agui::Event::RunError(_)
    )
}

/// The thread as the AG-UI projection reads it.
fn meta_of(thread: &ThreadRecord) -> ThreadMeta {
    ThreadMeta {
        thread_id: thread.id,
        title: thread.title.clone(),
        description: thread.description.clone(),
        target: thread.target.clone(),
        gate: thread.job.gate.clone(),
        child: thread.job.child.as_ref().map(|child| ChildMeta {
            agent: child.agent.clone(),
            keep_open: child.keep_open,
        }),
        hook: thread.hook.clone(),
    }
}
