use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::future::Future;
use std::time::Duration;

use futures::future::BoxFuture;
use futures::stream::BoxStream;
use orch_core::{
    AgentId, AgentTaskState, AgentUpdate, BoxError, ChildSessionsOffer, Classify, CommandsListing,
    ErrorClass, ForkHistory, IdentityGrant, KnownExtension, LiveChunk, LocaleListing, PickListings,
    Releases, SandboxDeclaration, TierListing, Timestamp, ToolsGrant, TrustedComponentsOffer,
    UiActionData, UiDelivery, UiVersion,
};

use crate::agent_schedules::{AgentScheduleError, ScheduleAnswer, ScheduleCall, ScheduledFiring};
use crate::artifacts::{
    ArtifactError, ArtifactKey, ArtifactStore, PresignedGet, ResponseOverrides,
};
use crate::lessons::{LessonAnswer, LessonCall};

/// How to reach an agent, one variant per way (ADR 0004: a closed enum, so the compiler lists
/// every `match` a new transport must handle). It lives in the ports, not in the core, because it
/// carries a secret that `transition` never sees. `Debug` never prints the bearer token.
///
/// The variants are always compiled, whatever Cargo features a binary is built with: what a
/// build can *serve* is the composition root's business (an adapter answers
/// [`AgentError::Unsupported`] for an endpoint that is not its own), not the shape of this type.
#[derive(Clone, PartialEq, Eq)]
pub enum AgentTransport {
    /// A remote A2A agent, read from its agent card.
    A2a {
        /// URL of the agent card (or of the agent's base URL).
        card_url: String,
        /// Bearer token for the agent, if configured (already resolved from the environment). Only
        /// for [`Wire::A2a`]: a [`Wire::Compact`] agent is called with the orchestrator's own
        /// signature, never a bearer.
        bearer: Option<String>,
        /// Exact JSON-RPC URL required for a deployment-scoped credential.
        rpc_pin: Option<String>,
        /// How the agent is called (ADR 0126): the compact signed wire of our own agents, or
        /// standard A2A for agents that are not ours.
        wire: Wire,
    },
    /// An agent hosted in the orchestrator's own process (ADR 0015): no card URL, no network hop,
    /// no bearer token. `name` is the kind of local agent, as the composition root names it (for
    /// example `echo`); which kinds a build contains is decided there, never here.
    Local {
        /// The kind of local agent.
        name: String,
    },
}

/// The wire an A2A agent is called on (ADR 0126, `wire` of an entry of the agents file).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Wire {
    /// The agents we build: the generated `a2a.cstack` client on the compact signed wire, signed with the
    /// orchestrator's own leaf, every call carrying the person's stamp. The default.
    #[default]
    Compact,
    /// An agent that is not ours: standard A2A (JSON-RPC or HTTP+JSON, an optional bearer). Unchanged.
    A2a,
}

impl Wire {
    /// The word of the agents file.
    pub const fn as_str(self) -> &'static str {
        match self {
            Wire::Compact => "compact",
            Wire::A2a => "a2a",
        }
    }
}

/// The person a call to an agent is made for, as the orchestrator vouches for them (ADR 0126, the
/// `caller` and `thread` of every input of the compact wire): the thread, and the stamp the edge put
/// on the request that started the work. The device is personal data: `Debug` shows neither it nor
/// the subject.
#[derive(Clone, PartialEq, Eq)]
pub struct PersonStamp {
    /// The conversation the call belongs to.
    pub thread: orch_core::ThreadId,
    /// The person at the identity provider: the owner of the thread.
    pub sub: String,
    /// The device whose key signed the request, as the edge stamped it; `None` when the work did not
    /// come through the edge.
    pub device: Option<String>,
    /// The kind of client the edge saw (`phone`, `desktop`, `web`, `agent`); `None` as above.
    pub kind: Option<String>,
}

impl fmt::Debug for PersonStamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PersonStamp")
            .field("thread", &self.thread)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for AgentTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AgentTransport::A2a {
                card_url,
                bearer,
                wire,
                ..
            } => f
                .debug_struct("A2a")
                .field("card_url", card_url)
                .field("bearer", &bearer.as_ref().map(|_| "<redacted>"))
                .field("wire", wire)
                .finish(),
            AgentTransport::Local { name } => f.debug_struct("Local").field("name", name).finish(),
        }
    }
}

/// Where an agent lives: its configuration key and how to reach it. `Debug` never prints a
/// secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentEndpoint {
    /// Configuration key.
    pub id: AgentId,
    /// How to reach it.
    pub transport: AgentTransport,
}

impl AgentEndpoint {
    /// A remote A2A agent.
    pub fn a2a(id: AgentId, card_url: impl Into<String>, bearer: Option<String>) -> Self {
        AgentEndpoint {
            id,
            transport: AgentTransport::A2a {
                card_url: card_url.into(),
                bearer,
                rpc_pin: None,
                wire: Wire::Compact,
            },
        }
    }

    /// The same endpoint, called on `wire` (the default of [`AgentEndpoint::a2a`] is [`Wire::Compact`]).
    #[must_use]
    pub fn on_wire(mut self, new: Wire) -> Self {
        if let AgentTransport::A2a { wire, .. } = &mut self.transport {
            *wire = new;
        }
        self
    }

    /// An HTTPS A2A endpoint whose live card must advertise exactly this JSON-RPC URL.
    pub fn pinned_a2a(id: AgentId, card_url: String, rpc_url: String, bearer: String) -> Self {
        AgentEndpoint {
            id,
            transport: AgentTransport::A2a {
                card_url,
                bearer: Some(bearer),
                rpc_pin: Some(rpc_url),
                wire: Wire::A2a,
            },
        }
    }

    /// An agent hosted in this process; `name` is the kind of local agent.
    pub fn local(id: AgentId, name: impl Into<String>) -> Self {
        AgentEndpoint {
            id,
            transport: AgentTransport::Local { name: name.into() },
        }
    }
}

/// The A2UI versions a live card advertises through the A2UI extension (ADR 0013). Only versions
/// this build knows are listed, so an empty list never exists: no advertisement is
/// `AgentCardInfo::ui == None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiSupport {
    /// The advertised versions, once each, in the order of [`UiSupport::preferred`]: the current
    /// release first.
    pub versions: Vec<UiVersion>,
    /// Whether the entry of the version [`preferred`](UiSupport::preferred) says
    /// `acceptsInlineCatalogs: true` in its `params` (A2UI: "should only be provided if the agent
    /// declares `acceptsInlineCatalogs: true`"; absent means `false`): the agent takes a catalog
    /// inline in the renderer's capabilities (ADR 0023).
    pub accepts_inline_catalogs: bool,
}

impl UiSupport {
    /// The version to speak: A2UI v1.0, the only dialect this build knows (ADR 0075).
    pub fn preferred(&self) -> Option<UiVersion> {
        self.versions.first().copied()
    }
}

