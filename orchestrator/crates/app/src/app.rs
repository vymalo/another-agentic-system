use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use orch_core::{
    AccessTier, AgentId, AgentInfo, AgentTarget, AgentUpdate, AskLimits, Event, GatePolicy, Input,
    LiveText, LocaleHint, Mention, ModelPick, Origin, TaskKind, ThreadId, ThreadRecord, Timestamp,
    UiCatalogData, UserId, report,
};
pub use orch_ports::Received;
use orch_ports::{
    AgentBinding, AgentCardInfo, ArtifactKey, Clock, InboxLease, Lease, OutboxFinal, OutboxStats,
    PersonStamp, Ports, RedirectUri, SourceStatus, ThreadStore, Topic, Wakeup,
};

#[path = "child_sessions.rs"]
mod child_sessions;
pub use child_sessions::{ChildSessionDrop, ChildSessionStats};
mod access;
mod agent_copies;
mod agents;
mod attachments;
mod commit;
mod forks;
pub use attachments::{AttachmentRefusal, StoredAttachment};
pub(crate) mod chat_documents;
pub(crate) mod chat_files;
mod my_files;
mod person_files;
pub use chat_files::{
    CHAT_FILE_WINDOW, ChatFile, ChatFileBy, ChatFiles, KeepFileError, NewChatFile,
};
pub use my_files::{
    MY_FILE_CHATS, MY_FILES_MAX_PAGE, MY_FILES_PAGE, MY_FILES_SEARCHED, MyFile, MyFileChat,
    MyFilesPage, MyFilesRequest,
};
pub use person_files::{JoinedFile, MAX_PARTS, PART_NAME, PartsOfFile, PersonFile};
mod thread_artifacts;
pub use thread_artifacts::{
    ARTIFACT_LIST_WINDOW, ThreadArtifact, ThreadArtifactVersion, ThreadArtifacts, fold_artifacts,
};
mod delete;
pub use agent_copies::AgentCopyStats;
pub use delete::{DeleteStats, LateSource};
mod downloads;
pub use downloads::{DownloadMode, DownloadModeError, ReadableFile};
mod echo;
pub use echo::TierStats;
pub(crate) mod github_events;
mod history;
mod import;
mod load;
mod messages;
mod reads;
mod threads;
pub use import::ImportedThread;
mod tools;
pub use history::{HistorySettings, HistoryStats};
pub use load::{LoadStats, PoolProbe, PoolReading, SubscriberGuard};
mod checkpoints;
pub use checkpoints::{CheckpointAnswered, CheckpointAsked};
mod comments;
mod handoffs;
pub use comments::{CommentPage, NewComment, PinChange};
mod team_members;
pub use team_members::TeamRosterView;
mod read_thread;
pub use handoffs::HandoffAnswered;
pub use read_thread::{ThreadRead, ThreadSummary};
mod team_turns;
pub(crate) use team_turns::Settle;
pub use team_turns::{TeamSettings, TeamTurnWritten};
mod sessions;
pub use sessions::{ChildCloseState, StartChildSession};
mod share;
pub use share::{AGENT_NAME_WAIT, SharedRead};
mod account;
mod account_stops;
mod approvals;
pub use approvals::PendingApproval;
mod answer_ratings;
mod answer_reports;
mod api_keys;
pub(crate) use api_keys::KeyStanding;
mod account_sharing;
mod agent_memory;
mod blocks;
mod cloud_agent_sharing;
mod cloud_agents;
mod devices;
mod identity;
mod learning;
mod lessons;
mod limits;
mod links;
mod memory;
mod memory_scopes;
mod model_keys;
mod model_relay;
pub use model_relay::{ModelRelaySettings, RelayClosed, RelaySeat};
mod notify;
mod person_roles;
mod project_agents;
mod project_copies;
pub use project_agents::ProjectAgentView;
mod key_pledges;
mod project_chats;
mod project_line;
mod project_memory;
mod project_statement;
mod projects;
mod proof;
mod safety_stops;
mod settings;
mod signup;
mod skill_library;
mod task_proposals;
mod unattended;
pub use unattended::limit_key_of;
mod uploads;
pub use account::{
    AccountEraseSettings, AccountEraseSettingsError, AccountErased, AccountRefusal, EraseStores,
    MAX_KEEP_DAYS, MIN_PSEUDONYM_KEY_BYTES,
};
pub use account_sharing::{
    AccountSharingRefusal, AccountSharingSettings, AccountSharingStore, AccountSharingView,
    SharingCaps,
};
pub use agent_memory::{AgentMemory, NoteAnswer, NoteCall, NoteFailure};
pub use answer_reports::{AnswerReportRequest, AnswerReportStats};
pub use api_keys::{
    API_KEY_LEN, API_KEY_PREFIX, ApiKeyAuthError, ApiKeyRefusal, ApiKeyRequest, ApiKeySettings,
    ApiKeyStats, ApiKeyStore, CreatedApiKey, DEFAULT_API_KEY_DAYS, LAST_USED_GRANULARITY,
    MAX_ACTIVE_API_KEYS, MAX_API_KEY_DAYS, is_api_key_bearer,
};
pub use blocks::{BlockRefusal, BlockStore, KillSwitchSettings};
pub use cloud_agent_sharing::IssuedCloudAgentInvitation;
pub use devices::{
    AddressVault, Delivering, DeviceRefusal, DeviceRegistration, DeviceSettings,
    DeviceSubscription, NotificationsPublic, PushDelivery, SealedByStore, VaultError,
    address_digest,
};
pub use identity::{IdentitySettings, LinkSource};
pub use key_pledges::{KeyPledgeSettings, KeyPledgeStore};
pub use lessons::{
    DEFAULT_LESSON_PAGE, LessonThread, LessonsForgotten, LessonsOf, LessonsPage, LessonsPlace,
    LessonsPlaces, ListedLesson, MAX_LESSON_PAGE,
};
pub use limits::{LimitsRefusal, LimitsSettings, ProfileStore};
pub use links::{LeaseCall, LeaseRefusal, LinkFlows, LinkSettings, LinkView, MyLinks};
pub use memory::{
    DEFAULT_MEMORY_PAGE, MAX_MEMORY_AGENT_BYTES, MAX_MEMORY_AGENTS, MAX_MEMORY_PAGE, MemoryPage,
    MemoryRefusal, PersonMemorySettings, PersonMemoryStore,
};
pub use memory_scopes::{
    DEFAULT_MEMORY_SEARCH, MEMORY_SCOPE_PREFIX, MemoryEntry, MemoryKind, MemoryMatches,
    MemoryScope, MemorySearch,
};
pub(crate) use notify::notification_ttl;
pub use notify::{PresenceGuard, Told, notify_row_id};
pub use person_roles::{
    MAX_FOLLOW_ROLES_MAX_AGE_HOURS, PersonRolesSettings, PersonRolesStore, RECORD_GRANULARITY,
};
pub use project_chats::{ProjectRun, ProjectThread, ProjectThreadPage};
pub use project_statement::ProjectAccess;
pub use projects::{IssuedProjectInvitation, PROJECT_INVITATION_DAYS, ProjectUsage, SeenProject};
pub(crate) use proof::refuses_started_agent;
pub use proof::{ProofSettings, ProofStore};
pub use safety_stops::SafetyStopStats;
pub use settings::{SUPPORTED_LANGUAGES, TEST_PUSH_TTL};
pub use signup::{
    CreatedInvitation, DEFAULT_INVITE_DAYS, INVITE_TOKEN_PREFIX, InvitationState, MAX_INVITE_DAYS,
    SignupRefusal, SignupSettings, SignupStore,
};
pub use skill_library::{SkillLibrarySettings, SkillLibraryStore, SkillLibraryView};
pub use uploads::{
    JobFiles, UploadCaller, UploadRefusal, UploadRequest, UploadSettings, UploadSettingsError,
    UploadSlot,
};
mod clients;
pub use clients::ClientStats;
mod retention_counters;
pub use retention_counters::RetentionStats;
mod usage;
pub(crate) use usage::sandbox_rejection;
pub use usage::{
    DEFAULT_USAGE_BREAKDOWN_LIMIT, DEFAULT_USAGE_RETENTION_MONTHS, MAX_USAGE_BREAKDOWN_LIMIT,
    UsageBreakdownView, UsageDrop, UsageSettings, UsageStats,
};

