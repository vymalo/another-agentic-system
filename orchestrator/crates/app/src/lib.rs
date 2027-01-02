//! The orchestrator application: the thread service ([`App`]), the durable outbox
//! [`Dispatcher`] and the [`InboxWorker`] that applies timers and reports. Everything here is
//! written against the ports (ADR 0009), so any composition of adapters can run it.

mod agent_starts;
mod app;
mod asks;
mod catalog;
mod chat_documents;
mod cloud_agent_audit;
mod cloud_agent_refresh;
mod cloud_agent_sharing;
mod cloud_agents;
mod directory;
mod dispatcher;
mod error;
mod gate_config;
mod inbox;
pub mod locale;
pub mod mentions;
mod model_keys;
pub mod network;
pub mod parts;
mod person_tasks;
pub mod pick;
mod projects;
mod prompts;
mod provisioning;
pub mod reader;
mod schedules;
mod skill_marketplace;
pub use app::limit_key_of;
pub use person_tasks::{CallRefusal, MAX_CALL_BYTES, TakenCall};
pub use schedules::{RunRefusal, ScheduleStats};
mod share_link;
mod sharing;
mod tasks;
mod teams;
pub mod tier;
mod user_tools;
mod voice;
mod workers;

pub use agent_starts::{StartTeller, StartTelling};
pub use app::AgentCopyStats;
pub use app::ImportedThread;
pub use app::PendingApproval;
pub use app::RetentionStats;
pub use app::{
    AGENT_NAME_WAIT, AgentDescription, AgentList, App, AppConfig, ApplyOutcome, BranchView,
    Branches, CheckpointAnswered, CheckpointAsked, ChildCloseState, ChildSessionDrop,
    ChildSessionStats, ClientStats, Creation, DEFAULT_MAX_EXPORT_BYTES, DEFAULT_MAX_EXPORT_EVENTS,
    DEFAULT_RETENTION_DAYS, DEFAULT_THREAD_RETENTION_DAYS, FeedItem, FirstMessage, ForkAt,
    ForkRequest, Forked, HandoffAnswered, Inbound, NewThread, Received, RetentionSettings,
    SharedRead, SiblingView, StartChildSession, ThreadExport, ThreadRead, ThreadSummary,
};
pub use app::{
    API_KEY_LEN, API_KEY_PREFIX, ApiKeyAuthError, ApiKeyRefusal, ApiKeyRequest, ApiKeySettings,
    ApiKeyStats, ApiKeyStore, CreatedApiKey, CreatedInvitation, DEFAULT_API_KEY_DAYS,
    DEFAULT_INVITE_DAYS, INVITE_TOKEN_PREFIX, InvitationState, LAST_USED_GRANULARITY,
    MAX_ACTIVE_API_KEYS, MAX_API_KEY_DAYS, MAX_INVITE_DAYS, SignupRefusal, SignupSettings,
    SignupStore, is_api_key_bearer,
};
pub use app::{
    ARTIFACT_LIST_WINDOW, ThreadArtifact, ThreadArtifactVersion, ThreadArtifacts, fold_artifacts,
};
pub use app::{
    AccountEraseSettings, AccountEraseSettingsError, AccountErased, AccountRefusal, EraseStores,
    MAX_KEEP_DAYS, MIN_PSEUDONYM_KEY_BYTES,
};
pub use app::{
    AccountSharingRefusal, AccountSharingSettings, AccountSharingStore, AccountSharingView,
    SharingCaps,
};
pub use app::{
    AddressVault, Delivering, DeviceRefusal, DeviceRegistration, DeviceSettings,
    DeviceSubscription, NotificationsPublic, PushDelivery, SealedByStore, VaultError,
    address_digest,
};
pub use app::{AgentMemory, NoteAnswer, NoteCall, NoteFailure};
pub use app::{
    AnswerReportRequest, AnswerReportStats, CommentPage, NewComment, PinChange, SafetyStopStats,
    TeamRosterView,
};
pub use app::{
    AttachmentRefusal, JoinedFile, LeaseCall, LeaseRefusal, LinkFlows, LinkSettings, LinkView,
    MAX_PARTS, MY_FILE_CHATS, MY_FILES_MAX_PAGE, MY_FILES_PAGE, MY_FILES_SEARCHED, MyFile,
    MyFileChat, MyFilesPage, MyFilesRequest, MyLinks, PART_NAME, PartsOfFile, PersonFile,
    StoredAttachment,
};
pub use app::{
    BlockRefusal, BlockStore, KillSwitchSettings, LimitsRefusal, LimitsSettings, ProfileStore,
};
pub use app::{CHAT_FILE_WINDOW, ChatFile, ChatFileBy, ChatFiles, KeepFileError, NewChatFile};
pub use app::{
    DEFAULT_LESSON_PAGE, LessonThread, LessonsForgotten, LessonsOf, LessonsPage, LessonsPlace,
    LessonsPlaces, ListedLesson, MAX_LESSON_PAGE,
};
pub use app::{
    DEFAULT_MEMORY_PAGE, MAX_MEMORY_AGENT_BYTES, MAX_MEMORY_AGENTS, MAX_MEMORY_PAGE, MemoryPage,
    MemoryRefusal, PersonMemorySettings, PersonMemoryStore,
};
pub use app::{
    DEFAULT_MEMORY_SEARCH, MEMORY_SCOPE_PREFIX, MemoryEntry, MemoryKind, MemoryMatches,
    MemoryScope, MemorySearch,
};
pub use app::{
    DEFAULT_USAGE_BREAKDOWN_LIMIT, DEFAULT_USAGE_RETENTION_MONTHS, DeleteStats, DownloadMode,
    DownloadModeError, HistorySettings, HistoryStats, IdentitySettings, JobFiles, LateSource,
    LeafProbe, LinkSource, LoadStats, MAX_CONCURRENT_SEARCHES, MAX_USAGE_BREAKDOWN_LIMIT,
    PoolProbe, PoolReading, ReadableFile, SubscriberGuard, TeamSettings, TeamTurnWritten,
    TierStats, UploadCaller, UploadRefusal, UploadRequest, UploadSettings, UploadSettingsError,
    UploadSlot, UsageBreakdownView, UsageDrop, UsageSettings, UsageStats,
};
pub use app::{GithubRouted, github_message};
pub use app::{
    IssuedCloudAgentInvitation, PresenceGuard, SUPPORTED_LANGUAGES, TEST_PUSH_TTL, Told,
    notify_row_id,
};
pub use app::{
    IssuedProjectInvitation, PROJECT_INVITATION_DAYS, ProjectAccess, ProjectAgentView, ProjectRun,
    ProjectThread, ProjectThreadPage, ProjectUsage, SeenProject,
};
pub use app::{KeyPledgeSettings, KeyPledgeStore};
pub use app::{
    MAX_FOLLOW_ROLES_MAX_AGE_HOURS, PersonRolesSettings, PersonRolesStore, RECORD_GRANULARITY,
};
pub use app::{ModelRelaySettings, RelayClosed, RelaySeat};
pub use app::{ProofSettings, ProofStore};
pub use app::{SkillLibrarySettings, SkillLibraryStore, SkillLibraryView};
pub use asks::{AskCall, AskHandle};
pub use catalog::{CatalogSchemaError, THREAD_UI_CATALOG_KEY, check_catalog_schemas};
pub use chat_documents::ChatDocumentService;
pub use cloud_agent_audit::{CLOUD_AGENT_CONFIRM_AFTER, CloudAgentAudit};
pub use cloud_agent_refresh::CloudAgentRefresh;
pub use cloud_agent_sharing::{
    CLOUD_AGENT_INVITATION_DAYS, CloudAgentAccess, CloudAgentOpenTo, KombiSharing,
    MAX_CHOSEN_MEMBERS, MAX_INVITATION_LABEL_CHARS,
};
pub use cloud_agents::{
    CloudAgentDraw, CloudAgentMemberView, CloudAgentOfferView, CloudAgentRefusal,
    CloudAgentService, CloudAgentSettings, CloudAgentView, OfferedModel, OfferedToolServer,
    ToolBindings,
};
pub use directory::{AgentDirectory, AgentEntry};
pub use dispatcher::{
    Dispatcher, DispatcherConfig, FileLimits, MAX_FILES_PER_JOB, MAX_OBSERVED_PER_PARENT,
    RUN_BINDING_TTL,
};
pub use error::AppError;
pub use gate_config::{
    CiLayer, DEFAULT_MAX_ATTEMPTS_CAP, GateError, GateLayer, GateRules, Layer,
    MAX_ATTEMPTS_CAP_CEILING, SourceName, THREAD_GATE_KEY, known_sources, pending_reason,
};
pub use inbox::{
    DEFAULT_LEASE_SECS, DEFAULT_MAX_ATTEMPTS, DEFAULT_PARKED_TTL_SECS, DEFAULT_POLL_SECS,
    InboxConfig, InboxWorker,
};
pub use locale::THREAD_LOCALE_KEY;
pub use mentions::{THREAD_MENTIONS_KEY, THREAD_TEAM_KEY, THREAD_TEMPORARY_KEY};
pub use model_keys::{
    DEFAULT_OFFERS_PER_HOUR, KombiModels, ModelKeyRefusal, ModelKeyService, ModelKeySettings,
    ModelKeyStateView, ModelKeyView,
};
pub use network::THREAD_NETWORK_KEY;
pub use orch_authz::{
    Access, AgentScope, Denied, Permission, Policy, PolicyError, Requester, Resource, RoleGrant,
    Scope, built_in_roles,
};
pub use orch_schedules::{NewSchedule, NewTask, NewTrigger, TimetableInput};
pub use orch_user_tools::{
    AddUserToolServer, AuthorizationOutcome, EditUserToolServer, MAX_CALLBACK_CODE_BYTES,
    MAX_USER_SECRET_BYTES, OAuthCallback, OwnReason, OwnServers, OwnToolServer,
    StartedAuthorization, THREAD_TOOLS_KEY, THREAD_TOOLS_OFF_KEY, ToolServerInfo, UserToolRefusal,
};
pub use parts::{PartRequest, THREAD_PARTS_KEY};
pub use pick::{THREAD_MODEL_KEY, THREAD_REASONING_KEY};
pub use projects::Projects;
pub use prompts::{EditPrompt, PromptRefusal, RenderPrompt, RenderedPrompt};
pub use provisioning::{OUTER_SLACK, PrivateProvisioning, Provisioning};
pub use reader::{
    ReaderAudience, ReaderRules, SharedThreadView, THE_OWNER, inert, reader_event, reader_thread,
};
pub use share_link::{
    MAC_LEN, MIN_SECRET_BYTES, OpenedToken, ShareKeyError, ShareKeys, TOKEN_CHARS,
};
pub use sharing::{
    DEFAULT_RECHECK, PublicView, ShareAction, ShareView, SharingError, SharingMode,
    SharingSettings, SharingStats,
};
pub use skill_marketplace::{
    DEFAULT_SKILL_MARKETPLACE_PAGE, MAX_SKILL_MARKETPLACE_PAGE, SkillMarketplace,
    SkillMarketplaceError, SkillMarketplaceItem, SkillMarketplacePage,
};
pub use tasks::{
    DEFAULT_LANGUAGES, PublicConfig, TaskSettings, TranscriptionSettings, UiHistory, UiSettings,
    WindowsSettings,
};
pub use teams::TeamPresetRefusal;
pub use tier::THREAD_TIER_KEY;