/// What the live agent card says (read fresh every time, never cached: ADR 0008).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgentCardInfo {
    /// Card name (the agent's own, free-form; untrusted text).
    pub name: Option<String>,
    /// Card description.
    pub description: Option<String>,
    /// Card version (the agent's own, free-form).
    pub version: Option<String>,
    /// Present only when the card advertises the release-channels extension.
    pub releases: Option<Releases>,
    /// Present only when the card advertises the A2UI extension in a version this build knows.
    pub ui: Option<UiSupport>,
    /// The extensions of the orchestrator's own that the card lists, by their exact URIs
    /// ([`KnownExtension`]); empty for a card that lists none. Read live like the rest of the
    /// card (ADR 0008).
    pub extensions: BTreeSet<KnownExtension>,
    /// The media types the card's `defaultInputModes` lists, as the card wrote them. Empty for a
    /// card that lists none. A part of a message goes only to a card that lists its type
    /// ([`AgentCardInfo::accepts_input`], ADR 0128). Read live like the rest of the card
    /// (ADR 0008).
    pub input_modes: Vec<String>,
    /// What the card says about `access-tier/v1` (ADR 0061): not listed, listed with `params` that
    /// cannot be read (a message is then given no tier at all: nothing can be said to such an
    /// agent, and one that must keep to a cap is not run), or listed well formed with the tiers the
    /// agent honours and the one it works under by default. Read live like the rest of the card
    /// (ADR 0008).
    pub access_tier: TierListing,
    /// What the card says about `network-tier/v1` (ADR 0062), as for `access_tier`.
    pub network_tier: orch_core::NetworkListing,
    /// Whether the card says that the agent hands the statement of a shared project's owner on with its model
    /// calls (`prompt-statement/v1` with `params.pledge: true`, ADR 0139). An agent that does not gets no
    /// message of a project's chat: its calls would count for the person who wrote.
    pub takes_pledge: bool,
    /// What the card says about `commands/v1` (ADR 0079): not listed, listed with `params` that
    /// cannot be read, or listed well formed with the prompt templates the agent serves, sorted by
    /// name. The orchestrator never sends a command and never expands one: the web draws its `/`
    /// menu from this and the agent reads `/<name>` in the message it receives. Read live like the
    /// rest of the card (ADR 0008).
    pub commands: CommandsListing,
    /// The helpers the card offers to run as sessions, when it lists `child-sessions/v1` with
    /// well-formed `params` (ADR 0072); `None` when it does not list it or lists it badly. Read
    /// live like the rest of the card (ADR 0008).
    pub child_sessions: Option<ChildSessionsOffer>,
    /// The trusted components the card lets the agent ask the client to draw, when it lists
    /// `trusted-components/v1` with well-formed `params` and names at least one this build draws
    /// (ADR 0083); `None` otherwise. Read live like the rest of the card (ADR 0008).
    pub trusted_components: Option<TrustedComponentsOffer>,
    /// The parameters of a build extension the card lists, as text (ADR 0053): empty for a card
    /// that lists none. Read live like the rest of the card, bounded by the core when recorded,
    /// never read as an instruction.
    pub build: BTreeMap<String, String>,
    /// What the card says about `locale/v1` (ADR 0085): not listed, listed with `params` that
    /// cannot be read (a message is then sent plain: a hint that cannot be delivered is dropped,
    /// never guessed at), or listed well formed with the tag the agent writes in when a message
    /// names none, when it says one. Read live like the rest of the card (ADR 0008).
    pub locale: LocaleListing,
    /// What the card says about `model-pick/v1` and `reasoning/v1` (ADR 0086). A pick the card does
    /// not offer is refused, never dropped. Read live like the rest of the card (ADR 0008).
    pub pick: PickListings,
    /// Whether the card's `schedules/v1` entry declares `pause: true` in its `params`: the agent takes
    /// `pause` and `resume` (draft amendment, `docs/api/schedules-v1.md`). `false` when the card does
    /// not list the extension, or lists it without the declaration. Read live (ADR 0008).
    pub schedules_pause: bool,
    /// The sandbox the card declares under `params.sandbox` of its `usage/v1` entry (sys#1077); `None` when it does
    /// not list the extension, declares nothing, or declares it badly. Read live (ADR 0008).
    pub sandbox: Option<SandboxDeclaration>,
}

impl AgentCardInfo {
    /// Whether the card's input modes list `media_type` (see [`lists_media_type`]).
    pub fn accepts_input(&self, media_type: &str) -> bool {
        lists_media_type(&self.input_modes, media_type)
    }

    /// Whether the card lists `extension`.
    pub fn offers(&self, extension: KnownExtension) -> bool {
        self.extensions.contains(&extension)
    }
}

/// Why a card does not take a message's typed parts (ADR 0128, `file-refs/v1`), or `None` when it
/// takes them all. One rule for every place that asks: the A2A adapter before it sends, the
/// embedded engine's client before it sends, and the application before it writes a message to a
/// running job. The words name the rule and never a file, an id or a type of the person's.
///
/// - every file's type must be listed in `input_modes`, and the card must list `file-refs/v1`;
/// - every data part's type must be listed too, but the answer to a question set
///   ([`QUESTIONS_ANSWER_MEDIA_TYPE`](orch_core::QUESTIONS_ANSWER_MEDIA_TYPE)), which a card that
///   lists `questions/v1` takes whatever its input modes.
pub fn parts_refusal<'a, S: AsRef<str>>(
    input_modes: &[S],
    extensions: &BTreeSet<KnownExtension>,
    files: impl IntoIterator<Item = &'a str>,
    data: impl IntoIterator<Item = &'a str>,
) -> Option<&'static str> {
    let mut files = files.into_iter().peekable();
    if files.peek().is_some() && !extensions.contains(&KnownExtension::FileRefs) {
        return Some("the agent does not list file-refs/v1");
    }
    if files.any(|media_type| !lists_media_type(input_modes, media_type)) {
        return Some("the agent's input modes do not list the type of a file");
    }
    let takes_answers = extensions.contains(&KnownExtension::Questions);
    if data.into_iter().any(|media_type| {
        !(lists_media_type(input_modes, media_type)
            || takes_answers && media_type == orch_core::QUESTIONS_ANSWER_MEDIA_TYPE)
    }) {
        return Some("the agent's input modes do not list the type of a data part");
    }
    None
}

/// [`parts_refusal`] for a card that **declares** its input modes; a card that lists none is
/// unknown, not "none", and refuses nothing here. A2A lets a card say no modes at all, and an
/// agent the orchestrator has always sent parts to keeps taking them: only what a listed mode
/// leaves out would have been lost or refused at the send anyway. Used at the intake of a steer,
/// where the card is another party's. The A2A adapter and the embedded client keep
/// [`parts_refusal`], whose empty list takes nothing: the first as it always did, the second
/// because the card it checks is its own, and an engine with no input modes reads a file as a
/// line of text.
pub fn declared_parts_refusal<'a, S: AsRef<str>>(
    input_modes: &[S],
    extensions: &BTreeSet<KnownExtension>,
    files: impl IntoIterator<Item = &'a str>,
    data: impl IntoIterator<Item = &'a str>,
) -> Option<&'static str> {
    if input_modes.is_empty() {
        return None;
    }
    parts_refusal(input_modes, extensions, files, data)
}