use crate::dispatcher::FileLimits;
use crate::provisioning::{PrivateProvisioning, Provisioning};
use crate::sharing::{SharingCounters, SharingSettings};
use crate::{
    Access, AgentDirectory, AppError, Denied, GateError, GateLayer, GateRules, Policy,
    PublicConfig, Requester, TaskSettings, check_catalog_schemas,
};
use child_sessions::ChildSessionCounters;
use clients::ClientCounters;
use delete::DeleteCounters;
use echo::EchoCounters;
pub use github_events::{GithubRouted, github_message};
use history::HistoryCounters;
use orch_user_tools::{AuthorizeLocks, ToolServerInfo};
use usage::UsageCounters;

/// Most events an export reads unless [`AppConfig::max_export_events`] says otherwise; a longer
/// log is exported up to here and says so.
pub const DEFAULT_MAX_EXPORT_EVENTS: usize = 50_000;
/// Most bytes of serialized events (compact JSON) an export reads unless
/// [`AppConfig::max_export_bytes`] says otherwise. The event count alone does not bound memory:
/// an event may carry up to 100 000 characters of text.
pub const DEFAULT_MAX_EXPORT_BYTES: usize = 32 * 1024 * 1024;
/// Events read from the store per page when a whole log is read: an export, what the person said.
const LOG_PAGE: u32 = 500;
/// How long a stream that has heard nothing waits before it looks for its thread's row again, to
/// end when the thread was deleted (ADR 0043) even if the notification of the delete was missed.
const RECHECK_ROW: Duration = Duration::from_secs(5);

/// How often a commit that found no room asks again while it waits for a slot (ADR 0081,
/// decision 4). The whole wait is bounded by the role's `admissionWaitSecs`.
const ADMISSION_POLL: Duration = Duration::from_millis(250);

/// The key of the file `sha256` of `thread`. A hash that is not 64 lowercase hex digits is
/// [`AppError::NotFound`], like a file that is not there.
fn artifact_key(thread: ThreadId, sha256: &str) -> Result<ArtifactKey, AppError> {
    ArtifactKey::parse(&format!("threads/{thread}/{sha256}")).map_err(|_| AppError::NotFound)
}

/// The bytes `value` takes as compact JSON, counted without building the text.
fn serialized_len(value: &impl serde::Serialize) -> usize {
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 += buf.len();
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    // An event serialises without failing (strings, numbers and enums); were it to, the part
    // counted so far is what there is.
    let _ = serde_json::to_writer(&mut count, value);
    count.0
}
/// The most searches one process runs at the same time, for everybody and every surface: a search over a large
/// index is the costliest read of the API, and a limit per person does not bound the sum of many people. Over it
/// a search is refused at once (no queue: a queue under a slow database only holds connections longer).
pub const MAX_CONCURRENT_SEARCHES: usize = 8;
const MAX_TEXT_CHARS: usize = 100_000;
const MAX_SOURCE_CHARS: usize = 64;
const MAX_INBOX_KEY_CHARS: usize = 256;
/// Most bytes of text a stored CI report may carry (its summary is the bulk of it).
const MAX_REPORT_BYTES: usize = 64 * 1024;
const MAX_TITLE_CHARS: usize = 200;

