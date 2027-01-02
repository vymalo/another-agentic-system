//! Ports of the orchestrator (ADR 0009): one trait per infrastructure boundary.
//!
//! - [`ThreadStore`]: threads, per-thread events with a strictly increasing `seq`, an outbox;
//! - the inbox (unsolicited webhook reports and timers) is part of [`ThreadStore`]: a thread commit
//!   must be atomic with the inbox row it applies;
//! - [`UsageLedger`]: what each person used, per task and UTC month, outliving the threads it came from
//!   (ADR 0065); written by the `ThreadStore` in the transaction that appends the usage event, read here;
//! - [`ThreadSearch`]: the index of the words of a person's threads (ADR 0068), a function of the log
//!   that the `ThreadStore` writes with the event, erases with the thread and answers searches from;
//! - [`Wakeup`]: notify/listen hints, and the live text of a reply being written (never stored,
//!   ADR 0027);
//! - [`AgentClient`]: talking to a delegated agent (send, stream, resubscribe, poll, cancel, card),
//!   and [`ByTransport`], which serves one endpoint set from two clients (remote A2A, in-process);
//! - [`Authenticator`]: who is calling, from the credentials a request carried (a bearer token or
//!   the identity header of a proxy), failing closed (ADR 0033);
//! - [`ChatModel`]: one question to a language model and its answer (the orchestrator's titles);
//! - [`ModelForwarder`]: an agent's model call, sent on as it is and answered as a stream (the model relay);
//! - [`AgentRegistry`]: which agents exist right now, read live and failing closed (ADR 0022), with
//!   [`FixedRegistry`] (the static list) and [`CompositeRegistry`] (two registries as one); each
//!   entry says whom it is for ([`AgentAudience`], ADR 0045);
//! - [`EntitlementSource`]: whether a person's plan covers them right now, read on a sweep and
//!   failing closed, so a lapse suspends their own agents;
//! - [`ArtifactStore`]: where the files agents hand over are kept, by the hash of their content;
//!   the log keeps only the reference (ADR 0032); [`NoArtifacts`] is a deployment without one;
//! - [`PersonFiles`]: where the files a person attaches to a message are kept, by account, thread and
//!   content hash; a message names one by [`FileId`] (ADR 0128); [`NoPersonFiles`] is a deployment without one;
//! - [`PersonRoles`]: the roles a person was last seen with on their own credential, what a key that follows
//!   its maker reads;
//! - [`ToolServerClient`]: the orchestrator as a client of an MCP server, to list its tools and call
//!   one (ADR 0024); what a server answers is untrusted text, and its credentials are
//!   [`ToolSecret`]s that never print;
//! - [`CredentialBroker`]: the credentials of a person's MCP servers: store a key, run an OAuth
//!   authorization, lend a fresh [`CredentialLease`] for one call, revoke (ADR 0046); the port only,
//!   `orch-credential-broker` implements it;
//! - [`SecretStore`]: where the opaque, sealed material of a person's credentials is kept, by
//!   `(owner, server)`, with a compare-and-swap `rotate` (ADR 0046); [`SecretMaterial`] never prints;
//! - [`VaultStore`]: a person's **named** secrets, a new version for every write and the versions a
//!   rotation superseded readable for [`SUPERSEDED_GRACE`] (24 hours), which a configuration names
//!   as `vault:<name>#v<n>` ([`VaultRef`]) and never holds (ADR 0083, amended 2026-11-21);
//! - [`KeyProver`]: proves a pasted key **once** against the provider it is for, after the shape
//!   check of [`check_format`] and before anything is kept (decision row 114 of 2026-11-22);
//!   [`KeyProvider`] is the closed set of providers and their shapes, and [`NoKeyProver`] refuses;
//! - [`UserToolServerStore`]: the definitions of a person's own MCP servers, by `(owner, id)`, at most
//!   eight per person; a definition holds no secret and a URL the guard accepted, and every write of
//!   an existing one is a compare and swap on a [`ServerRevision`] (ADR 0046);
//! - [`UserToolPorts`] (with [`UserTools`], [`UserToolsMode`] and the refusing [`NoUserTools`]): the
//!   definitions store and the broker held together as the bundle holds the others, with the mode a
//!   deployment chose (fixed by the constructor, never set beside the ports) and its egress policy,
//!   and no secret store; [`NoUserToolServers`], [`NoSecrets`] and [`NoBroker`] refuse every call, and
//!   [`KeepsCredentials`] marks the brokers that do not (ADR 0046);
//! - [`PendingAuthorizations`]: the OAuth authorizations that have begun and whose callback has not
//!   come, `state → (owner, server, until)`, used at most once, kept by the state's digest (ADR 0046,
//!   slice 4c); [`NoPendingAuthorizations`] refuses every call;
//! - [`TeamPresetStore`]: a person's saved teams (a lead, up to eight members, a charter, the cap of
//!   hand-offs, the approval mode, the checkpoint rules), kept beside the log with a revision per
//!   write (ADR 0074); a supertrait of [`ThreadStore`], as the prompt library is;
//! - [`EgressPolicy`]: whether a URL a person typed may be fetched and whether a connection may be
//!   made to the addresses its host resolved to (ADR 0046, decision 5); pure, so the broker and the
//!   relay apply one function;
//! - [`AccountErase`]: deleting an account erases what a person owns, in one decision, refused while a job runs,
//!   and keeps only counts under a pseudonym for a set time (ADR 0098);
//! - [`CloudAgents`]: a person's own cloud agents on the platform, made, listed and deleted for one
//!   owner, the platform counting them against an optional limit (ADR 0131);
//! - [`ProjectPayer`]: whoever counts a shared project's work for its owner (ADR 0139);
//! - [`TierSource`]: which tier a person is on, for that limit; [`StampTier`] reads the edge's stamp;
//! - [`Clock`], [`IdGen`]: time and identifiers.
//!
//! No implementation type appears in any signature. Implementations live in separate crates;
//! this crate ships in-memory ones behind the `testkit` feature together with a conformance
//! testkit every `ThreadStore` / `Wakeup` / `AgentClient` / `AgentRegistry` / `ChatModel` / `ArtifactStore` /
//! `ToolServerClient` implementation must pass.