/// Whether `modes` list `media_type`: the type itself, its `type/*` or `*/*`. Case and the
/// parameters after a `;` are ignored on both sides. An empty list accepts nothing, and so does a
/// `media_type` that is not `type/subtype`.
pub fn lists_media_type<S: AsRef<str>>(modes: &[S], media_type: &str) -> bool {
    let want = essence(media_type);
    let Some((kind, subtype)) = want.split_once('/') else {
        return false;
    };
    if kind.is_empty() || subtype.is_empty() || subtype == "*" {
        return false;
    }
    modes.iter().any(|mode| {
        let mode = essence(mode.as_ref());
        mode == "*/*"
            || mode == want
            || mode.strip_suffix("/*").is_some_and(|prefix| prefix == kind)
    })
}

/// A media type without its parameters, trimmed and in lower case.
fn essence(media_type: &str) -> String {
    media_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

/// What a [`SendRequest`] delivers: a closed enum, so the compiler lists every `match` that a new
/// kind of input must reach (ADR 0004).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendContent {
    /// What the user wrote.
    Text(String),
    /// What the user did on an A2UI surface the agent sent (ADR 0013): the agent receives it as
    /// an `application/a2ui+json` data part.
    UiAction {
        /// The action.
        action: UiActionData,
        /// When the user acted (the log's own time).
        at: Timestamp,
    },
    /// The person's decision on a tool call the agent holds (`approvals/v1`, ADR 0135): sent to
    /// the waiting task, by the id of the call. It is no text and no data part: an adapter that
    /// cannot deliver it as a typed answer refuses it ([`AgentError::Unsupported`]), and never
    /// turns it into words an agent could read as something else.
    Approval {
        /// The call decided.
        call_id: String,
        /// Allow or refuse.
        decision: orch_core::ToolApprovalDecision,
    },
    /// Start a session of the agent's own helper in the parent's context (`child-sessions/v1`,
    /// ADR 0072, `docs/api/child-sessions-v1.md` section 4): `text` is round 1's prompt, not a turn
    /// of the parent. Sent with no `taskId`; the adapter refuses it (nothing sent) when the card
    /// read for this call does not offer the extension.
    SessionStart {
        /// What the helper is asked first.
        text: String,
        /// The helper, one of the card's `agents`.
        agent: String,
        /// What the helper is for (1 to 80 characters on one line).
        description: String,
        /// Whether the session goes idle after a round instead of closing.
        keep_open: bool,
    },
    /// Nothing is said: the task the request names, which a limit of its shared project stopped, may go on.
    Resume,
    /// Close the session whose child context the request names (section 6 of the contract): sent
    /// with no `taskId`, to the child context; `cancel` cancels a working round first.
    SessionClose {
        /// Cancel the working round first.
        cancel: bool,
    },
}

impl SendContent {
    /// The user's text, when this is a message (a session start's prompt included; a close says
    /// `"close"`, the one text part the contract asks for).
    pub fn text(&self) -> Option<&str> {
        match self {
            SendContent::Text(t) | SendContent::SessionStart { text: t, .. } => Some(t),
            SendContent::SessionClose { .. } => Some("close"),
            SendContent::UiAction { .. } | SendContent::Approval { .. } | SendContent::Resume => {
                None
            }
        }
    }
}

/// One file a message carries (`docs/api/attachments.md`, "The message side"): what is known of it,
/// and **no URL and no bytes**. The link the agent fetches it by is a credential for as long as it
/// lives: the adapter that sends the message asks [`AttachmentLinks`] for it at send time and puts
/// it in the message and nowhere else, so it is never in a [`SendRequest`], the outbox or the log.
///
/// `Debug` shows the **length** of the file name and never the name: the contract keeps a file's
/// name out of the orchestrator's log.
#[derive(Clone, PartialEq, Eq)]
pub struct SendAttachment {
    /// Where the store has the file: the thread and the SHA-256 of the content.
    pub key: ArtifactKey,
    /// The media type the server read from the store (never the client's word). An `image/*` type
    /// is what marks an image.
    pub media_type: String,
    /// The file's name, when it has one.
    pub filename: Option<String>,
}

impl fmt::Debug for SendAttachment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendAttachment")
            .field("key", &self.key)
            .field("media_type", &self.media_type)
            .field(
                "filename",
                &self
                    .filename
                    .as_ref()
                    .map(|name| format!("<{} bytes>", name.len())),
            )
            .finish()
    }
}

/// Where an adapter gets the signed link of a [`SendAttachment`] when it sends. Object safe, so that
/// an adapter is configured with one without naming a store type; [`PresignedLinks`] is the one over
/// an [`ArtifactStore`].
///
/// The answer is a [`PresignedGet`], whose `Debug` shows no URL. An implementation writes the URL to
/// no log line and keeps it nowhere.
pub trait AttachmentLinks: fmt::Debug + Send + Sync + 'static {
    /// A fresh link to the file under `key`. Every call signs again: a retry never reuses one.
    fn link<'a>(
        &'a self,
        key: &'a ArtifactKey,
    ) -> BoxFuture<'a, Result<PresignedGet, ArtifactError>>;
}

/// [`AttachmentLinks`] over a store that can presign ([`ArtifactStore::presign_get`], ADR 0058):
/// each link lives for `ttl`, which is the agents' own lifetime and not the one of a download's
/// redirect. No response header is overridden.
pub struct PresignedLinks<S> {
    store: std::sync::Arc<S>,
    ttl: Duration,
}

impl<S> PresignedLinks<S> {
    /// Links of `store` that live for `ttl`.
    pub fn new(store: std::sync::Arc<S>, ttl: Duration) -> Self {
        PresignedLinks { store, ttl }
    }
}

impl<S> fmt::Debug for PresignedLinks<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PresignedLinks")
            .field("ttl", &self.ttl)
            .finish_non_exhaustive()
    }
}

impl<S: ArtifactStore> AttachmentLinks for PresignedLinks<S> {
    fn link<'a>(
        &'a self,
        key: &'a ArtifactKey,
    ) -> BoxFuture<'a, Result<PresignedGet, ArtifactError>> {
        Box::pin(async move {
            self.store
                .presign_get(key, &ResponseOverrides::default(), self.ttl)
                .await
        })
    }
}

/// A small JSON object a message carries beside its text (ADR 0128): the pages a browser handed
/// over, say. `Debug` shows the media type and the size, never the data.
#[derive(Clone, PartialEq, Eq)]
pub struct SendData {
    /// `application/json` or `application/<x>+json`.
    pub media_type: String,
    /// The object.
    pub data: serde_json::Value,
}

impl fmt::Debug for SendData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendData")
            .field("media_type", &self.media_type)
            .field(
                "data",
                &format_args!("<{} bytes>", self.data.to_string().len()),
            )
            .finish()
    }
}

/// A file of the person's own that a message names (ADR 0128, amended): its id, what is known of
/// it, and **no bytes and no link**. The agent gets the id and names it to the model gateway, which
/// reads the file for the person's account.
///
/// `Debug` shows the **length** of the file name and never the name.
#[derive(Clone, PartialEq, Eq)]
pub struct SendFile {
    /// The person's file: the thread it was uploaded into and its content hash.
    pub file_id: crate::FileId,
    /// The media type the server read from the bytes.
    pub media_type: String,
    /// The size in bytes.
    pub size: u64,
    /// The file's name, when it has one.
    pub filename: Option<String>,
}