/// Tunables of the thread service.
#[derive(Debug, Clone)]
pub struct AppConfig {
    /// How long to wait for an agent card when listing agents or validating a release.
    pub card_timeout: Duration,
    /// Safety poll of the event stream when no wakeup arrives.
    pub stream_poll: Duration,
    /// Attempts of the optimistic commit loop.
    pub max_commit_attempts: u32,
    /// Most events [`App::export_thread`] reads; a longer log is exported up to here, flagged
    /// as truncated. Bounds the time of one export, and with `max_export_bytes` its memory.
    pub max_export_events: usize,
    /// Most bytes of serialized events (compact JSON, one comma per event) an export reads; a log
    /// that would take more is exported up to the last event that fits, flagged as truncated.
    /// Either bound cuts, and either keeps the head of the log: `seq` 1 to the last event read,
    /// with no gap.
    pub max_export_bytes: usize,
    /// The verification gate a new thread starts under; it is copied into the thread's job, so
    /// changing it never affects a running job (ADR 0016). The default requires nothing: an
    /// agent finishing is enough, as before the gate existed.
    pub gate: GatePolicy,
    /// The `gate` key of each agent's `AGENTS_FILE` entry: the layer between the deployment's
    /// gate and a thread's request (ADR 0018). Validated at startup by
    /// [`GateRules::validate`]; an agent without an entry runs under `gate` as it is.
    pub target_gates: BTreeMap<AgentId, GateLayer>,
    /// What a target or a thread may ask of the gate: which sources this build honours and the
    /// most attempts it may raise the limit to.
    pub gate_rules: GateRules,
    /// Whether a step's input and output are recorded (ADR 0030). `true` by default: a step
    /// carries what its tool was called with and what it returned, redacted and capped by the
    /// core. `false` drops both before the core sees them (the core is pure and has no
    /// configuration), so a step is its label and detail only.
    pub record_step_io: bool,
    /// The utility tasks that use a model (ADR 0005, ADR 0035), each with the endpoint, model,
    /// guidance and limits it runs with. A task that is absent is **off**: no outbox row is
    /// written for it and no model is ever asked. The default has none: a thread keeps the first
    /// words of its first message and has no description.
    pub tasks: BTreeMap<TaskKind, TaskSettings>,
    /// The voice note task (`tasks.transcription`): on by default.
    pub transcription: crate::TranscriptionSettings,
    /// What `GET /api/config` says: the `ui` section of the configuration file, for the web.
    pub public: PublicConfig,
    /// The limits on the files an agent hands over (ADR 0032: `artifacts.maxFileBytes`,
    /// `artifacts.maxPerJobBytes`, and 50 files a job), enforced by the dispatcher before it puts a
    /// file in the artifact store. Without a store every file is refused as "could not be kept".
    pub files: FileLimits,
    /// Which roles may do what (ADR 0033: `auth.roles` and `auth.defaultRole`). The default is the
    /// ADR's `user` and `admin`, and everyone without a known role a `user`, so that a process
    /// that configures none behaves as before roles existed.
    pub policy: Policy,
    /// The MCP servers a person may attach to a conversation (ADR 0024: `toolServers` of the
    /// configuration), in the order the web lists them. Only the public part: the URL and the
    /// credentials of a server belong to the relay and never reach the application. Empty: nothing
    /// is attachable.
    pub tool_servers: Vec<ToolServerInfo>,
    /// What an ask is checked against (ADR 0026: `asks` of the configuration): how deep a chain of
    /// asks goes, how many a job makes, how many run at once and for how long. The defaults are
    /// the owner's (depth 2, 16 per job, 4 running, 1800 s).
    pub asks: AskLimits,
    /// Whether a thread can be shared by a link, and under what cap (ADR 0040: `sharing` of the
    /// configuration). The default is `disabled`: a process that configures nothing shares
    /// nothing.
    pub sharing: SharingSettings,
    /// What each account of several members allows of links to its chats (ADR 0152). `None`: every account stays at the
    /// default, its members alone, and nobody can change it.
    pub account_sharing: Option<AccountSharingSettings>,
    /// What one page of a thread's history may hold (ADR 0059: `server.history` of the
    /// configuration).
    pub history: HistorySettings,
    /// What a team thread's hand-offs wait for (ADR 0074: `teams` of the configuration).
    pub teams: TeamSettings,
    /// Large files by a presigned upload (`uploads/v1`, ADR 0058: `artifacts.upload` of the
    /// configuration): the limits an agent is told and the key the upload ids are signed with.
    /// `None` (the default) offers none. The extension is activated only while the artifact store
    /// can presign ([`App::upload_offer`]).
    pub uploads: Option<UploadSettings>,
    /// What the dispatcher tells an agent of the person (`identity/v1`, ADR 0064: `person` of the
    /// configuration): the claims each agent may be given and, when linking is configured, the store
    /// the person's link is read from at every send. `None` (the default) signs no assertion.
    pub identity: Option<IdentitySettings>,
    /// The accounts a person may link (ADR 0064: `links` of the configuration): the flow that does it.
    /// `None` (the default) links nothing; the routes of the links then say so.
    pub links: Option<LinkSettings>,
    /// Push devices (ADR 0077: `push` of the configuration): where their addresses are sealed, the key of
    /// their digests and what the web is told. `None` (the default) takes no device; the procedures of the
    /// devices then answer 404 `notifications_disabled`.
    pub devices: Option<DeviceSettings>,
    /// Where the API keys people make are kept (ADR 0083, `ApiKeyCreate`). `None` (the default) keeps none;
    /// the procedures of the keys then answer 404 `api_keys_disabled`.
    pub api_keys: Option<ApiKeySettings>,
    /// The roles people were last seen with on their own credential (draft ADR amendment to ADR 0083:
    /// `auth.followRoles`): where they are kept and how old a record may be to count. `None` (the default)
    /// records nothing and reads nothing.
    pub person_roles: Option<PersonRolesSettings>,
    /// The sign-up gate (issue #295: `signup` of the configuration): where the invitations are kept and how
    /// long one lasts. `None` (the default) gates nothing, reads no store and changes no answer; the
    /// procedures of the gate then answer 404 `signup_disabled`.
    pub signup: Option<SignupSettings>,
    /// The proof before a first run (issue #295: `signup.mode: verify` of the configuration): where the proven
    /// people are kept and the operator's hook. `None` (the default): nobody needs one. It is never set together
    /// with [`signup`](Self::signup): the file has one mode.
    pub proof: Option<ProofSettings>,
    /// The kill switch (issue #295: `killSwitch` of the configuration): where the blocks are kept. `None`
    /// (the default) stops nobody, reads no store and changes no answer; the procedures of the switch then
    /// answer 404 `kill_switch_disabled`.
    pub kill_switch: Option<KillSwitchSettings>,
    /// A person's memory (ADR 0091: `memory` of the configuration): where the notes and the grants are
    /// kept. `None` (the default) keeps nothing, reads no store and changes no answer; the procedures
    /// of memory then answer 404 `memory_disabled`.
    pub memory: Option<PersonMemorySettings>,
    /// The limits (issue #282: `limits` of the configuration): the rules and where the profile assignments are
    /// kept. `None` (the default) limits nobody, reads no store and changes no answer; the procedures of the
    /// profiles then answer 404 `limits_disabled`.
    pub limits: Option<LimitsSettings>,
    /// What deleting an account does here (ADR 0098: `account.erase` of the configuration): how long the
    /// counts are kept, the note about the identity provider, the key of the pseudonym. `None` (the
    /// default) erases no account; `deleteAccount` then answers 404.
    pub account_erase: Option<AccountEraseSettings>,
    /// The stores an account erase clears whether or not their feature is on ([`EraseStores`]). Nothing else
    /// reads them: a feature that is off stays off. `None` (the default) erases only from the features
    /// that are on.
    pub erase_stores: Option<EraseStores>,
    /// The model relay (`model-relay/v1`, ADR 0063: `modelRelay` of the configuration): the models it
    /// offers, to which agents, and what a thread may spend. `None` (the default) offers none, and
    /// every message and every pick is as it was.
    pub model_relay: Option<crate::ModelRelaySettings>,
    /// A person's own cloud agents (ADR 0131: `cloudAgents` of the configuration): the service that
    /// makes, lists and deletes them. `None` (the default) offers none; the three procedures then
    /// answer `cloud_agents_off`.
    pub cloud_agents: Option<crate::CloudAgentService>,
    /// The report of cloud agents on the platform with no row here, where this process runs the
    /// sweeps and `cloudAgents` is configured. It only reports.
    pub cloud_agent_audit: Option<crate::CloudAgentAudit>,
    /// Writes a changed deployment to the cloud agents made before it (`cloudAgents.updateExisting`), where this
    /// process runs the sweeps. `None` (the default): an agent keeps what it was made or last saved with.
    pub cloud_agent_refresh: Option<crate::CloudAgentRefresh>,
    /// Tells a person what their cloud agent waits for while it starts (ADR 0155), where this process sends messages to
    /// agents. `None` (the default): the wait is told by nothing.
    pub start_teller: Option<crate::StartTeller>,
    /// A person's own model key (`cloudAgents.ownKeys` of the configuration): the service that sets, lists
    /// and deletes the keys. `None` (the default) offers none; the four procedures then answer
    /// `model_keys_off`.
    pub model_keys: Option<crate::ModelKeyService>,
    /// Which Kombi an agent id is, and what model it runs on, read from the rows alone: a process that serves no routes
    /// (a worker) builds no `cloud_agents` service, and still must know that a run is on an own model. `None`: the
    /// `cloud_agents` service answers where there is one.
    pub kombi_models: Option<crate::KombiModels>,
    /// Who may use a person's cloud agent beside its creator (ADR 0131, amendment 13), read from the rows alone:
    /// every process that answers for a person holds it, a worker included. `None` (the default) lets in the
    /// creator alone, and the procedures of the invitations answer `cloud_agents_off`.
    pub kombi_sharing: Option<crate::KombiSharing>,
    /// Shared projects (ADR 0139). `None` (the default) has none, and every procedure of a project answers
    /// `projects_off`.
    pub projects: Option<crate::Projects>,
    /// The service that keeps the text of the files people send in a chat, for the document tools (ADR 0142:
    /// `chatDocuments`). `None` (the default): an agent gets a document itself, as any other file.
    pub chat_documents: Option<crate::ChatDocumentService>,
    /// The skills catalogue a person browses to add a skill to a Kombi (`marketplace.skills` of the
    /// configuration). `None` (the default) has none; both procedures then answer
    /// `skill_marketplace_off`.
    pub skill_marketplace: Option<crate::SkillMarketplace>,
    /// People's own skills (ADR 0140, `cloudAgents.skills.library`). `None` (the default) keeps none, and every call
    /// about them answers `skill_library_off`.
    pub skill_library: Option<crate::SkillLibrarySettings>,
    /// What people signed for their API keys, and who counts what the keys use (ADR 0141, `keyPledges`). `None` (the default):
    /// every call about them answers `key_pledges_off`, and no key writes.
    pub key_pledges: Option<crate::KeyPledgeSettings>,
    /// How the download routes send a file (ADR 0058 A1: `artifacts.s3.downloads`): streamed
    /// through the orchestrator (the default) or redirected to a presigned `GET`. A redirect
    /// happens only while the artifact store can sign ([`App::redirect_ttl`]).
    pub downloads: DownloadMode,
    /// Where the browser comes back to after a person authorizes a server of their own at its
    /// authorization server (ADR 0046, slice 4c: `userToolServers.oauth.callbackUrl`, or
    /// `server.publicUrl` and the path of the callback). `None` (the default): no authorization can
    /// be started, and `POST /api/user-tool-servers/{id}/authorize` is a 422 `oauth_not_configured`.
    pub user_tool_redirect: Option<RedirectUri>,
    /// How long the usage ledger keeps a month and the prices `GET /api/me/usage` puts on it
    /// (ADR 0065: `usage` of the configuration). The default keeps 24 months and prices nothing.
    pub usage: UsageSettings,
    /// How many days a thread with no active job is kept after its last event before the retention
    /// sweep erases it (`retention.threads.days`; default [`DEFAULT_THREAD_RETENTION_DAYS`]).
    pub thread_retention_days: u32,
    /// How long the other classes of data are kept (`retention.*`, ADR 0094).
    pub retention: RetentionSettings,
    /// A person's own agents (ANR-806): when set, a message to an agent of a provisioned kind makes
    /// or resumes the person's agent and waits for it to be ready **before** the request that
    /// starts the agent's work is written (a message, a Stop & send, an action on a card, a first
    /// message, a fork's message, a helper session's start). The agent's id is recorded with the
    /// thread as its route (`Job.route`, ANR-1061), and the dispatcher sends every row of a routed
    /// thread to it, waking it first (a stop and a follow never wake it); the thread's target stays
    /// the deployment's configured agent. An `@mention` or `ask_agent` does not provision. `None`
    /// (the default) provisions nothing.
    pub provisioning: Option<Provisioning>,
    /// Which Kombi, or which team's lead, an App delivery goes to (ADR 0136). `None`: App deliveries are
    /// finished unrouted.
    pub github_targets: Option<std::sync::Arc<dyn orch_ports::GithubTargets>>,
    /// The owner-scoped backend, when the deployment configures one.
    pub private_provisioning: Option<PrivateProvisioning>,
}

