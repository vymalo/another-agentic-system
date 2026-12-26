//! The orchestrator's configuration file ([ADR 0034], [`docs/api/config.md`]).
//!
//! One YAML file, `version: 1`, closed (an unknown key is an error), with **secrets only by
//! reference** (`{ env: NAME }` or `{ file: PATH }`). This crate is the file's definition and its
//! validation, and it is **pure**: it reads no file and no environment variable, and starts no
//! thread. The binary reads the file and the environment and passes them in, as text and through a
//! [`Resolve`].
//!
//! Loading has three passes, so one run lists every error it can find:
//!
//! 1. [`parse_yaml`]: the text becomes a tree. Merge keys are applied; a tag, a key repeated in
//!    one mapping and a key that is not a string are refused. A syntax error is reported alone,
//!    by line and column.
//! 2. [`check`]: the tree is checked against the JSON Schema generated from the types
//!    ([`schema`]), which yields every violation (unknown keys, reserved keys, wrong types,
//!    missing keys, a plain string where a secret goes), then read into [`Config`].
//! 3. [`Config::validate`]: the rules between keys, and every secret reference resolved. It
//!    returns [`Validated`]: the keys and the [`Secrets`].
//!
//! **No error carries a value** ([`ConfigError`]): a message names the key path and the kind.
//! `jsonschema`'s messages, which quote the value they refuse, are never used.
//!
//! Configuration is the composition root's input, not a port ([ADR 0009]): it decides which
//! compiled-in implementation each port gets. This crate has no implementation type in its
//! public types.
//!
//! [ADR 0034]: ../../../docs/decisions/0034-one-yaml-configuration-secrets-by-reference.md
//! [ADR 0009]: ../../../docs/decisions/0009-swappable-implementations-at-build-time.md
//! [`docs/api/config.md`]: ../../../docs/api/config.md

mod error;
mod price;
mod reserved;
mod rules;
mod secret;
mod shape;
mod tree;
mod types;