impl fmt::Debug for SendFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendFile")
            .field("file_id", &self.file_id)
            .field("media_type", &self.media_type)
            .field("size", &self.size)
            .field(
                "filename",
                &self
                    .filename
                    .as_ref()
                    .map(|name| format!("<{} bytes>", name.len())),
            )
            .finish()
    }
}

/// One message to deliver to the agent.
#[derive(Clone, PartialEq, Eq)]
pub struct SendRequest {
    /// Target agent.
    pub endpoint: AgentEndpoint,
    /// Idempotent message id (the outbox row id).
    pub message_id: String,
    /// The A2A context of the conversation this message belongs to, **as the agent assigned it**
    /// (ADR 0055): `None` for the first message the orchestrator sends an agent in a thread, which
    /// has no context to name and lets the agent start one (an agent such as kagent refuses a
    /// context it did not create); the context the agent returned, recorded by the dispatcher, for
    /// every later message. A thread that began before ADR 0055 keeps the context it was sent in
    /// then, its own id.
    pub context_id: Option<String>,
    /// Continue this task (a follow-up to an `input-required` task).
    pub task_id: Option<String>,
    /// The earlier tasks of the thread this new task is about (A2A `referenceTaskIds`, ADR 0021):
    /// the previous task, for a rework, a follow-up after the turn ended and the first task of a
    /// new job. Empty for a thread's first task, for a message that continues `task_id`, and for
    /// the verifier, which is asked in a context of its own and is told nothing of the author's
    /// tasks (ADR 0002).
    pub reference_task_ids: Vec<String>,
    /// The message, or the action.
    pub content: SendContent,
    /// The files the message carries, in order: empty for a message with none, for the verifier and
    /// for the messages the orchestrator sends on the thread's behalf. Only a
    /// [`SendContent::Text`] carries files. An adapter delivers **every** one with its media type
    /// and name, or sends **nothing** and answers an error: a file is never dropped.
    pub attachments: Vec<SendAttachment>,
    /// The data parts of the message (ADR 0128), in order: empty for a message with none and for
    /// every message the orchestrator sends on the thread's behalf. Only a [`SendContent::Text`]
    /// carries them. An adapter delivers **every** one or sends **nothing** and answers
    /// [`AgentError::Unsupported`]: a part is never dropped.
    pub data: Vec<SendData>,
    /// The person's files the message names (ADR 0128, amended), in order, by id. Carried as
    /// `data` is: every one, or nothing and [`AgentError::Unsupported`].
    pub files: Vec<SendFile>,
    /// Selected release channel or revision (only sent when the card offers releases).
    pub release: Option<String>,
    /// What to tell the agent of the person's UI catalog (ADR 0023): the catalog itself, or a
    /// reference to the current one. `None` when the thread has no catalog, and for the verifier
    /// (it is told nothing of the author's screen). An adapter sends it only to an agent whose
    /// live card lists the `ui-catalog/v2` extension (ADR 0075).
    pub ui_catalog: Option<UiDelivery>,
    /// Who the agent is to be given the thread's tools as (`thread-tools/v1`, ADR 0023): the
    /// thread, the job, the agent, the caller and the depth. `None` for the verifier: it works in
    /// a context of its own and gets no tools on the author's thread. **Not a secret**: what
    /// authorises the agent is a token the adapter mints from this at send time, only when the
    /// live card lists the extension and the adapter has keys, and it never enters the request,
    /// the outbox or the log.
    pub thread_tools: Option<ToolsGrant>,
    /// The conversation this thread continues, told with its **first task** when the thread is a
    /// fork (ADR 0029): the adapter puts [`history_preamble`](orch_core::history_preamble) in front
    /// of the message's text, in the same text part. A fork is a new A2A context, so its agent has
    /// no task to continue and is told the earlier conversation instead. `None` for every other
    /// message (a thread that is not a fork, a task after the first, a UI action) and for the
    /// verifier, which is told nothing of the author's conversation (ADR 0002). Derived from the
    /// log when the task is sent, so a retry sends the same text; never stored in the outbox.
    pub history: Option<ForkHistory>,
    /// Send the message **into the running task** `task_id` as a steer (`steer/v1`, ADR 0036,
    /// `docs/api/steer-v1.md`): the adapter activates the extension, and the agent answers with the
    /// task, still working, once it holds the message. `false` for every other message. The adapter
    /// fails closed (ADR 0008): when the live card read for this call does not list the extension it
    /// sends nothing and answers [`AgentError::Unsupported`], so a message for a running task never
    /// reaches an agent that did not promise to read it. A steer carries `task_id` and the thread's
    /// context, no `reference_task_ids`, no release and no catalog; it carries the message's
    /// [`mentions`](Self::mentions), as a delegation does.
    pub steer: bool,
    /// The agents the message mentions (ADR 0026, `mentions/v1`), each with what the dispatcher
    /// could read of it from the registry when it sent: empty for a message that mentions none
    /// and for the verifier. An adapter puts them in the message only to an agent whose live card
    /// lists the `mentions/v1` extension (it names the agents the person addressed; it is
    /// never a way to run them), and says so in the activation.
    pub mentions: Vec<MentionInfo>,
    /// The access tier the person picked for the message (ADR 0061, `access-tier/v1`): the adapter
    /// activates the extension and puts it in the message's metadata when the live card it read
    /// for this very call still honours it, and otherwise **sends nothing** and answers
    /// [`AgentError::Unsupported`]: a tier is never dropped, and a message the person gave a tier
    /// never reaches an agent that would work under its default. `None` for a message that names
    /// none, a steer included when the person picked none, the verifier, and an asked agent whose
    /// mention pinned no cap. It is the tier the dispatcher **decided from the live card** (a
    /// named tier the card still honours, or the highest tier within the cap of the person's role),
    /// never the cap itself.
    pub tier: Option<orch_core::AccessTier>,
    /// The cap of the person's role (ADR 0061) the sender holds when `tier` is `None` **because the
    /// card it read for the decision listed no tier** (`App::tier_for_send` answered none for an
    /// agent that lists no `access-tier/v1`). The adapter reads the card again for this very call;
    /// if that read lists the extension by now (the agent was redeployed in between) it answers a
    /// retryable error and sends nothing, so that the sender decides again from the new card rather
    /// than the agent running the message at its own default. `None` for every other message.
    pub tier_cap: Option<orch_core::AccessTier>,
    /// The network tier the message is sent under, or the cap of the person's role when the card the
    /// sender read listed none (ADR 0062, `network-tier/v1`): the same rules as `tier` and
    /// `tier_cap`. Never set on an ask or a verification, which are sent no network tier.
    pub network: orch_core::NetworkPin,
    /// The interface locale the person's screen named for the message (ADR 0085, `locale/v1`),
    /// already checked when the message was written. The adapter activates the extension and puts
    /// the tag in the message's metadata only when the live card it reads for this very call lists
    /// the extension well formed; a card that does not list it, or lists it badly, gets the plain
    /// message, because a hint that cannot be delivered is dropped and is never a reason to send
    /// nothing (unlike the tier). `None` for a message that names none, and for the messages the
    /// orchestrator sends on the thread's behalf (a rework, an ask, the verifier), which carry no
    /// screen's language.
    pub locale: Option<orch_core::LocaleHint>,
    /// The model and reasoning effort picked for the message (ADR 0086), checked against the live card before anything is written, and carried as the tier is.
    pub pick: Option<orch_core::ModelPick>,
    /// What the agent is given of the model relay (`model-relay/v1`, ADR 0063): the models it may
    /// call through the orchestrator, and as whom. The adapter mints the token when it sends, only
    /// when the live card lists the extension, and then a pick is of these models. `None` when the
    /// deployment has no relay for the agent, and for the messages that never carry one (the
    /// verifier's, a team member's, a child session's).
    pub model_relay: Option<orch_core::RelayGrant>,
    /// The person's signed prompt for the message (ADR 0087; the owner's decision of 2026-12-03):
    /// the `COSE_Sign1` their app sent, checked at intake and passed on **byte for byte** — never
    /// decoded, re-encoded or verified here — with the binding (the CBOR preimage of the envelope's
    /// `p`) computed at intake, when the route could say it. The adapter puts both in the message's
    /// metadata under `prompt-statement/v1` **only when the live card lists the exact URI**, and
    /// nothing of it is stored in the log. `None` for a message that carries none and for the
    /// orchestrator's own messages (a rework, an ask, the verifier).
    pub signed_prompt: Option<orch_core::SignedPrompt>,
    /// The person the message is sent for (ADR 0126): the thread and the stamp the edge put on the
    /// request, carried in every input of a [`Wire::Compact`] agent as `caller`, `thread` and `iat`.
    /// With none, a compact call is not sent (nothing says who asks). A [`Wire::A2a`] agent never
    /// reads it.
    pub person: Option<PersonStamp>,
    /// Who the person is, for the signed assertion of `identity/v1` (ADR 0064, `docs/api/person-v1.md`):
    /// the thread, the job, the agent, who calls, the thread's owner and, when the deployment names
    /// the agent and the person linked one, their GitHub account. `None` for the verifier, for a
    /// child session's start and close, and when the deployment configures no assertion. **Not a
    /// secret**, and **not the assertion**: the adapter signs it at send time, only when the live card
    /// it reads for this very call lists the extension, and fails the send (nothing is sent) when
    /// that card says `required` and the adapter cannot sign. The owner never reaches the agent: the
    /// assertion carries a pseudonym. Never stored in the outbox or the log.
    pub identity: Option<orch_core::IdentityGrant>,
}