/// The default of [`AppConfig::thread_retention_days`]: ninety days.
pub const DEFAULT_THREAD_RETENTION_DAYS: u32 = 90;

/// The default age of every class of [`RetentionSettings`] (ADR 0094): ninety days.
pub const DEFAULT_RETENTION_DAYS: u32 = 90;

/// How long the classes of data of ADR 0094 are kept: the `retention` section of the configuration
/// other than `retention.threads.days`. A class is kept for `Some(days)` after its last change, or
/// for ever when `None` (`forever`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetentionSettings {
    /// `retention.agentJournalDays`: finished runs of the local agents, with their journals.
    pub agent_journal_days: Option<u32>,
    /// `retention.inboxDays`: finished inbox rows, and the watches of an idle thread.
    pub inbox_days: Option<u32>,
    /// `retention.orphanFilesDays`: objects that no artifact names.
    pub orphan_files_days: Option<u32>,
    /// `retention.filesDays`: the files of a thread idle for this long.
    pub files_days: Option<u32>,
    /// `retention.files: bucket`: the bucket's lifecycle rule ages files out, so the orchestrator
    /// runs no age sweep for them (ADR 0094, decision 2). The orphan sweep is not affected.
    pub files_in_bucket: bool,
    /// `retention.sweepIntervalSecs`: how long a sweep waits between two passes.
    pub sweep_interval: Duration,
    /// `retention.agentCopies`: each agent a deleted thread used is asked to erase its own copy (ADR 0144).
    pub agent_copies: bool,
}

impl Default for RetentionSettings {
    fn default() -> Self {
        RetentionSettings {
            agent_journal_days: Some(DEFAULT_RETENTION_DAYS),
            inbox_days: Some(DEFAULT_RETENTION_DAYS),
            orphan_files_days: Some(DEFAULT_RETENTION_DAYS),
            files_days: Some(DEFAULT_RETENTION_DAYS),
            files_in_bucket: false,
            sweep_interval: Duration::from_secs(600),
            agent_copies: false,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            card_timeout: Duration::from_secs(3),
            stream_poll: Duration::from_secs(5),
            max_commit_attempts: 8,
            max_export_events: DEFAULT_MAX_EXPORT_EVENTS,
            max_export_bytes: DEFAULT_MAX_EXPORT_BYTES,
            gate: GatePolicy::default(),
            target_gates: BTreeMap::new(),
            gate_rules: GateRules::default(),
            record_step_io: true,
            tasks: BTreeMap::new(),
            transcription: crate::TranscriptionSettings::default(),
            public: PublicConfig::default(),
            files: FileLimits::default(),
            policy: Policy::default(),
            tool_servers: Vec::new(),
            asks: AskLimits::default(),
            sharing: SharingSettings::default(),
            account_sharing: None,
            history: HistorySettings::default(),
            teams: TeamSettings::default(),
            uploads: None,
            identity: None,
            links: None,
            devices: None,
            api_keys: None,
            person_roles: None,
            signup: None,
            proof: None,
            kill_switch: None,
            memory: None,
            limits: None,
            account_erase: None,
            erase_stores: None,
            model_relay: None,
            cloud_agents: None,
            cloud_agent_audit: None,
            cloud_agent_refresh: None,
            start_teller: None,
            model_keys: None,
            kombi_models: None,
            kombi_sharing: None,
            projects: None,
            chat_documents: None,
            skill_marketplace: None,
            skill_library: None,
            key_pledges: None,
            downloads: DownloadMode::Stream,
            user_tool_redirect: None,
            usage: UsageSettings::default(),
            thread_retention_days: DEFAULT_THREAD_RETENTION_DAYS,
            retention: RetentionSettings::default(),
            provisioning: None,
            github_targets: None,
            private_provisioning: None,
        }
    }
}

/// Takes the input and output out of a step report (`ORCH_STEPS_RECORD_IO=false`, ADR 0030):
/// the agent's own and the orchestrator's. The core is pure and has no configuration, so the
/// switch acts here, before the core sees the input.
///
/// The arguments of a tool approval are the call's input (ADR 0135), so they go the same way. The
/// ask then says they were cut: a client must not offer Allow on arguments it was never shown.
fn drop_step_io(input: &mut Input) {
    if let Input::Agent {
        update: AgentUpdate::ToolApprovalAsked(asked),
        ..
    } = input
    {
        if asked.arguments.take().is_some() {
            asked.arguments_cut = true;
        }
        return;
    }
    let report = match input {
        Input::Step { report, .. } => report,
        Input::Agent {
            update: AgentUpdate::Step(report),
            ..
        } => report,
        _ => return,
    };
    report.input = None;
    report.output = None;
}

/// A listed agent with what its live card says right now (see [`App::describe_agent`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentDescription {
    /// The agent's id, e.g. `coder`.
    pub id: AgentId,
    /// Display name, from the configuration or the registry.
    pub name: String,
    /// The live card; `None` when it could not be read in time.
    pub card: Option<AgentCardInfo>,
}