pub use error::{ConfigError, ErrorKind, render};
pub use price::{MAX_PRICE_MICROS, PriceError, parse_price};
pub use reserved::{REMOVED, RESERVED, Removed, Reserved, removed, reserved};
pub use rules::{
    CLIENT_METADATA_RESERVED_PATHS, DEFAULT_MAX_ATTEMPTS, EVERY_AGENT, MAX_ICON_BYTES,
    MAX_PROMPT_BYTES, MIN_SECRET_BYTES, PersonSigningKeyValue, Prompts, Secrets, ToolServerSecrets,
    UserSecretKeyValue, Validated, ValidatedArtifacts, ValidatedDatabase, ValidatedUserSecrets,
};
pub use secret::{MAX_SECRET_FILE_BYTES, Resolve, Secret};
pub use shape::{check, schema, schema_text};
pub use tree::parse_yaml;
pub use types::{
    Account, AccountErase, Agents, ArtifactDownloads, ArtifactStoreKind, Artifacts, ArtifactsFs,
    ArtifactsS3, ArtifactsUpload, Asks, Auth, AuthBrowser, AuthDpop, AuthFollowRoles, AuthMode,
    AuthNetworkTier, AuthPermission, AuthRole, AuthScope, AuthScopes, AuthTier, Catalog,
    CatalogApi, CatalogLink, Chat, CloudAgentKindName, CloudAgentLimit, CloudAgentModel,
    CloudAgentSkills, CloudAgents, Config, DEFAULT_ACCOUNT_KEEP_DAYS, DEFAULT_AGENT_LISTEN,
    DEFAULT_BROWSER_SCOPE, DEFAULT_DPOP_FUTURE_SKEW_SECONDS, DEFAULT_DPOP_MAX_AGE_SECONDS,
    DEFAULT_FOLLOW_ROLES_MAX_AGE_HOURS, DEFAULT_GITHUB_API_URL,
    DEFAULT_GITHUB_LEASE_RATE_PER_MINUTE, DEFAULT_GITHUB_LEASE_RENEW_MAX_SECS,
    DEFAULT_GITHUB_LEASE_TTL_SECS, DEFAULT_GITHUB_WEB_URL, DEFAULT_INTERNAL_LISTEN,
    DEFAULT_LANGUAGES, DEFAULT_LEAF_AUDIENCE, DEFAULT_LEAF_TOKEN_PATH, DEFAULT_LISTEN,
    DEFAULT_MAX_FILE_BYTES, DEFAULT_MAX_PER_JOB_BYTES, DEFAULT_OAUTH_CLIENT_NAME,
    DEFAULT_PERSON_ASSERTION_TTL_SECS, DEFAULT_POOL_ACQUIRE_TIMEOUT_MS,
    DEFAULT_POOL_MAX_CONNECTIONS, DEFAULT_PRESIGN_TTL_SECS, DEFAULT_PROVISIONER_READY_SECS,
    DEFAULT_PROVISIONER_REQUEST_SECS, DEFAULT_RETENTION_DAYS, DEFAULT_S3_REGION,
    DEFAULT_SIGNUP_HOOK_TIMEOUT_MS, DEFAULT_SIGNUP_INVITE_DAYS, DEFAULT_SWEEP_INTERVAL_SECS,
    DEFAULT_TOOL_SERVER_TIMEOUT_SECS, DEFAULT_TOOL_SIGNING_TTL_SECS, DEFAULT_UPLOAD_TTL_SECS,
    DEFAULT_USAGE_RETENTION_MONTHS, DacPlaneProvisioner, Database, DatabasePool, DescriptionTask,
    Dispatcher, DispatcherOrder, Endpoint, Environment, Gate, GateCi, GateSource, GithubAppsLimits,
    GithubAppsOpenBao, GithubAssociation, INBOX_REDELIVERY_FLOOR_DAYS, Inbox, Jwt, KillSwitch,
    Language, Leaf, LeafSourceKind, LeaseRateLimit, LeaseRateLimitBackend, LeaseRateLimitRedis,
    LimitAppliesTo, LimitOnExceed, LimitResource, LimitRule, LimitWindow, Limits, Links,
    LinksGithub, Log, LogFormat, MAX_ACCOUNT_KEEP_DAYS, MAX_EGRESS_PATTERNS, MAX_FILE_BYTES_LIMIT,
    MAX_GITHUB_LEASE_RATE_PER_MINUTE, MAX_GITHUB_LEASE_RENEW_SECS, MAX_GITHUB_LEASE_TTL_SECS,
    MAX_IDENTITY_NOTE_CHARS, MAX_LINK_REDIRECT_URIS, MAX_PER_JOB_BYTES_LIMIT,
    MAX_PERSON_ASSERTION_TTL_SECS, MAX_PERSON_SIGNING_KEYS, MAX_PRESIGN_TTL_SECS,
    MAX_RELAY_CALL_SECS, MAX_RELAY_CONCURRENT, MAX_RELAY_MODELS, MAX_RELAY_REQUEST_BYTES,
    MAX_RETENTION_DAYS, MAX_SIGNUP_HOOK_TIMEOUT_MS, MAX_SIGNUP_INVITE_DAYS,
    MAX_SWEEP_INTERVAL_SECS, MAX_THREAD_RETENTION_DAYS, MAX_TOOL_SIGNING_TTL_SECS,
    MAX_UI_LANGUAGES, MAX_UPLOAD_BYTES_LIMIT, MAX_UPLOAD_TTL_SECS, MAX_USAGE_PRICED_MODELS,
    MAX_USAGE_RETENTION_MONTHS, MAX_USER_SECRET_KEYS, MAX_VAPID_SUBJECT_CHARS,
    MIN_GITHUB_LEASE_RATE_PER_MINUTE, MIN_GITHUB_LEASE_TTL_SECS, MIN_PERSON_ASSERTION_TTL_SECS,
    MIN_PRESIGN_TTL_SECS, MIN_SIGNUP_HOOK_TIMEOUT_MS, MIN_UPLOAD_TTL_SECS, Marketplace,
    MarketplaceSkill, Mcp, ModelRelay, ModelRelayModel, Models, OAUTH_CALLBACK_PATH,
    ORPHAN_FILES_FLOOR_DAYS, OwnKeys, OwnKeysGateway, OwnKeysVault, Person, PersonAgent,
    PersonClaim, PersonMemory, PersonSigning, PersonSigningKey, PoolValues, ProjectDocuments,
    Projects, ProjectsGateway, Prompt, ProvisionedKind, Provisioner, ProvisionerCredentials, Push,
    PushWebPush, ReasoningEffort, Recompute, Registry, Retention, RetentionAge, RetentionFiles,
    Role, SecretRef, SecretStoreKind, Server, ServerAgentListener, ServerAgentTls,
    ServerAgentVerify, ServerAgentVerifyRedis, ServerInternal, Sharing, SharingMode, SharingPublic,
    SharingRateLimit, SharingRateLimitBackend, SharingRateLimitRedis, Signup, SignupHook,
    SignupMode, SplitScope, Steps, SuggestionsTask, Surface, Tasks, ThreadTools, TitleTask,
    ToolServer, ToolServerProtocol, ToolServerSigning, TranscriptionTask, Ui, UrlRef, Usage,
    UsageModelPrice, UsagePrices, UsageSandboxPrice, UserSecretKey, UserSecrets,
    UserSecretsOpenbao, UserSecretsPg, UserToolServers, UserToolServersEgress,
    UserToolServersOauth, WebhookGeneric, WebhookGithub, WebhookGithubApps, Webhooks,
};

/// The version of the file's format this build reads.
pub const SUPPORTED_VERSION: u32 = 1;

/// The three passes on `text`, for a caller that has nothing to overlay on the tree: the file
/// is `text`, relative paths are relative to `base_dir`, secrets are resolved through
/// `resolver`.
///
/// # Errors
///
/// The syntax error of pass 1, the shape errors of pass 2 or the rule errors of pass 3: the
/// first pass that has any, with all of that pass's errors.
pub fn load(
    text: &str,
    base_dir: &std::path::Path,
    resolver: &dyn Resolve,
) -> Result<Validated, Vec<ConfigError>> {
    let tree = parse_yaml(text)?;
    check(&tree)?.validate(base_dir, resolver)
}