impl fmt::Debug for SendRequest {
    /// Every member. The person's signed prompt shows as the **lengths** of its strings, by its own
    /// `Debug`: a credential-shaped string must not reach a log line through a `{:?}` of a request
    /// (ADR 0087). [`AgentEndpoint`](Self::endpoint) redacts its bearer the same way.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendRequest")
            .field("endpoint", &self.endpoint)
            .field("message_id", &self.message_id)
            .field("context_id", &self.context_id)
            .field("task_id", &self.task_id)
            .field("reference_task_ids", &self.reference_task_ids)
            .field("content", &self.content)
            .field("attachments", &self.attachments)
            .field("data", &self.data)
            .field("files", &self.files)
            .field("release", &self.release)
            .field("ui_catalog", &self.ui_catalog)
            .field("thread_tools", &self.thread_tools)
            .field("history", &self.history)
            .field("steer", &self.steer)
            .field("mentions", &self.mentions)
            .field("tier", &self.tier)
            .field("tier_cap", &self.tier_cap)
            .field("network", &self.network)
            .field("locale", &self.locale)
            .field("pick", &self.pick)
            .field("signed_prompt", &self.signed_prompt)
            .field("person", &self.person)
            .field("identity", &self.identity)
            .finish()
    }
}

/// One mentioned agent as the addressed agent is told of it (`mentions/v1`,
/// `docs/api/mentions-v1.md` section 4): the reference the person sent, and the agent's display
/// name and card URL **as the registry gives them at send time**.
///
/// A mention the dispatcher could not resolve then (the registry is down, the agent was removed
/// since) has neither: it goes with its id, label and offsets only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MentionInfo {
    /// The mentioned agent.
    pub agent_id: AgentId,
    /// Its display name, from the registry; `None` when it could not be read.
    pub name: Option<String>,
    /// The label as it stands in the message text.
    pub label: String,
    /// Where the label begins in the text, in UTF-16 code units.
    pub start: u32,
    /// Where the label ends (exclusive), in UTF-16 code units.
    pub end: u32,
    /// The agent's card URL, from the registry; `None` when it could not be read.
    pub card_url: Option<String>,
}

/// A task on an agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskHandle {
    /// Agent.
    pub endpoint: AgentEndpoint,
    /// Task id.
    pub task_id: String,
    /// The person the call is made for (ADR 0126). A [`Wire::Compact`] agent is called with it in every
    /// input; with none the call is not sent. [`Wire::A2a`] agents never read it.
    pub person: Option<PersonStamp>,
}

/// How an envelope's idempotency key is scoped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdemKey {
    /// Unique per thread whatever the turn (artifact ids, message ids).
    Task(String),
    /// Unique per delivered outbox row: the dispatcher prefixes it with the row id.
    Turn(String),
}

/// One thing an agent reported, with its idempotency key and task bookkeeping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentEnvelope {
    /// Task the update belongs to.
    pub task_id: String,
    /// Context of the task.
    pub context_id: String,
    /// Task state this envelope implies, if any.
    pub task_state: Option<AgentTaskState>,
    /// Revision that produced it (ADR 0008 echo).
    pub revision: Option<String>,
    /// Idempotency key.
    pub key: IdemKey,
    /// The update; `None` when the envelope only carries bookkeeping.
    pub update: Option<AgentUpdate>,
    /// A piece of a reply the agent is still writing (`text-stream/v1`, ADR 0027): **never
    /// applied**. The dispatcher relays it on the wakeup port and drops it; the log gets the whole
    /// text once, as an ordinary [`AgentUpdate::Message`] under the stream's id. Always with
    /// `update: None`, whatever the key says.
    pub live: Option<LiveChunk>,
}

/// A polled view of a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskSnapshot {
    /// Task id.
    pub task_id: String,
    /// Context id.
    pub context_id: String,
    /// Current state.
    pub state: AgentTaskState,
    /// Serving revision.
    pub revision: Option<String>,
    /// What happened so far, as envelopes (same keys as the live stream produces).
    pub envelopes: Vec<AgentEnvelope>,
}

/// A stream of envelopes; it ends when the agent's stream ends.
pub type AgentStream = BoxStream<'static, Result<AgentEnvelope, AgentError>>;