/// The agents a person can pick, with how each source of agents fared (see
/// [`App::list_agents`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AgentList {
    /// The agents, in display order, each with what its live card says.
    pub agents: Vec<AgentInfo>,
    /// One status per source of agents: the static list is always there and available; a
    /// registry that could not be read is `available: false` and none of its agents are in
    /// `agents` (ADR 0022: fail closed).
    pub sources: Vec<SourceStatus>,
}

/// How many agent cards a listing reads at once. A registry may list hundreds of agents; the
/// card of each is read live, and a listing must not open hundreds of connections at once.
const CARD_READS_AT_ONCE: usize = 16;

/// Everything the orchestrator holds about one thread, read for [`App::export_thread`].
///
/// It is a snapshot: `events` end at `thread.last_seq` (events appended while it was read are
/// left out), so the job ledger in `thread` and the log agree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadExport {
    /// The thread, with its job ledger: all of it but
    /// [`Job::signed_prompt`](orch_core::Job) and [`Job::after_stop_signed_prompt`](orch_core::Job),
    /// which are never exported (ADR 0087).
    pub thread: ThreadRecord,
    /// The A2A side: agent, context and task; `None` for a thread with none.
    pub binding: Option<AgentBinding>,
    /// The event log in order, from `seq` 1, within [`AppConfig::max_export_events`] and
    /// [`AppConfig::max_export_bytes`].
    pub events: Vec<Event>,
    /// `true` when the log is longer than `events` (either bound cut it).
    pub truncated: bool,
    /// When the snapshot was taken, by the application clock.
    pub exported_at: Timestamp,
}

/// Contract `NewThread`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewThread {
    /// Optional title (at most 200 characters).
    pub title: Option<String>,
    /// Agent and release.
    pub target: AgentTarget,
    /// The first message.
    pub text: String,
}

/// What a surface tells the log about the input it forwards: the ids the consumer gave, and the
/// idempotency key that makes a retry of the same input a no-op.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inbound {
    /// The id the surface gave the user message (an AG-UI message id).
    pub message_id: Option<String>,
    /// The id of the run the message starts or continues.
    pub run_id: Option<String>,
    /// Makes a replay of this input a no-op: the first event carries it, and a second commit
    /// with the same key is [`ApplyOutcome::Duplicate`].
    pub key: Option<String>,
    /// The gate the request asks for (AG-UI `forwardedProps["vymalo.gate"]`). It applies when
    /// the request creates the thread: a thread's gate is fixed then (ADR 0016).
    pub gate: Option<GateLayer>,
    /// The surface the input came in through, recorded on the `user_message` event (ADR 0019).
    /// The default is the chat, `agui`.
    pub origin: Origin,
    /// Makes the thread **from a firing the agent ran already** ([`Input::ScheduleFired`], an
    /// agent's schedule, `schedules/v1`): the thread is created `done` with the prompt and the
    /// answer in its log and no job. Only the schedule worker sets it. `None`: the first message
    /// of the request starts a job, as always.
    pub agent_firing: Option<Input>,
    /// The UI catalog the screen sent with the run that creates the thread (AG-UI
    /// `forwardedProps["vymalo.uiCatalog"]`, ADR 0023), already read by a surface
    /// ([`UiCatalogData::from_json`]); it is checked again here. Recorded first in the thread's
    /// log, and delivered to the agent inline with the first message.
    pub ui_catalog: Option<UiCatalogData>,
    /// The MCP servers to attach to the thread the request creates (AG-UI
    /// `forwardedProps["vymalo.tools"]`, ADR 0024), by id. Each must be one the deployment lists
    /// for the target's agent, or a `ready` server of the creator's own (ADR 0046, a `u-` id), and
    /// there may be at most [`MAX_ATTACHED_SERVERS`] ([`AppError::Unprocessable`] otherwise; a
    /// server of the creator's that is not ready is [`UserToolRefusal::NotReady`](crate::UserToolRefusal::NotReady)). Recorded in the same commit as the first message,
    /// after it, so the first delegation already sees them.
    pub tools: Vec<String>,
    /// The servers the person switched off before the thread the request creates exists (AG-UI
    /// `forwardedProps["vymalo.toolsOff"]`), by id: none of them is attached by itself, neither one the deployment gives
    /// every thread nor one of the person's own. An id that names nothing is ignored.
    pub tools_off: Vec<String>,
    /// The agents the first message mentions (AG-UI `forwardedProps["vymalo.mentions"]`, ADR
    /// 0026), already read by a surface ([`mentions::parse`](crate::mentions::parse)); checked
    /// again here against the text, the registry and the person's roles before anything is
    /// written ([`AppError::Unprocessable`], [`AppError::RegistryUnavailable`]). Recorded on the
    /// `user_message` as sent.
    pub mentions: Vec<Mention>,
    /// The access tier the first message names (AG-UI `forwardedProps["vymalo.tier"]`, ADR 0061),
    /// already read by a surface ([`tier::parse`](crate::tier::parse)); checked again here against
    /// the person's cap and the live card of the target agent before anything is written
    /// ([`AppError::Unprocessable`], [`AppError::CardUnavailable`]). Recorded on the `user_message`
    /// as sent.
    pub tier: Option<AccessTier>,
    /// The network tier the message names (ADR 0062), as for `tier`.
    pub network_tier: Option<orch_core::NetworkTier>,
    /// The interface locale the first message names (AG-UI `forwardedProps["vymalo.locale"]`,
    /// ADR 0085), already read and checked by a surface ([`locale::parse`](crate::locale::parse)).
    /// A hint: it is recorded on the `user_message` (the log is the state, so a redelivery and a
    /// fork's first message carry it), carried on the delegation to an agent whose live card lists
    /// `locale/v1`, and shown by no projection.
    pub locale: Option<LocaleHint>,
    /// The model and reasoning effort picked for the message (ADR 0086), checked against the live card before anything is written, and carried as the tier is.
    pub pick: Option<ModelPick>,
    /// The person's prompt signature for the first message (ADR 0087, decision 2), already checked
    /// for presence at intake: it rides the delegation's outbox row and never the log.
    pub signed_prompt: Option<orch_core::SignedPrompt>,
    /// The client the person's token was issued to (`azp`, ADR 0087), as the intake received it
    /// (`Some("")` is the token-with-no-client sentinel): it rides the delegation's outbox row,
    /// never the log, so that the dispatcher can name it in the statement it signs. `None` for a
    /// credential that names no client.
    pub client: Option<String>,
    /// The credential's token subject (`sub`, ADR 0087, ANR-1429), as the intake received it: it
    /// rides the delegation's outbox row, never the log, so that the dispatcher can name it as the
    /// statement's `sub` — **never** the owner key. `None` for a credential that names no token
    /// subject, and then no statement is built.
    pub subject: Option<String>,
    /// The typed parts of the first message (ADR 0128): data and file references, as a surface
    /// read them. Checked here before anything is written ([`App::check_message_parts`] rules:
    /// the limits, and that each file is the caller's own for the thread being made), then
    /// recorded on the `user_message` and delegated with it. Empty for a message that has none.
    pub parts: Vec<orch_core::MessagePart>,
    /// The team preset the thread starts as a team of (AG-UI `forwardedProps["vymalo.team"]`, ADR
    /// 0074 decision 13), already read as an id by a surface. It must be the creator's own, and each
    /// member's agent one they may use ([`TeamPresetRefusal`](crate::TeamPresetRefusal), 404 and
    /// 422). The thread's target becomes the lead's, and `team_formed` is written in the commit of
    /// the first message, a copy of the preset, so no turn of the thread can run before the team
    /// exists. `None`: a thread of one agent, as ever.
    pub team: Option<orch_core::TeamPresetId>,
    /// Makes the thread a temporary chat (AG-UI `forwardedProps["vymalo.temporary"]`, issue
    /// #335): erased 24 hours after its last activity, its usage kept, and the memory feature off
    /// in it. It applies only when the request creates the thread; a thread's flag is fixed then.
    pub temporary: bool,
    /// The GitHub App delivery that makes the thread, when one does (the kind `hook`, a GitHub run): the thread is
    /// made with this origin and has no row in the person's list. A thread whose first message carries a webhook's
    /// key and which names no hook origin is made a hook thread of an unknown origin, so it stays out of the
    /// person's list too.
    pub hook: Option<orch_core::HookOrigin>,
}