mod account_erase;
mod account_sharing;
mod agent;
mod agent_copies;
mod agent_metrics;
mod agent_schedules;
mod agent_starts;
mod answer_ratings;
mod answer_reports;
mod api_keys;
mod artifacts;
mod auth;
mod blocks;
mod bundle;
mod chat_documents;
mod clock;
mod cloud_agent_sharing;
mod cloud_agent_store;
mod cloud_agents;
mod comments;
mod credentials;
mod egress;
mod entitlement;
mod github_apps;
mod inbox;
mod key_payer;
mod key_pledges;
mod key_provider;
mod lessons;
mod limits;
mod link_flow;
mod links;
mod lookup;
mod meter;
mod model;
mod model_forward;
mod model_keys;
mod notes;
mod notifications;
mod pending;
mod person_files;
mod person_roles;
mod platform_credentials;
mod profiles;
mod project_documents;
mod project_payer;
mod project_store;
mod prompts;
mod provisioner;
mod rate_limit;
mod registry;
mod route;
mod safety_stops;
mod schedules;
mod search;
mod secrets;
mod signup;
mod signup_proofs;
mod skill_library;
mod store;
mod team_bindings;
mod teams;
mod thread_changes;
mod tier;
mod tools;
mod usage_ledger;
mod user_tools;
mod vault;
mod wakeup;

#[cfg(feature = "testkit")]
pub mod memory;
#[cfg(feature = "testkit")]
pub mod testkit;