/// Agent failure, classified so the dispatcher can decide between retry and give-up.
///
/// `Rejected`, `TaskNotFound`, `Unsupported` and `NotCancelable` carry the peer's own message.
/// `Unreachable` and `Protocol` describe this side; the transport error is their `source`
/// (adapters box theirs: ADR 0009) and may hold URLs, so it never reaches the chat log:
/// [`AgentError::public_detail`] is what may. `NotSent` is this side's refusal to send a message
/// without what it must carry; its detail is written for the chat.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AgentError {
    /// Could not reach the agent (connection, timeout, 5xx). Retryable.
    #[error("agent unreachable: {detail}")]
    Unreachable {
        /// What was attempted, without URLs or secrets.
        detail: String,
        /// The transport error.
        #[source]
        source: Option<BoxError>,
    },
    /// The agent refused the request for good (invalid params, extension required, release rejected).
    #[error("agent rejected the request: {0}")]
    Rejected(String),
    /// The agent does not know the task.
    #[error("task not found: {0}")]
    TaskNotFound(String),
    /// The agent does not support the operation.
    #[error("unsupported: {0}")]
    Unsupported(String),
    /// The task is already finished.
    #[error("task not cancelable: {0}")]
    NotCancelable(String),
    /// Unexpected protocol behaviour. Retryable (bounded).
    #[error("protocol error: {detail}")]
    Protocol {
        /// What was unexpected, without URLs or secrets.
        detail: String,
        /// The lower error.
        #[source]
        source: Option<BoxError>,
    },
    /// The agent refused the orchestrator's credentials, or wants some it was not given.
    #[error("agent refused the credentials: {detail}")]
    Unauthenticated {
        /// What was refused.
        detail: String,
    },
    /// The agent (or a proxy in front of it) asked the orchestrator to slow down.
    #[error("agent rate limited the request")]
    RateLimited {
        /// How long the peer asked to wait, when it said.
        retry_after: Option<Duration>,
    },
    /// Nothing was sent, because this side could not give the message what it must carry: an
    /// ask's grant (`Caller::Ask`) to an agent whose live card lists `thread-tools/v1`, when the
    /// adapter has no issuer or the token could not be minted (ADR 0026, amended 2026-10-17: an
    /// asked agent that gets no token cannot tell the ask from a person's run). The deployment's
    /// configuration, or a bug: never the agent's doing, and never cured by a retry
    /// ([`ErrorClass::Internal`], so that an operator is told).
    #[error("the message was not sent: {detail}")]
    NotSent {
        /// Why, in this side's words, without URLs or secrets: what the chat may show.
        detail: String,
    },
    /// Nothing was sent **yet**, because what this side must carry is not available at this
    /// moment and will be: the prompt signer has no certificate it may sign with while it renews
    /// one (ADR 0087). Retryable ([`ErrorClass::Transient`]), so the message waits instead of being
    /// dead-lettered; the detail holds no key, token or URL.
    #[error("the message waits: {detail}")]
    Unavailable {
        /// What is missing, in this side's words, without URLs or secrets.
        detail: String,
    },
    /// The agent's own checks refused the answer to a question set (`questions/v1`, ADR 0129) with
    /// the contract's closed code: what an in-process engine does when the run no longer waits on
    /// the set, or the answer breaks a rule the application's check did not see. The same value the
    /// application's own check answers with (422), so the two refusals read alike. Nothing was
    /// delivered and the run keeps waiting. Its class is the code's: [`ErrorClass::Rejected`] for
    /// `not_pending`, [`ErrorClass::Invalid`] for the others.
    #[error("the answer to the questions is refused ({}): {}", .0.code, .0.detail)]
    AnswerRefused(orch_core::QuestionAnswerError),
}

impl AgentError {
    /// The agent could not be reached.
    pub fn unreachable(detail: impl Into<String>) -> Self {
        AgentError::Unreachable {
            detail: detail.into(),
            source: None,
        }
    }

    /// The agent behaved unexpectedly.
    pub fn protocol(detail: impl Into<String>) -> Self {
        AgentError::Protocol {
            detail: detail.into(),
            source: None,
        }
    }

    /// The agent refused the credentials.
    pub fn unauthenticated(detail: impl Into<String>) -> Self {
        AgentError::Unauthenticated {
            detail: detail.into(),
        }
    }

    /// The message was not sent, for want of what it must carry.
    pub fn not_sent(detail: impl Into<String>) -> Self {
        AgentError::NotSent {
            detail: detail.into(),
        }
    }

    /// Keeps `source` as the cause of an `Unreachable` or `Protocol` error; the other variants
    /// carry peer text and have no source, so they are returned unchanged.
    #[must_use]
    pub fn with_source(mut self, source: impl Into<BoxError>) -> Self {
        match &mut self {
            AgentError::Unreachable { source: slot, .. }
            | AgentError::Protocol { source: slot, .. } => *slot = Some(source.into()),
            AgentError::Rejected(_)
            | AgentError::TaskNotFound(_)
            | AgentError::Unsupported(_)
            | AgentError::NotCancelable(_)
            | AgentError::Unauthenticated { .. }
            | AgentError::RateLimited { .. }
            | AgentError::NotSent { .. }
            | AgentError::Unavailable { .. }
            | AgentError::AnswerRefused(_) => {}
        }
        self
    }

    /// What may be shown to the chat's users: the agent's own message where it gave one that is
    /// about the request, otherwise fixed text for the class. Never transport text (URLs,
    /// proxy bodies): that goes to the operator through [`report`](orch_core::report).
    pub fn public_detail(&self) -> String {
        match self {
            AgentError::Rejected(m)
            | AgentError::TaskNotFound(m)
            | AgentError::Unsupported(m)
            | AgentError::NotCancelable(m) => m.clone(),
            AgentError::Unreachable { .. } => "the agent could not be reached".to_owned(),
            AgentError::Protocol { .. } => "the agent sent an unexpected response".to_owned(),
            AgentError::Unauthenticated { .. } => {
                "the agent did not accept the orchestrator's credentials".to_owned()
            }
            AgentError::RateLimited { .. } => "the agent is limiting requests".to_owned(),
            AgentError::NotSent { detail } | AgentError::Unavailable { detail } => detail.clone(),
            AgentError::AnswerRefused(refused) => refused.detail.clone(),
        }
    }
}

impl Classify for AgentError {
    fn class(&self) -> ErrorClass {
        match self {
            AgentError::Unreachable { .. } | AgentError::Protocol { .. } => ErrorClass::Transient,
            AgentError::RateLimited { .. } => ErrorClass::RateLimited,
            AgentError::Unauthenticated { .. } => ErrorClass::Unauthenticated,
            AgentError::Rejected(_) => ErrorClass::Invalid,
            AgentError::TaskNotFound(_) => ErrorClass::NotFound,
            AgentError::Unsupported(_) => ErrorClass::Unsupported,
            AgentError::NotCancelable(_) => ErrorClass::Rejected,
            AgentError::NotSent { .. } => ErrorClass::Internal,
            AgentError::Unavailable { .. } => ErrorClass::Transient,
            AgentError::AnswerRefused(refused) => {
                if refused.code == orch_core::AnswerCode::NotPending {
                    ErrorClass::Rejected
                } else {
                    ErrorClass::Invalid
                }
            }
        }
    }

    fn retry_after(&self) -> Option<Duration> {
        match self {
            AgentError::RateLimited { retry_after } => *retry_after,
            _ => None,
        }
    }
}