/// Result of [`App::create_thread_as`].
// One value per request; the thread carries its job ledger, which makes `Created` large.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Creation {
    /// The thread was created, with its first events.
    Created {
        /// The new thread.
        thread: ThreadRecord,
        /// Its first events, with their `seq`.
        events: Vec<Event>,
    },
    /// The caller's own thread with this id exists already: a concurrent request created it
    /// between the caller's lookup and this call. Nothing was written; look it up again.
    Exists,
}

/// Where a person asks to cut a thread, for [`App::fork_thread`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForkAt {
    /// After the turn that holds the event `seq`: "fork from here", and "continue with another
    /// agent" when the request has a target.
    AfterTurn {
        /// An event of the turn to copy.
        seq: i64,
        /// The first message of the fork, when it is made by it (ADR 0042, decision 8): the fork
        /// and the message are one commit, and the fork is `queued` at once. `None` makes the
        /// fork with no message, which is `done` until one is sent.
        first: Option<FirstMessage>,
    },
    /// Replace the message of a person at `seq` with `text`: an edit, a branch.
    Replace {
        /// The message to replace.
        seq: i64,
        /// What the person says instead.
        text: String,
        /// The id the screen gives the new message.
        message_id: Option<String>,
        /// The access tier the person names for it (ADR 0061). An edit that names none is sent under
        /// the tier of the message it replaces, as lowered to the person's cap and the agent's card.
        tier: Option<AccessTier>,
        /// The network tier the person names for it (ADR 0062), as for `tier`.
        network_tier: Option<orch_core::NetworkTier>,
        /// The interface locale the person names for it (ADR 0085). An edit that names none carries
        /// the one of the message it replaces, as the tier does.
        locale: Option<LocaleHint>,
        /// The model and reasoning effort picked for the message (ADR 0086), checked against the live card before anything is written, and carried as the tier is.
        pick: Option<ModelPick>,
        /// The person's signed prompt for the replacement (ADR 0087, decision 3): an edit writes
        /// the person's words too. Checked for presence by the route that edits, carried to the
        /// delegation, and never recorded in the log.
        signed_prompt: Option<orch_core::SignedPrompt>,
    },
}

/// The first message of a fork made by it (ADR 0042): what a message of a new thread carries
/// ([`Inbound`]) that a fork can have, as a surface read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstMessage {
    /// What the person says.
    pub text: String,
    /// The id the screen gave the message.
    pub message_id: Option<String>,
    /// The id of the run the message opens, which names the response that streams it.
    pub run_id: Option<String>,
    /// The surface the message came in through.
    pub origin: Origin,
    /// The screen's UI catalog (ADR 0023), sent in full with this message: the fork's agent is a
    /// new context that has been sent none. Checked as for the first message of a new thread.
    pub ui_catalog: Option<UiCatalogData>,
    /// The agents the message mentions, checked against its text, the registry and the person's
    /// roles, and against the fork's agent, as [`App::submit`] does.
    pub mentions: Vec<Mention>,
    /// The access tier the message names (ADR 0061), checked against the person's cap and the live
    /// card of the fork's agent, as for the first message of a new thread.
    pub tier: Option<AccessTier>,
    /// The network tier the message names (ADR 0062), as for `tier`.
    pub network_tier: Option<orch_core::NetworkTier>,
    /// The interface locale the message names (ADR 0085): the language the person's screen reads
    /// in, a hint carried as the tier is, and recorded on the fork's first `user_message`.
    pub locale: Option<LocaleHint>,
    /// The model and reasoning effort picked for the message (ADR 0086), checked against the live card before anything is written, and carried as the tier is.
    pub pick: Option<ModelPick>,
    /// The person's prompt signature for the fork's first message (ADR 0087), as for
    /// [`Inbound::signed_prompt`].
    pub signed_prompt: Option<orch_core::SignedPrompt>,
}

/// What a person asks of [`App::fork_thread`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForkRequest {
    /// Where to cut.
    pub at: ForkAt,
    /// The agent the fork talks to; the parent's when `None`. Validated like a new thread's.
    pub target: Option<AgentTarget>,
    /// The id of the new thread, which the caller chose, so that a repeat of the request is
    /// recognised: the fork it made is answered again, nothing is made twice.
    pub id: Option<ThreadId>,
}

/// Result of [`App::fork_thread`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forked {
    /// The fork.
    pub thread: ThreadRecord,
    /// `false` when the request named the id of a fork of this thread that exists already: this
    /// request made nothing.
    pub created: bool,
}

/// The messages of a thread that have other versions (see [`App::branches`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branches {
    /// The thread the family of edits started from.
    pub root: ThreadId,
    /// The messages of the thread asked about that have other versions, in the order they come.
    pub points: Vec<BranchView>,
}

/// One message with other versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchView {
    /// The seq of the message in the thread asked about.
    pub seq: i64,
    /// Which of `siblings` is the thread asked about's own.
    pub index: usize,
    /// Every version: the original first, then the edits in the order they were made.
    pub siblings: Vec<SiblingView>,
}

/// A version of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiblingView {
    /// The thread that has it.
    pub thread_id: ThreadId,
    /// The seq of the message in that thread.
    pub seq: i64,
    /// That thread's title.
    pub title: String,
}

/// Result of [`App::apply`].
// One value per input; the thread carries its job ledger, which makes `Applied` large.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyOutcome {
    /// The input was applied (possibly changing nothing).
    Applied {
        /// The thread afterwards.
        thread: ThreadRecord,
        /// The events appended, with their `seq`.
        events: Vec<Event>,
    },
    /// An idempotency key was already recorded: a replay, nothing written.
    Duplicate,
    /// The [`Lease`] the input was applied under is no longer the current claim of its outbox
    /// row: another worker owns the delegation now, and nothing was written. The caller stops
    /// working on the row.
    Fenced,
}

/// The person `thread` belongs to, as the orchestrator stamps them on a call to an agent of its own (ADR 0126).
pub fn person_stamp_of(thread: &orch_core::ThreadRecord) -> PersonStamp {
    let client = thread
        .job
        .edge_client
        .as_ref()
        // the one kept for the thread is that of whoever started it: in a chat of a project often another person
        .or(thread
            .job
            .thread_edge_client
            .as_ref()
            .filter(|_| thread.job.project.is_none()));
    PersonStamp {
        thread: thread.id,
        sub: thread.owner.as_str().to_owned(),
        device: client
            .and_then(|c| c.device.as_ref())
            .map(|d| d.as_str().to_owned()),
        kind: client.and_then(|c| c.kind).map(|k| k.as_str().to_owned()),
    }
}