pub use account_erase::{AccountErase, EraseError, EraseOutcome};
pub use account_sharing::{AccountSharing, AccountSharingError};
pub use agent::{
    AGENT_NOT_STARTED, AgentCardInfo, AgentClient, AgentEndpoint, AgentEnvelope, AgentError,
    AgentStream, AgentTransport, AttachmentLinks, IdemKey, MentionInfo, PersonStamp,
    PresignedLinks, SendAttachment, SendContent, SendData, SendFile, SendRequest, TaskHandle,
    TaskSnapshot, UiSupport, Wire, declared_parts_refusal, lists_media_type, parts_refusal,
};
pub use agent_copies::{AgentCopy, AgentCopyStore};
pub use agent_metrics::{AgentMetrics, MeteredAgentClient};
pub use agent_schedules::{
    AgentScheduleError, AgentScheduleRecord, AgentWhen, MAX_FIRING_ANSWER_BYTES, ScheduleAnswer,
    ScheduleCall, ScheduledFiring,
};
pub use agent_starts::AgentStarts;
pub use answer_ratings::{
    AnswerRating, AnswerRatingCount, AnswerRatingStore, AnswerThumb, MAX_RATED_MODEL_CHARS,
    RATED_TEXT_KEEP_DAYS, RatedAnswerSummary, RatedTexts,
};
pub use answer_reports::{
    ANSWER_REPORT_KEEP_DAYS, AnswerReport, AnswerReportCursor, AnswerReportSummary,
    MAX_REPORT_ID_CHARS, MAX_REPORT_NOTE_CHARS, MAX_REPORT_TEXT_BYTES, NotACursor, ReportHome,
    ReportKind,
};
pub use api_keys::{
    ApiKey, ApiKeyError, ApiKeyGrant, ApiKeyId, ApiKeyRolesMode, ApiKeys, BadDigest, KeyDigest,
    MAX_API_KEY_NAME_CHARS, MAX_API_KEY_ROLE_BYTES, MAX_API_KEY_ROLES, MAX_API_KEY_SCOPE_BYTES,
    MAX_API_KEY_SCOPES, NewApiKey,
};
pub use artifacts::{
    ArtifactError, ArtifactHead, ArtifactKey, ArtifactListing, ArtifactMeta, ArtifactStore,
    ByteStream, CHUNK_BYTES, MAX_NAME_BYTES, MAX_OVERRIDE_BYTES, MAX_PRESIGN_TTL, NoArtifacts,
    PresignedGet, PresignedPut, ResponseOverrides, stream_of,
};
pub use auth::{
    AuthError, Authenticator, ByCredential, CredentialKind, Credentials, DpopCredentials,
    EdgeCredentials, Principal, RefuseAll, Role,
};
pub use blocks::{
    Block, BlockError, BlockId, BlockLift, MAX_BLOCK_PERSON_CHARS, MAX_BLOCK_REASON_CHARS,
    MAX_LISTED_BLOCKS, NewBlock, PersonBlocks,
};
pub use bundle::{NoUserTools, PortSet, Ports, UserToolPorts, UserTools, UserToolsMode};
pub use chat_documents::{ChatDocument, ChatDocuments, HandedOver};
pub use clock::{Clock, IdGen, SystemClock, UuidV7Ids};
pub use cloud_agent_sharing::{
    CloudAgentInvitation, CloudAgentInvitationId, CloudAgentMembers, CloudAgentSharing,
    InviteOutcome, MAX_CLOUD_AGENT_INVITATIONS, NewCloudAgentInvitation,
};
pub use cloud_agent_store::{
    CLOUD_AGENT_LOCK_WAIT, CloudAgentStore, CloudAgentStoreError, StoredCloudAgent,
};
pub use cloud_agents::{CloudAgentRecord, CloudAgents, CloudAgentsError};
pub use comments::{
    COMMENT_LIMIT, COMMENT_PAGE, COMMENT_PARENT_IS_REPLY, COMMENT_PARENT_MISSING, Comment,
    CommentState, CommentStore, MAX_COMMENTS, MAX_PINS, PIN_LIMIT, PIN_TARGET_MISSING, Pin,
    PinKind, Pinned,
};
pub use credentials::{
    ACCOUNT_TOMBSTONE, CredentialBroker, CredentialError, CredentialLease, CredentialRef,
    KeepsCredentials, MAX_CREDENTIAL_REF_BYTES, MAX_OAUTH_STATE_BYTES, MIN_OAUTH_STATE_BYTES,
    ModelCredentials, NoBroker, NoRunBindings, OAuthStart, OAuthState, OAuthStateError,
    RedirectUri, RedirectUriError, RunBinding, RunBindingError, RunBindingStore, RunBindings,
    RunCaller, RunId, RunLease, RunLeaseError, RunLeases, account_of,
};
pub use egress::{
    AddressClass, CheckedAddrs, EgressHost, EgressPolicy, EgressRefusal, EgressTarget, HostPattern,
    HostPatternError, MAX_URL_BYTES, classify_address, is_public_address,
};
pub use entitlement::{Entitlement, EntitlementError, EntitlementSource};
pub use github_apps::{
    Counts, Decision, GITHUB_APP_SOURCE, GithubAppDirectory, GithubAppEntry, GithubAppRecord,
    GithubAppRegistry, GithubAppsError, GithubDeliveryLedger, GithubEvent, GithubLimits,
    GithubTarget, GithubTargets, Happened, Ingested, MAX_UNTRUSTED_BYTES, NewDelivery, RowFor,
    UntrustedText, effective,
};
pub use inbox::{
    InboxFinal, InboxId, InboxItem, InboxLease, InboxPayload, InboxStatus, NewInbox, NewTimer,
    Parking, Received, TIMER_SOURCE, UndecodablePayload,
};
pub use key_payer::{KeyPayer, KeyPayerError};
pub use key_pledges::{KeyPledges, KeyPledgesError};
pub use key_provider::{
    KeyFormatError, KeyProofError, KeyProver, KeyProvider, MAX_KEY_BYTES, NoKeyProver, check_format,
};
pub use lessons::{
    LESSON_PAGE, Lesson, LessonAnswer, LessonCall, LessonPlace, LessonSource, LessonTier,
    MAX_LESSON_ARGUMENT_BYTES,
};
pub use limits::{
    Applies, DEFAULT_QUEUE_WAIT, Level, LimitResource, LimitRule, LimitTable, LimitWindow,
    MAX_GROUP_MEMBERS, MAX_GROUPS, MAX_PROFILES, MAX_RULES, OnExceed, Subject, TableError,
};
pub use link_flow::{LinkFlow, LinkFlowError, LinkRemoved, LinkStart, TokenLease};
pub use links::{
    AccountLink, AccountLinkError, AccountLinks, BadLogin, ExternalId, ExternalLogin, LinkProvider,
    LinkState, MAX_LOGIN_CHARS, NoAccountLinks, UnknownProvider,
};
pub use lookup::{HostLookup, LOOKUP_TIMEOUT, LookupFailure, LookupFuture, judge_lookup};
pub use meter::{
    Enforcement, FileStorageMeter, MessagesMeter, Meter, RunsMeter, SandboxTimeMeter, ThreadsMeter,
    TokensMeter, Usage,
};
pub use model::{ChatAnswer, ChatModel, ChatRequest, ModelError, NoModel, TranscribeRequest};
pub use model_forward::{ForwardAnswer, ForwardBody, ForwardError, ForwardRequest, ModelForwarder};
pub use model_keys::{
    Debt, KeyCheckFailure, KeyStatus, ModelKeyEvent, ModelKeyEventKind, ModelKeyGateway,
    ModelKeyGatewayError, ModelKeyRow, ModelKeyStore, ModelKeyStoreError, ModelKeyVault,
    ModelKeyVaultError,
};
pub use notes::{
    MAX_MEMORY_AGENTS, MAX_NOTES, MAX_READ_NOTES, MemoryErased, MemoryNoteStore,
    MemoryNoteStoreError,
};
pub use notifications::{
    AddressDigest, BadValue, Channel, Device, DeviceAddress, DeviceId, DeviceKeys, DeviceLabel,
    DeviceUpdate, LanguageTag, MAX_DEVICE_LABEL_CHARS, MAX_DEVICES, MAX_LANGUAGE_CHARS, NewDevice,
    Notification, NotificationId, NotificationSettings, NotificationStore, NotificationStoreError,
    NotifyLevel, PRESENCE_LEASE, PRESENCE_RENEW, Platform, Push, PushError, PushKind, PushSender,
    Recorded, Registered, ThreadLevel, notify_kind_word, parse_notify_kind,
};
pub use pending::{
    NoPendingAuthorizations, PendingAuthorization, PendingAuthorizationError,
    PendingAuthorizations, PendingTarget, StateDigest,
};
pub use person_files::{
    AccountSegment, FileId, KeptPersonFile, NoPersonFiles, PERSON_FILES_PREFIX, PersonFileKey,
    PersonFiles,
};
pub use person_roles::{
    MAX_PERSON_ROLE_BYTES, MAX_PERSON_ROLES, PersonRoles, PersonRolesError, SeenRoles,
    normalise_roles,
};
pub use platform_credentials::{
    PlatformCertificateFuture, PlatformClientCertificate, PlatformClientCertificates,
    PlatformCredentials, PlatformCredentialsError, PlatformToken, PlatformTokenFuture,
};
pub use profiles::{
    Assignment, MAX_LISTED_ASSIGNMENTS, MAX_PROFILE_NAME_CHARS, NewAssignment, ProfileAssignments,
    ProfileError,
};
pub use project_documents::ProjectDocuments;
pub use project_payer::{PersonSpend, ProjectPayer, ProjectPayerError, SpendQuery};
pub use project_store::{ProjectChange, ProjectStore};
pub use prompts::{
    MAX_PROMPTS, PROMPT_PAGE, PromptPage, PromptRevision, PromptScope, PromptStore,
    PromptStoreError, PromptSummary, PromptViewer, StoredPrompt,
};
pub use provisioner::{
    AgentKind, AgentOwner, AgentProvisioner, AgentState, BlockedReason, InvalidAgentOwner,
    MAX_OWNER_CHARS, ProvisionError, ProvisionedAgent, ProvisionedRoute,
};
pub use rate_limit::{
    BucketSpec, Charge, MAX_RATE_KEY_BYTES, MemoryRateLimiter, RateDecision, RateLimitError,
    RateLimiter, check_charge, check_rate_key, retry_after_for, retry_after_secs,
};
pub use registry::{
    AUDIENCE_EVERYONE, AgentAudience, AgentListing, AgentRegistry, AudienceRoles,
    CompositeRegistry, FixedRegistry, MAX_AUDIENCE_VALUE_BYTES, MAX_AUDIENCE_VALUES, RegistryEntry,
    RegistryError, STATIC_SOURCE, SourceStatus,
};
pub use route::ByTransport;
pub use safety_stops::{MAX_SAFETY_STOPS_LISTED, SAFETY_STOP_KEEP_DAYS, SafetyStop};
pub use schedules::{
    CALL_WINDOW, CallNoted, DueSchedules, FIRING_LEASE, FiringId, MAX_CALLS, MAX_RUNS,
    ScheduleStore, ScheduleStoreError,
};
pub use search::{
    MatchedMessage, SearchBackfill, SearchPosition, SearchRank, SearchRequest, SearchRow,
    SearchRows, ThreadSearch,
};
pub use secrets::{
    MAX_SECRET_BYTES, MaterialTooLarge, NoSecrets, SecretError, SecretKind, SecretMaterial,
    SecretServer, SecretStore, SecretVersion,
};
pub use signup::{
    Invitation, InvitationId, MAX_INVITE_EMAIL_CHARS, MAX_LISTED_INVITATIONS, MAX_OPEN_INVITATIONS,
    NewInvitation, SignupError, SignupInvites,
};
pub use signup_proofs::SignupProofs;
pub use skill_library::{
    LibraryPage, LibraryQuery, LibraryRoom, MAX_LIBRARY_PAGE, SavedSkillSummary, SkillLibrary,
    SkillLibraryError,
};
pub use store::{
    Admission, AgentBinding, ArchivedFilter, Arrangement, BindingUpdate, ChildThread, ClaimOrder,
    Commit, CommitOutcome, ContextThread, EVENTS_OF_KIND_PAGE, ForkOrigin, IdleThread, Lease,
    ListOrder, MAX_CHILD_SESSION_CHARS, MainThread, NewEvent, NewOutbox, NewThreadRecord,
    OutboxFinal, OutboxId, OutboxItem, OutboxKind, OutboxPayload, OutboxStats, OutboxStatus, Place,
    PurgeClaim, SharingChange, StoreError, ThreadListing, ThreadStore,
    list_events_of_kind_filtering,
};
pub use team_bindings::{CONTEXT_TAKEN, MEMBER_AGENT_CHANGED, MemberBinding, TeamBindingStore};
pub use teams::{
    MAX_TEAM_PRESETS, StoredTeamPreset, TEAM_PRESET_PAGE, TeamPresetPage, TeamPresetRevision,
    TeamPresetStore, TeamPresetStoreError, TeamPresetSummary,
};
pub use thread_changes::{
    Removal, THREAD_CHANGES_KEPT_DAYS, ThreadChangeCursor, ThreadChangeMark, ThreadChangePage,
    ThreadChanges,
};
pub use tier::{StampTier, TierError, TierQuery, TierSource};
pub use tools::{
    ActingFor, MAX_REMOTE_MESSAGE_BYTES, MAX_RESULT_BYTES, MAX_USER_SERVER_TOOLS,
    MAX_USER_TOOL_SCHEMA_BYTES, MAX_USER_TOOL_TITLE_BYTES, MIN_SCRUBBABLE_SECRET_BYTES,
    PROJECT_HEADER, RESERVED_HEADERS, STAMP_HEADERS, THREAD_HEADER, ToolCall, ToolCallOutput,
    ToolDef, ToolProtocol, ToolSecret, ToolServerClient, ToolServerEndpoint, ToolServerError,
    ToolSigning, is_reserved_header,
};
pub use usage_ledger::{UsageBackfill, UsageLedger};
pub use user_tools::{
    DefinitionError, LAST4_CHARS, LAST4_MIN_SECRET_CHARS, MAX_CLIENT_ID_BYTES,
    MAX_HEADER_NAME_BYTES, MAX_NAME_CHARS, MAX_SCOPE_BYTES, MAX_SCOPES, NoUserToolServers,
    ServerRevision, StoredServer, ToolServerStatus, UnavailableReason, UserAuth, UserToolServer,
    UserToolServerId, UserToolServerState, UserToolServerStore, UserToolServerStoreError, last4_of,
};
pub use vault::{
    MAX_VAULT_NAME_CHARS, SUPERSEDED_GRACE, VAULT_PREFIX, VaultError, VaultName, VaultRef,
    VaultRefError, VaultStore,
};
pub use wakeup::{Topic, Wakeup, WakeupCapabilities, WakeupError};