/// Talking to a delegated agent. Protocol adapters (A2A, …) implement this.
pub trait AgentClient: Send + Sync + 'static {
    /// Reads the live agent card.
    fn read_card(
        &self,
        ep: &AgentEndpoint,
    ) -> impl Future<Output = Result<AgentCardInfo, AgentError>> + Send;

    /// Sends a message and streams the agent's progress (the first envelope names the task).
    fn send_stream(
        &self,
        req: SendRequest,
    ) -> impl Future<Output = Result<AgentStream, AgentError>> + Send;

    /// Re-attaches to a running task (A2A `SubscribeToTask`). Fails with
    /// [`AgentError::TaskNotFound`] for a finished task.
    fn resubscribe(
        &self,
        task: &TaskHandle,
    ) -> impl Future<Output = Result<AgentStream, AgentError>> + Send;

    /// Polls a task (A2A `GetTask`).
    fn get_task(
        &self,
        task: &TaskHandle,
    ) -> impl Future<Output = Result<TaskSnapshot, AgentError>> + Send;

    /// Cancels a task (A2A `CancelTask`).
    fn cancel(
        &self,
        task: &TaskHandle,
    ) -> impl Future<Output = Result<TaskSnapshot, AgentError>> + Send;

    /// Best-effort recovery after a crash between sending and recording: finds the task created
    /// by `message_id` in `context_id`, which is `None` when the message was sent without one
    /// (the first message of a thread, ADR 0055: the agent made the context, and the dispatcher
    /// never learned it). `Ok(None)` if not found or unsupported.
    fn find_task_by_message(
        &self,
        ep: &AgentEndpoint,
        person: Option<&PersonStamp>,
        context_id: Option<&str>,
        message_id: &str,
    ) -> impl Future<Output = Result<Option<String>, AgentError>> + Send;

    /// Has the agent forget everything it keeps for the project of `grant` (`forgetAll` of `memory/v1`,
    /// `docs/api/shared-projects-v1/memory.md`), for the person of `grant`, who owns it: how many entries
    /// went, or `None` when nothing was sent, because the agent cannot hold any (it reads no project of a
    /// message, or this process signs no assertion) or its live card does not offer to forget. Asking
    /// again is harmless. **Not required**: the default is `None`, for an adapter whose agents keep none.
    ///
    /// # Errors
    /// [`AgentError`] when the card cannot be read, or the agent did not say that it forgot.
    fn forget_project(
        &self,
        ep: &AgentEndpoint,
        person: &PersonStamp,
        grant: &IdentityGrant,
    ) -> impl Future<Output = Result<Option<u64>, AgentError>> + Send {
        let _ = (ep, person, grant);
        async { Ok(None) }
    }

    /// One operation of `memory/v1` (`docs/api/memory-v1/lessons.md`), for the person of `grant` and, when the
    /// grant names one, as a person of that project: no other place of a project answers. `None` when nothing
    /// was sent, because the live card does not offer it, or this process signs no assertion. **Not
    /// required**: the default is `None`, for an adapter whose agents keep none.
    ///
    /// # Errors
    /// [`AgentError::Unsupported`] when the person may not delete the lesson; every other when the agent
    /// could not be asked, or did not answer as the contract says.
    fn lesson_call(
        &self,
        ep: &AgentEndpoint,
        person: &PersonStamp,
        grant: &IdentityGrant,
        call: LessonCall,
    ) -> impl Future<Output = Result<Option<LessonAnswer>, AgentError>> + Send {
        let _ = (ep, person, grant, call);
        async { Ok(None) }
    }

    /// One operation of `schedules/v1` (`docs/api/schedules-v1.md`, `source: "agent"`). The adapter
    /// reads the live card for this call and answers [`AgentScheduleError::NotOffered`], sending
    /// nothing, when it does not list the extension (ADR 0008). **Not required**: the default is
    /// `NotOffered`, so an adapter whose agents keep no schedules adds nothing.
    fn schedule_call(
        &self,
        ep: &AgentEndpoint,
        call: ScheduleCall,
    ) -> impl Future<Output = Result<ScheduleAnswer, AgentScheduleError>> + Send {
        let _ = (ep, call);
        async { Err(AgentScheduleError::NotOffered) }
    }

    /// The tasks the agent started for the caller's schedules (contexts `schedule/<id>@<due>`) that
    /// were last updated at or after `since`, newest page first, **bounded** (a few pages). Same
    /// live-card rule and default as [`schedule_call`](Self::schedule_call).
    fn scheduled_firings(
        &self,
        ep: &AgentEndpoint,
        since: Timestamp,
    ) -> impl Future<Output = Result<Vec<ScheduledFiring>, AgentScheduleError>> + Send {
        let _ = (ep, since);
        async { Err(AgentScheduleError::NotOffered) }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    #[test]
    fn a_card_with_no_input_modes_is_unknown_at_intake_and_none_at_the_send() {
        use std::collections::BTreeSet;

        use orch_core::KnownExtension;

        use super::{declared_parts_refusal, parts_refusal};

        let none: [&str; 0] = [];
        let listed = BTreeSet::from([KnownExtension::FileRefs]);
        let bare = BTreeSet::new();
        // no list at all: the intake refuses nothing, the send (the adapter's rule) takes none
        assert_eq!(
            declared_parts_refusal(&none, &bare, ["image/png"], ["application/json"]),
            None
        );
        assert!(parts_refusal(&none, &bare, ["image/png"], []).is_some());
        // a list that leaves the type out is a refusal at the intake too
        assert!(declared_parts_refusal(&["text/plain"], &listed, ["image/png"], []).is_some());
        assert!(declared_parts_refusal(&["image/*"], &bare, ["image/png"], []).is_some());
        // and one that lists it, with the extension, is not
        assert_eq!(
            declared_parts_refusal(&["image/*"], &listed, ["image/png"], []),
            None
        );
    }

    #[test]
    fn input_modes_match_the_type_its_wildcard_and_everything() {
        use super::lists_media_type;
        let modes = ["text/plain", "Image/*; q=1", "application/json"];
        assert!(lists_media_type(&modes, "text/plain"));
        assert!(lists_media_type(&modes, "text/plain; charset=utf-8"));
        assert!(lists_media_type(&modes, "image/png"));
        assert!(lists_media_type(&modes, "APPLICATION/JSON"));
        assert!(!lists_media_type(&modes, "text/csv"));
        assert!(!lists_media_type(&modes, "application/pdf"));
        assert!(lists_media_type(&["*/*"], "application/pdf"));
    }

    #[test]
    fn an_empty_list_and_a_malformed_type_match_nothing() {
        use super::lists_media_type;
        assert!(!lists_media_type::<&str>(&[], "text/plain"));
        for bad in ["", "text", "/plain", "text/", "*/*", "image/*"] {
            assert!(!lists_media_type(&["*/*"], bad), "{bad}");
        }
    }

    use super::*;

    fn all() -> Vec<AgentError> {
        vec![
            AgentError::unreachable("card fetch failed"),
            AgentError::Rejected("bad params".into()),
            AgentError::TaskNotFound("t1".into()),
            AgentError::Unsupported("nope".into()),
            AgentError::NotCancelable("done".into()),
            AgentError::protocol("odd answer"),
            AgentError::unauthenticated("401"),
            AgentError::RateLimited { retry_after: None },
            AgentError::not_sent("the ask was not sent: no thread-tools token could be minted"),
            AgentError::Unavailable {
                detail: "the prompt signer is unavailable".into(),
            },
            AgentError::AnswerRefused(orch_core::QuestionAnswerError {
                code: orch_core::AnswerCode::TooFew,
                question: Some("q".into()),
                detail: "pick one".into(),
            }),
            AgentError::AnswerRefused(orch_core::QuestionAnswerError {
                code: orch_core::AnswerCode::NotPending,
                question: None,
                detail: "not the set".into(),
            }),
        ]
    }

    #[test]
    fn debug_never_prints_the_bearer() {
        let ep = AgentEndpoint::a2a(
            AgentId::new("coder"),
            "https://coder.example.com/card.json",
            Some("s3cret".into()),
        );
        let text = format!("{ep:?} {:?}", ep.transport);
        assert!(!text.contains("s3cret"), "{text}");
        assert!(text.contains("<redacted>") && text.contains("coder.example.com"));
        assert!(
            !format!("{:?}", AgentEndpoint::a2a(AgentId::new("a"), "u", None)).contains("redacted")
        );
    }

    #[test]
    fn debug_never_prints_the_prompt_signature() {
        let envelope = "eyJhbGciOiJFZERTQSJ9..c2lnbmF0dXJl";
        let request = SendRequest {
            endpoint: AgentEndpoint::a2a(
                AgentId::new("coder"),
                "https://coder.example.com/card.json",
                None,
            ),
            message_id: "row-1".into(),
            context_id: None,
            task_id: None,
            reference_task_ids: Vec::new(),
            content: SendContent::Text("hi".into()),
            attachments: Vec::new(),
            data: Vec::new(),
            files: Vec::new(),
            release: None,
            ui_catalog: None,
            thread_tools: None,
            history: None,
            steer: false,
            mentions: Vec::new(),
            tier: None,
            tier_cap: None,
            network: orch_core::NetworkPin::default(),
            locale: None,
            pick: None,
            signed_prompt: Some(orch_core::SignedPrompt {
                envelope: envelope.to_owned().into(),
                binding: Some("binding-as-sent".to_owned().into()),
                content: None,
                forwarded_props: None,
                pledge: None,
            }),
            identity: None,
            person: None,
            model_relay: None,
        };
        let text = format!("{request:?}");
        for value in [envelope, "binding-as-sent"] {
            assert!(!text.contains(value), "{value}: {text}");
        }
        assert!(
            text.contains(&format!("envelope: <{} bytes>", envelope.len()))
                && text.contains("binding: Some(<15 bytes>)"),
            "{text}"
        );
        let none = SendRequest {
            signed_prompt: None,
            ..request
        };
        assert!(format!("{none:?}").contains("signed_prompt: None"));
    }

    #[test]
    fn debug_of_a_request_shows_no_file_name_and_has_no_url() {
        let meta = crate::ArtifactMeta::of("image/png", None, b"x");
        let attachment = SendAttachment {
            key: meta.key(orch_core::ThreadId(uuid::Uuid::nil())),
            media_type: "image/png".into(),
            filename: Some("holiday-photo.png".into()),
        };
        let request = SendRequest {
            endpoint: AgentEndpoint::local(AgentId::new("a"), "echo"),
            message_id: "row-1".into(),
            context_id: None,
            task_id: None,
            reference_task_ids: Vec::new(),
            content: SendContent::Text("hi".into()),
            attachments: vec![attachment.clone()],
            data: Vec::new(),
            files: Vec::new(),
            release: None,
            ui_catalog: None,
            thread_tools: None,
            history: None,
            steer: false,
            mentions: Vec::new(),
            tier: None,
            tier_cap: None,
            network: orch_core::NetworkPin::default(),
            locale: None,
            pick: None,
            signed_prompt: None,
            identity: None,
            person: None,
            model_relay: None,
        };
        let text = format!("{request:?}");
        assert!(!text.contains("holiday-photo"), "{text}");
        assert!(!text.contains("://"), "{text}");
        assert!(
            text.contains(&attachment.key.sha256_hex()) && text.contains("image/png"),
            "{text}"
        );
        assert!(text.contains("<17 bytes>"), "{text}");
    }

    #[tokio::test]
    async fn links_over_a_store_that_cannot_presign_are_unsupported() {
        let links = PresignedLinks::new(
            std::sync::Arc::new(crate::NoArtifacts),
            Duration::from_secs(60),
        );
        let key = crate::ArtifactMeta::of("text/plain", None, b"x")
            .key(orch_core::ThreadId(uuid::Uuid::nil()));
        let err = links.link(&key).await.unwrap_err();
        assert!(matches!(err, ArtifactError::Unsupported), "{err}");
    }

    #[test]
    fn a_local_endpoint_names_its_kind_and_carries_no_secret() {
        let ep = AgentEndpoint::local(AgentId::new("helper"), "echo");
        assert_eq!(
            ep.transport,
            AgentTransport::Local {
                name: "echo".into()
            }
        );
        assert_ne!(ep, AgentEndpoint::a2a(AgentId::new("helper"), "echo", None));
        let text = format!("{ep:?}");
        assert!(text.contains("Local") && text.contains("echo"), "{text}");
    }

    #[test]
    fn class_table() {
        for e in all() {
            // Exhaustive: a new variant forces a class decision.
            let expected = match &e {
                AgentError::Unreachable { .. } => ErrorClass::Transient,
                AgentError::Protocol { .. } => ErrorClass::Transient,
                AgentError::RateLimited { .. } => ErrorClass::RateLimited,
                AgentError::Unauthenticated { .. } => ErrorClass::Unauthenticated,
                AgentError::Rejected(_) => ErrorClass::Invalid,
                AgentError::TaskNotFound(_) => ErrorClass::NotFound,
                AgentError::Unsupported(_) => ErrorClass::Unsupported,
                AgentError::NotCancelable(_) => ErrorClass::Rejected,
                AgentError::NotSent { .. } => ErrorClass::Internal,
                AgentError::Unavailable { .. } => ErrorClass::Transient,
                AgentError::AnswerRefused(refused) => {
                    if refused.code == orch_core::AnswerCode::NotPending {
                        ErrorClass::Rejected
                    } else {
                        ErrorClass::Invalid
                    }
                }
            };
            assert_eq!(e.class(), expected, "{e}");
            assert_eq!(e.is_retryable(), expected.is_retryable());
        }
    }

    #[test]
    fn retry_after_comes_from_rate_limiting_only() {
        let e = AgentError::RateLimited {
            retry_after: Some(Duration::from_secs(7)),
        };
        assert_eq!(e.retry_after(), Some(Duration::from_secs(7)));
        assert_eq!(AgentError::unreachable("x").retry_after(), None);
    }

    #[test]
    fn the_source_is_kept_and_never_printed_twice() {
        let cause = std::io::Error::other("connection refused to http://10.0.0.1/secret");
        let e = AgentError::unreachable("card fetch failed").with_source(cause);
        assert!(std::error::Error::source(&e).is_some());
        assert!(!e.to_string().contains("connection refused"));
        assert_eq!(
            orch_core::report(&e),
            "agent unreachable: card fetch failed: connection refused to http://10.0.0.1/secret"
        );
    }

    #[test]
    fn public_detail_never_carries_transport_text() {
        let cause = std::io::Error::other("dial http://internal.example:9/token=abc");
        let e = AgentError::unreachable("card fetch failed").with_source(cause);
        assert_eq!(e.public_detail(), "the agent could not be reached");
        assert_eq!(
            AgentError::Rejected("release nightly is unknown".into()).public_detail(),
            "release nightly is unknown"
        );
        for e in all() {
            let d = e.public_detail();
            assert!(!d.contains("http"), "{d}");
        }
    }
}