/// Whether the process's own leaf is valid now (ADR 0126): the readiness check of a process that holds one.
pub type LeafProbe = std::sync::Arc<dyn Fn() -> bool + Send + Sync>;

/// The thread service: validation, the transition + commit loop, and live event streams.
pub struct App<P: Ports> {
    ports: P,
    agents: AgentDirectory,
    cfg: AppConfig,
    ready: AtomicBool,
    /// How to ask whether the process's own leaf is valid (ADR 0126), set by the composition root when a leaf source is
    /// configured: while it answers `false`, `/readyz` is 503.
    leaf_ready: orch_cell::OnceCell<LeafProbe>,
    shutting_down: AtomicBool,
    sharing_counters: SharingCounters,
    delete_counters: DeleteCounters,
    agent_copy_counters: agent_copies::AgentCopyCounters,
    account_counters: account::AccountCounters,
    usage_counters: UsageCounters,
    retention_counters: retention_counters::RetentionCounters,
    answer_report_counters: answer_reports::AnswerReportCounters,
    safety_stop_counters: safety_stops::SafetyStopCounters,
    api_key_counters: api_keys::ApiKeyCounters,
    pub(crate) schedule_counters: crate::schedules::ScheduleCounters,
    client_counters: ClientCounters,
    echo_counters: EchoCounters,
    child_session_counters: ChildSessionCounters,
    history_counters: HistoryCounters,
    load_gauges: Arc<load::LoadGauges>,
    pub(crate) authorize_locks: AuthorizeLocks,
    search_slots: tokio::sync::Semaphore,
}

pub(crate) fn validate_text(text: &str) -> Result<(), AppError> {
    if text.trim().is_empty() {
        return Err(AppError::Invalid("text must not be empty".to_owned()));
    }
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(AppError::Invalid(format!(
            "text must be at most {MAX_TEXT_CHARS} characters"
        )));
    }
    Ok(())
}

/// What a refused agent permission is to the caller: a permission the roles lack, or an agent the
/// roles do not name, or (ADR 0045) an agent whose audience leaves the person out. All are 403,
/// for an agent the person already has in a thread of their own: it is their thread's, so the
/// refusal tells them nothing. A caller that asks for an agent **by name** answers an audience
/// differently, as it answers an agent that is not listed: see [`App::visible_agent`].
fn denied_agent(denied: Denied, agent: &AgentId) -> AppError {
    match denied {
        Denied::Permission(permission) => AppError::missing_permission(permission),
        Denied::OutOfScope(permission) | Denied::Audience(permission) => {
            AppError::agent_not_allowed(permission, agent)
        }
    }
}

/// Whether `thread` was forked from `parent`.
fn is_fork_of(thread: &ThreadRecord, parent: ThreadId) -> bool {
    thread.forked_from.and_then(|f| f.thread_id) == Some(parent)
}

/// A catalog an input carries is checked again here, as an action's sizes are: whatever surface
/// built the input, nothing is stored that the envelope rules or the schema check refuse.
fn check_catalog(catalog: Option<&UiCatalogData>) -> Result<(), AppError> {
    if let Some(catalog) = catalog {
        catalog
            .check()
            .map_err(|e| AppError::Invalid(format!("invalid UI catalog: {e}")))?;
        check_catalog_schemas(catalog)
            .map_err(|e| AppError::Invalid(format!("invalid UI catalog: {e}")))?;
    }
    Ok(())
}

/// The claims a commit is made under, and the row it ends with it.
#[derive(Default)]
struct Claim<'a> {
    /// The outbox row the dispatcher works for: a commit after it lost the claim is refused.
    lease: Option<&'a Lease>,
    /// The inbox row the input came from, marked applied in the same commit.
    inbox: Option<&'a InboxLease>,
    /// With `lease`: how to end that row in the same commit.
    finishes: Option<OutboxFinal>,
    /// The input starts a job for a person who no longer holds `tools.user.add`: the servers of
    /// their own are taken off the thread in the same commit, before the input (ADR 0046, decision
    /// 4: with the permission gone a person's servers are not offered, and the relay refuses a call
    /// to a server the thread no longer has).
    detach_own_tools: bool,
    /// The servers of the person's own that are on by themselves in this conversation: attached in the same commit, before
    /// the input.
    offer: Option<tools::OwnOffer>,
    /// A job the person starts is admitted first (ADR 0081, decisions 1 to 4): the person's
    /// unfinished jobs are counted and the commit is made in the same transaction, under their
    /// lock. `None` for an input the system applies (a redelivery, a report, a timer) and for a
    /// person whose role sets no `runsAtOnce`.
    admit: Option<Admit<'a>>,
    /// The origin of the GitHub delivery that wrote the message: stamped on its notification message.
    hook: Option<orch_core::HookOrigin>,
}

/// A person's admission to start one more job (ADR 0081, decisions 1 to 4): whose jobs are
/// counted, the role's limit, and how long the commit waits for room before it parks.
#[derive(Debug, Clone, Copy)]
struct Admit<'a> {
    /// The person the job is charged to: the thread's owner.
    owner: &'a UserId,
    /// The role's `runsAtOnce`.
    limit: u32,
    /// The role's `admissionWaitSecs`: how long the commit waits for room before it answers
    /// `RateLimited`.
    wait: Duration,
}

impl<P: Ports> App<P> {
    /// Builds the service. It starts ready; a composition root that runs migrations first
    /// may call [`App::set_ready`] to control readiness itself.
    ///
    /// The gate in `cfg` is checked here, whichever composition root built it: the deployment's
    /// policy and every agent's resolved gate must ask only for what `cfg.gate_rules` honours,
    /// with attempts in range and a verifier that is another configured agent
    /// ([`GateRules::validate`]). A gate that could never pass is an error now (the binary
    /// exits 78), not a 500 on every request later.
    pub fn new(ports: P, agents: AgentDirectory, mut cfg: AppConfig) -> Result<Self, GateError> {
        cfg.gate_rules
            .validate(&cfg.gate, &cfg.target_gates, &agents)?;
        // Aliases (ADR 0049): a role is about the agent an alias names, and a server offered for
        // an agent is offered under every name it has, because a thread keeps the id it was
        // created with and asks about it later.
        if !agents.aliases().is_empty() {
            cfg.policy = cfg
                .policy
                .clone()
                .with_canonical_agents(|id| agents.canonical(id));
            // every name of each agent a list names: the canonical id, its aliases, the name given
            let every_name = |listed: Vec<AgentId>| {
                let mut names: Vec<AgentId> = Vec::new();
                for id in listed {
                    // `*` is every agent, not a name to resolve
                    if id.as_str() == orch_user_tools::EVERY_AGENT {
                        names.push(id);
                        continue;
                    }
                    let canonical = agents.canonical(&id);
                    for name in std::iter::once(canonical.clone())
                        .chain(agents.aliases_of(&canonical))
                        .chain(std::iter::once(id))
                    {
                        if !names.contains(&name) {
                            names.push(name);
                        }
                    }
                }
                names
            };
            for server in &mut cfg.tool_servers {
                if let Some(listed) = server.agents.take() {
                    server.agents = Some(every_name(listed));
                }
                server.default_for = every_name(std::mem::take(&mut server.default_for));
            }
        }
        Ok(App {
            ports,
            agents,
            cfg,
            ready: AtomicBool::new(true),
            leaf_ready: orch_cell::OnceCell::new(),
            shutting_down: AtomicBool::new(false),
            sharing_counters: SharingCounters::default(),
            delete_counters: DeleteCounters::default(),
            agent_copy_counters: agent_copies::AgentCopyCounters::default(),
            account_counters: account::AccountCounters::default(),
            usage_counters: UsageCounters::default(),
            retention_counters: retention_counters::RetentionCounters::default(),
            answer_report_counters: answer_reports::AnswerReportCounters::default(),
            safety_stop_counters: safety_stops::SafetyStopCounters::default(),
            api_key_counters: api_keys::ApiKeyCounters::default(),
            schedule_counters: crate::schedules::ScheduleCounters::default(),
            client_counters: ClientCounters::default(),
            echo_counters: EchoCounters::default(),
            child_session_counters: ChildSessionCounters::default(),
            history_counters: HistoryCounters::default(),
            load_gauges: Arc::default(),
            authorize_locks: AuthorizeLocks::default(),
            search_slots: tokio::sync::Semaphore::new(MAX_CONCURRENT_SEARCHES),
        })
    }

