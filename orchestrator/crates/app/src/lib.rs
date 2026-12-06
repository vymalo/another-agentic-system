//! The orchestrator application: the thread service ([`App`]), the durable outbox
//! [`Dispatcher`] and the [`InboxWorker`] that applies timers and reports. Everything here is
//! written against the ports (ADR 0009), so any composition of adapters can run it.

mod app;
mod asks;
mod authz;
mod catalog;
mod directory;
mod dispatcher;
mod error;
mod gate_config;
mod inbox;
pub mod locale;
pub mod mentions;
pub mod parts;
pub mod pick;
mod prompts;
mod provisioning;
mod purge;
pub mod reader;
mod schedules;
mod share_link;
mod sharing;
mod tasks;
mod teams;
mod thread_sweep;
pub mod tier;
mod tool_servers;
mod usage_sweep;
mod user_tools;

pub use app::{
    AGENT_NAME_WAIT, AgentDescription, AgentList, App, AppConfig, ApplyOutcome, BranchView,
    Branches, ChildCloseState, ChildSessionDrop, ChildSessionStats, ClientStats, Creation,
    DEFAULT_MAX_EXPORT_BYTES, DEFAULT_MAX_EXPORT_EVENTS, DEFAULT_THREAD_RETENTION_DAYS, FeedItem,
    FirstMessage, ForkAt, ForkRequest, Forked, Inbound, NewThread, Received, SharedRead,
    SiblingView, StartChildSession, ThreadExport,
};
pub use app::{AttachmentRefusal, PersonFile, StoredAttachment};
pub use app::{
    DEFAULT_USAGE_RETENTION_MONTHS, DeleteStats, DownloadMode, DownloadModeError, HistorySettings,
    HistoryStats, JobFiles, LateSource, LeafProbe, LoadStats, PoolProbe, PoolReading, ReadableFile,
    SubscriberGuard, TierStats, UploadCaller, UploadRefusal, UploadRequest, UploadSettings,
    UploadSettingsError, UploadSlot, UsageDrop, UsageSettings, UsageStats,
};
pub use asks::{AskCall, AskHandle};
pub use authz::{
    Access, AdmissionLimit, AgentScope, Denied, Permission, Policy, PolicyError, Requester,
    Resource, RoleGrant, Scope, built_in_roles,
};
pub use catalog::{CatalogSchemaError, THREAD_UI_CATALOG_KEY, check_catalog_schemas};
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
pub use mentions::THREAD_MENTIONS_KEY;
pub use parts::{PartRequest, THREAD_PARTS_KEY};
pub use pick::{THREAD_MODEL_KEY, THREAD_REASONING_KEY};
pub use prompts::{EditPrompt, PromptRefusal, RenderPrompt, RenderedPrompt};
pub use provisioning::{OUTER_SLACK, PrivateProvisioning, Provisioning};
pub use purge::{DEFAULT_PURGE_LEASE_SECS, DEFAULT_PURGE_POLL_SECS, PurgeConfig, PurgeWorker};
pub use reader::{
    ReaderAudience, ReaderRules, SharedThreadView, THE_OWNER, inert, reader_event, reader_thread,
};
pub use schedules::{NewSchedule, ScheduleConfig, ScheduleWorker, TimetableInput};
pub use share_link::{
    MAC_LEN, MIN_SECRET_BYTES, OpenedToken, ShareKeyError, ShareKeys, TOKEN_CHARS,
};
pub use sharing::{
    DEFAULT_RECHECK, PublicView, ShareAction, ShareView, SharingError, SharingMode,
    SharingSettings, SharingStats,
};
pub use tasks::{
    DEFAULT_LANGUAGES, PublicConfig, TaskSettings, UiHistory, UiSettings, WindowsSettings,
};
pub use teams::TeamPresetRefusal;
pub use thread_sweep::{ThreadSweepConfig, ThreadSweepWorker};
pub use tier::THREAD_TIER_KEY;
pub use tool_servers::{THREAD_TOOLS_KEY, ToolServerInfo};
pub use usage_sweep::{
    DEFAULT_USAGE_SWEEP_BATCH, DEFAULT_USAGE_SWEEP_INTERVAL_SECS, DEFAULT_USAGE_SWEEP_PAUSE_MS,
    UsageSweepConfig, UsageSweepWorker,
};
pub use user_tools::{
    AddUserToolServer, AuthorizationOutcome, EditUserToolServer, MAX_CALLBACK_CODE_BYTES,
    MAX_USER_SECRET_BYTES, OAuthCallback, OwnReason, OwnServers, OwnToolServer,
    StartedAuthorization, UserToolRefusal,
};