    /// The ports this service runs on.
    pub fn ports(&self) -> &P {
        &self.ports
    }

    /// The ports of people's own MCP servers (ADR 0046): their mode, the egress policy, the
    /// definitions and the broker. There is no secret store among them: the broker holds the only
    /// handle on it, so no handler reads secret material. `NoUserTools` in a deployment where they
    /// are off (and in a worker-only process), whose two ports refuse every call: **ask
    /// [`mode`](orch_ports::UserToolPorts::mode) before calling them**. The routes use them through the
    /// operations of this type (`add_user_tool_server` and the rest, in `user_tools.rs`), none of them gives a handler a port.
    pub fn user_tools(&self) -> &P::UserTools {
        self.ports.user_tools()
    }

    /// Where the browser comes back to after a person authorizes a server of their own (ADR 0046,
    /// slice 4c), if this deployment has said: `userToolServers.oauth.callbackUrl` or
    /// `server.publicUrl` and the callback's path.
    pub fn user_tool_redirect(&self) -> Option<&RedirectUri> {
        self.cfg.user_tool_redirect.as_ref()
    }

    /// The roles and what they grant (ADR 0033).
    pub fn policy(&self) -> &Policy {
        &self.cfg.policy
    }

    /// What `who` may do: the grants of their roles.
    pub fn access(&self, who: &impl Requester) -> Access<'_> {
        self.cfg.policy.access(who)
    }

    /// The agents the deployment configures (`AGENTS_FILE`): the static set the gate is
    /// validated on. Which agents a person can *target* is [`App::resolve_agent`] and
    /// [`App::list_agents`], which read the registry.
    pub fn directory(&self) -> &AgentDirectory {
        &self.agents
    }

    /// The id `id` is listed under: the agent an alias names (ADR 0049), `id` itself for anything
    /// else. A thread is created with this id and a request about an agent is checked with it;
    /// a thread keeps the id it was created with.
    pub fn canonical_agent(&self, id: &AgentId) -> AgentId {
        self.agents.canonical(id)
    }

    /// The public subset of the configuration (`GET /api/config`).
    pub fn public_config(&self) -> &PublicConfig {
        &self.cfg.public
    }

    /// The limits the dispatcher enforces on the files agents hand over (ADR 0032).
    pub fn file_limits(&self) -> &FileLimits {
        &self.cfg.files
    }

    /// How the voice note task asks the model gateway (`tasks.transcription`).
    pub fn transcription(&self) -> &crate::TranscriptionSettings {
        &self.cfg.transcription
    }

    /// How `kind` asks its model, when the task is on.
    pub fn task(&self, kind: TaskKind) -> Option<&TaskSettings> {
        self.cfg.tasks.get(&kind)
    }

    /// Marks the service (not) ready for `/readyz`.
    pub fn set_ready(&self, ready: bool) {
        self.ready.store(ready, Ordering::SeqCst);
    }

    /// Marks the process as shutting down (`/healthz` answers 503).
    pub fn set_shutting_down(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
    }

    /// Whether shutdown started.
    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down.load(Ordering::SeqCst)
    }

    /// The composition root says how to ask whether the process's own leaf is valid (ADR 0126). With a probe the
    /// process is not ready without a valid leaf: before the first one, and after the last one ended. Set once; a
    /// second call is ignored.
    pub fn set_leaf_probe(&self, probe: LeafProbe) {
        let _ = self.leaf_ready.set(probe);
    }

    /// Whether the process can sign its calls: its own leaf is valid, or none is configured. Without one the
    /// dispatcher takes no work, which another process can do.
    pub fn can_sign(&self) -> bool {
        self.leaf_ready.get().is_none_or(|valid| valid())
    }

    /// Ready flag set, the leaf valid when one is configured, and the store reachable.
    pub async fn is_ready(&self) -> bool {
        self.ready.load(Ordering::SeqCst)
            && self.can_sign()
            && self.ports.store().ping().await.is_ok()
    }

    /// The open outbox rows counted at the application clock's `now`, with that `now`: the
    /// numbers behind `/metrics` and autoscaling. The counts are global, over every replica's
    /// rows, whichever process answers.
    pub async fn outbox_stats(&self) -> Result<(Timestamp, OutboxStats), AppError> {
        let now = self.ports.clock().now();
        let stats = self.ports.store().outbox_stats(now).await?;
        Ok((now, stats))
    }

    pub(crate) async fn notify(&self, topic: Topic) {
        if let Err(e) = self.ports.wakeup().notify(topic).await {
            tracing::warn!(error = %report(&e), "wakeup notify failed; consumers fall back to polling");
        }
    }
}

/// One item of a viewer's stream ([`App::thread_feed`]): an event of the log, or a piece of the
/// words of a reply that is still being written.
// An event is most of what a feed carries, so a box would only add an allocation to each.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum FeedItem {
    /// An event of the thread's log.
    Event(Event),
    /// A piece of live text (ADR 0027): not in the log, best effort.
    Live(LiveText),
}

/// The repository key and the first seven characters of the commit in a CI watch key
/// (`ci:<repository>@<sha>`), for the log; the whole key when it is not of that form.
fn describe_watch_key(key: &str) -> (&str, &str) {
    let Some((repository, sha)) = key.strip_prefix("ci:").and_then(|k| k.rsplit_once('@')) else {
        return (key, "");
    };
    (repository, sha.get(..7).unwrap_or(sha))
}

/// The access tier of the person's message at `seq`, which an edit replaces (ADR 0061).
fn replaced_pick(events: &[Event], seq: i64) -> Option<ModelPick> {
    events
        .iter()
        .find(|e| e.seq == seq)
        .and_then(|e| match &e.body {
            orch_core::EventBody::UserMessage(m) => m.pick.clone(),
            _ => None,
        })
}

fn replaced_locale(events: &[Event], seq: i64) -> Option<LocaleHint> {
    events
        .iter()
        .find(|e| e.seq == seq)
        .and_then(|e| match &e.body {
            orch_core::EventBody::UserMessage(m) => m.locale.clone(),
            _ => None,
        })
}

fn replaced_network(events: &[Event], seq: i64) -> Option<orch_core::NetworkTier> {
    events
        .iter()
        .find(|e| e.seq == seq)
        .and_then(|e| match &e.body {
            orch_core::EventBody::UserMessage(m) => m.network.tier,
            _ => None,
        })
}

fn replaced_tier(events: &[Event], seq: i64) -> Option<AccessTier> {
    events
        .iter()
        .find(|e| e.seq == seq)
        .and_then(|e| match &e.body {
            orch_core::EventBody::UserMessage(m) => m.tier,
            _ => None,
        })
}
