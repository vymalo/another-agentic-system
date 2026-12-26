//! Pass 3: the rules the schema cannot say, and the secrets resolved.
//!
//! [`Config::validate`] checks the cross-key rules (both or neither of `threadTools.url` and
//! `secret`; a surface that is mounted has what it needs), the URLs and hosts, and resolves every
//! secret reference, collecting every error. It reads nothing itself: the environment and the
//! files come through a [`Resolve`].
//!
//! What needs the agents file, the build's features or the gate rules of the application (a gate
//! that requires `ci` names a check, a verifier is another configured agent, a surface this build
//! compiled in) is not here: it needs more than the file, and the binary checks it.

use std::collections::{BTreeMap, BTreeSet};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};

use url::{Host, Url};

use crate::error::{ConfigError, ErrorKind};
use crate::secret::{MAX_SECRET_FILE_BYTES, Resolve, Secret};
use crate::tree::child;
use crate::types::{
    AccountErase, ArtifactDownloads, ArtifactStoreKind, Artifacts, Auth, AuthMode, AuthPermission,
    AuthScope, AuthScopes, CloudAgentKindName, CloudAgents, Config, Database, Environment,
    INBOX_REDELIVERY_FLOOR_DAYS, LeafSourceKind, LeaseRateLimit, LeaseRateLimitBackend,
    LimitAppliesTo, LimitOnExceed, LimitResource, LimitRule, LimitWindow, Limits, Links, LogFormat,
    MAX_ACCOUNT_KEEP_DAYS, MAX_GITHUB_LEASE_RATE_PER_MINUTE, MAX_GITHUB_LEASE_RENEW_SECS,
    MAX_GITHUB_LEASE_TTL_SECS, MAX_IDENTITY_NOTE_CHARS, MAX_LINK_REDIRECT_URIS,
    MAX_PERSON_ASSERTION_TTL_SECS, MAX_PERSON_SIGNING_KEYS, MAX_PRESIGN_TTL_SECS,
    MAX_RELAY_CALL_SECS, MAX_RELAY_CONCURRENT, MAX_RELAY_MODELS, MAX_RELAY_REQUEST_BYTES,
    MAX_SIGNUP_HOOK_TIMEOUT_MS, MAX_SIGNUP_INVITE_DAYS, MAX_UPLOAD_BYTES_LIMIT,
    MAX_UPLOAD_TTL_SECS, MAX_VAPID_SUBJECT_CHARS, MIN_GITHUB_LEASE_RATE_PER_MINUTE,
    MIN_GITHUB_LEASE_TTL_SECS, MIN_PERSON_ASSERTION_TTL_SECS, MIN_PRESIGN_TTL_SECS,
    MIN_SIGNUP_HOOK_TIMEOUT_MS, MIN_UPLOAD_TTL_SECS, ModelRelay, OAUTH_CALLBACK_PATH,
    ORPHAN_FILES_FLOOR_DAYS, OwnKeys, Person, Projects, ProjectsGateway, Prompt, Provisioner,
    ProvisionerCredentials, Push, PushWebPush, RetentionAge, RetentionFiles, SecretRef,
    SecretStoreKind, ServerAgentVerify, SharingMode, SharingRateLimit, SharingRateLimitBackend,
    Signup, SignupMode, Surface, ToolServer, ToolServerSigning, UrlRef, UserSecrets,
    UserToolServers, WebhookGithubApps,
};

/// The fewest characters of the key `account.erase.pseudonymKeyEnv` names.
const MIN_PSEUDONYM_KEY_CHARS: usize = 32;
/// The tokens of the run routes: the orchestrator's own, each agent's, the meter's, the injector's, the eraser's, the
/// blocker's, the report reader's.
type InternalTokens = (
    Option<Secret>,
    BTreeMap<String, Secret>,
    Option<Secret>,
    Option<Secret>,
    Option<Secret>,
    Option<Secret>,
    Option<Secret>,
    Option<Secret>,
);

/// What `gate.maxAttempts` is when it is not set and the cap allows it (the core's default).
pub const DEFAULT_MAX_ATTEMPTS: u64 = 3;

/// What `toolServers[].defaultFor` says for every agent: `["*"]`.
pub const EVERY_AGENT: &str = "*";

/// The shortest HMAC key or webhook secret: 32 bytes, what `openssl rand -hex 32` gives.
pub const MIN_SECRET_BYTES: usize = 32;

/// The longest a task's prompt may be, 4 KiB: the guidance of a model call that costs a few tokens.
pub const MAX_PROMPT_BYTES: usize = 4 * 1024;

/// The most bytes of a tool server's icon (`toolServers[].icon`, a `data:` URI): 8 KiB.
pub const MAX_ICON_BYTES: usize = 8 * 1024;

/// The headers a tool server's `headers` may not set: the ones the orchestrator's own MCP client
/// owns (`Authorization` is `bearer`).
const RESERVED_HEADERS: &[&str] = &[
    "authorization",
    "accept",
    "content-type",
    "host",
    "mcp-session-id",
    "mcp-protocol-version",
    "last-event-id",
];

/// What is wrong with a model endpoint's base URL, written or read.
const BASE_URL_EXPECTED: &str =
    "expected an http:// or https:// URL, like https://api.example.com/v1";

/// The secrets of a valid configuration, resolved. `Debug` shows references, never values.
#[derive(Debug, Clone)]
pub struct Secrets {
    /// `database.url`.
    pub database_url: Secret,
    /// `database.directUrl`, when the file sets it.
    pub database_direct_url: Option<Secret>,
    /// `agents.registry.token`.
    pub registry_token: Option<Secret>,
    /// `agents.registry.agentToken`.
    pub registry_agent_token: Option<Secret>,
    /// `threadTools.secret`.
    pub thread_tools_secret: Option<Secret>,
    /// `threadTools.previousSecret`.
    pub thread_tools_previous_secret: Option<Secret>,
    /// `person.subjectKey`; `None` without the section.
    pub person_subject_key: Option<Secret>,
    /// `person.signing.keys`, in the order of the file, each a PKCS#8 PEM private key; empty without
    /// the section.
    pub person_signing_keys: Vec<PersonSigningKeyValue>,
    /// `links.github.clientSecret`; `None` without the section.
    pub links_github_client_secret: Option<Secret>,
    /// `person.agents.<id>.leaseKey`, by agent id; an agent that has none has no entry.
    pub person_lease_keys: BTreeMap<String, Secret>,
    /// `signup.hook.secret`; `None` without the hook.
    pub signup_hook_secret: Option<Secret>,
    /// `push.addressKey`; `None` without the section.
    pub push_address_key: Option<Secret>,
    /// `push.webPush.vapidPrivateKey`; `None` without it.
    pub push_vapid_private_key: Option<Secret>,
    /// The variable `account.erase.pseudonymKeyEnv` names, read; `None` without the section.
    pub account_erase_pseudonym_key: Option<Secret>,
    /// `sharing.secret`.
    pub sharing_secret: Option<Secret>,
    /// `sharing.previousSecret`.
    pub sharing_previous_secret: Option<Secret>,
    /// `artifacts.s3.accessKeyId`; `None` unless `artifacts.store` is `s3`.
    pub s3_access_key_id: Option<Secret>,
    /// `artifacts.s3.secretAccessKey`; `None` unless `artifacts.store` is `s3`.
    pub s3_secret_access_key: Option<Secret>,
    /// `models.endpoints.<name>.baseUrl` when it is a reference, by endpoint name, read and
    /// checked as an `http` or `https` URL. A URL is not a credential, but a deployment that
    /// keeps it in a secret store does not want it printed: `Debug` shows the reference. An
    /// endpoint whose URL is written in the file has no entry; use [`Validated::model_base_url`].
    pub model_base_urls: BTreeMap<String, Secret>,
    /// `links.github.leaseRateLimit.redis.url`: the Redis of the lease routes' buckets, with its credentials. `None`
    /// unless the backend is `redis`.
    pub lease_rate_limit_redis_url: Option<Secret>,
    /// `sharing.rateLimit.redis.url`: the Redis of the public routes' buckets, with its credentials. `None` unless the
    /// backend is `redis`.
    pub sharing_rate_limit_redis_url: Option<Secret>,
    /// `server.agentListener.verify.redis.url`: the identity provider's Redis, with its credentials (ADR 0126). `None` without the section.
    pub agent_verify_redis_url: Option<Secret>,
    /// `server.internal.token`: the orchestrator's own bearer token on the run routes (ADR 0084).
    pub internal_token: Option<Secret>,
    /// `server.internal.agents`: each agent's bearer token on the run routes, by agent id.
    pub internal_agent_tokens: BTreeMap<String, Secret>,
    /// `server.internal.meter`: the operator's meter bearer token on the account route (ADR 0108).
    pub internal_meter_token: Option<Secret>,
    /// `server.internal.eraser`: the bearer token of the service that erases accounts.
    pub internal_eraser_token: Option<Secret>,
    /// `server.internal.blocker`: the bearer token of the service through which staff block a person.
    pub internal_blocker_token: Option<Secret>,
    /// `server.internal.reportReader`: the bearer token of the service through which support staff list the
    /// reports on an answer.
    pub internal_report_reader_token: Option<Secret>,
    /// `server.internal.projectReader`: the bearer token of the service that counts what a shared project uses.
    pub internal_project_reader_token: Option<Secret>,
    /// `server.internal.injector`: the model-credential injector's bearer token on the lease route
    /// (ADR 0084).
    pub internal_injector_token: Option<Secret>,
    /// `webhooks.generic.secrets`; empty when the section is absent or this process serves no
    /// routes (a worker is not asked for secrets it would never use).
    pub webhook_generic: Vec<Secret>,
    /// `webhooks.github.secrets`; empty as above.
    pub webhook_github: Vec<Secret>,
    /// The credentials of `toolServers`, by server id; a server that has none has no entry.
    pub tool_servers: BTreeMap<String, ToolServerSecrets>,
    /// `secrets.pg.keys`, in the order of the file, each read and checked to be 64 hexadecimal
    /// characters; empty without the section.
    pub user_secret_keys: Vec<UserSecretKeyValue>,
    /// `secrets.openbao.token`; `None` unless `secrets.store` is `openbao`.
    pub openbao_token: Option<Secret>,
    /// `secrets.openbao.caFile`, read: the PEM text of the certificates. A certificate is public,
    /// but it is held as a `Secret` for the one reader that resolves a file the same way.
    pub openbao_ca: Option<Secret>,
    /// `provisioner.credentials.clientSecret`; `None` without the section, and for credentials
    /// that need none (`openbao-pki`).
    pub provisioner_client_secret: Option<Secret>,
    /// `provisioner.credentials.caFile` (`openbao-pki`), read: the PEM text of the certificates
    /// OpenBao's certificate is checked against. A certificate is public, but it is held as a
    /// `Secret` for the one reader that resolves a file the same way.
    pub provisioner_openbao_ca: Option<Secret>,
    /// `provisioner.credentials.serverCaFile` (`openbao-pki`), read: the PEM text of the
    /// certificates the platform's listener is checked against.
    pub provisioner_server_ca: Option<Secret>,
    /// `webhooks.githubApps.openbao.caFile`, read: the PEM text of the certificates OpenBao's certificate is
    /// checked against. `None` without the file, and for a process that serves no routes.
    pub github_apps_openbao_ca: Option<Secret>,
    /// `ownKeys.vault.caFile`, read: the PEM text of the certificates the vault's certificate is checked against.
    pub own_keys_vault_ca: Option<Secret>,
    /// `ownKeys.gateway.caFile`, read: the PEM text of the certificates the gateway's certificate is checked against.
    pub own_keys_gateway_ca: Option<Secret>,
    /// `projects.gateway.caFile`, read.
    pub projects_gateway_ca: Option<Secret>,
}

/// One key of `person.signing.keys`, resolved. `Debug` shows the reference, never the key.
#[derive(Debug, Clone)]
pub struct PersonSigningKeyValue {
    /// The key's `kid`.
    pub id: String,
    /// The PKCS#8 PEM text of the private key.
    pub key: Secret,
}

/// One key of `secrets.pg.keys`, resolved. `Debug` shows the reference, never the key.
#[derive(Debug, Clone)]
pub struct UserSecretKeyValue {
    /// The key's id.
    pub id: String,
    /// The key as it was read: 64 hexadecimal characters, perhaps with white space around them
    /// (`orch-secrets-pg`'s `KeyBytes::from_hex` cuts it).
    pub key: Secret,
}

/// The credentials of one tool server, resolved. `Debug` shows references, never values.
#[derive(Debug, Clone, Default)]
pub struct ToolServerSecrets {
    /// `toolServers[].bearer`.
    pub bearer: Option<Secret>,
    /// `toolServers[].headers`, by header name as written in the file, in the order of the names.
    pub headers: Vec<(String, Secret)>,
    /// `toolServers[].signing.key`: the PEM text as it was read. That it is an Ed25519 key is checked where it is used (the
    /// binary), which has the crypto; here it is only a value that was found and is not blank.
    pub signing_key: Option<Secret>,
}

/// The prompts of the tasks (`tasks.<task>.system`), read: the text itself, whether it was written
/// inline or in a file. A task with no `system` has none here and runs on the core's guidance.
/// Not secrets: they are shown by `--print-config` as the reference the file has.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prompts {
    /// `tasks.title.system`.
    pub title: Option<String>,
    /// `tasks.description.system`.
    pub description: Option<String>,
    /// `tasks.suggestions.system`.
    pub suggestions: Option<String>,
}

/// A configuration that passed the three passes: the keys (defaults filled in), the secrets and
/// the prompts, resolved.
#[derive(Debug, Clone)]
pub struct Validated {
    /// The keys.
    pub config: Config,
    /// The secrets.
    pub secrets: Secrets,
    /// The prompts of the tasks.
    pub prompts: Prompts,
    /// The directory the relative paths of the file are relative to.
    pub base_dir: PathBuf,
}

impl Validated {
    /// `agents.file`, resolved against the directory of the configuration file.
    pub fn agents_file(&self) -> Option<PathBuf> {
        self.config
            .agents
            .file
            .as_deref()
            .map(|p| join(&self.base_dir, p))
    }

    /// `mcp.tokensFile`, resolved against the directory of the configuration file.
    pub fn mcp_tokens_file(&self) -> Option<PathBuf> {
        self.config
            .mcp
            .tokens_file
            .as_deref()
            .map(|p| join(&self.base_dir, p))
    }
}

impl Validated {
    /// The base URL of the model endpoint `name`, as the file gives it or as its reference read
    /// it (untrimmed of a trailing `/`); `None` when the file has no such endpoint.
    pub fn model_base_url(&self, name: &str) -> Option<&str> {
        match &self.config.models.endpoints.get(name)?.base_url {
            UrlRef::Literal(url) => Some(url),
            UrlRef::Ref(_) => self.secrets.model_base_urls.get(name).map(Secret::expose),
        }
    }

    /// `artifacts.fs.root`, resolved against the directory of the configuration file; `None`
    /// unless `artifacts.store` is `fs`.
    pub fn artifacts_fs_root(&self) -> Option<PathBuf> {
        let artifacts = self.config.artifacts.as_ref()?;
        match artifacts.store {
            ArtifactStoreKind::Fs => artifacts
                .fs
                .as_ref()
                .map(|fs| join(&self.base_dir, &fs.root)),
            ArtifactStoreKind::S3 => None,
        }
    }
}

/// The artifact store of a configuration, and nothing else of it: what a process that only needs
/// the store reads ([`Config::validate_artifacts`], `orchestrator artifacts migrate`, ADR 0058
/// A5.4). `Debug` shows references, never values.
#[derive(Debug, Clone)]
pub struct ValidatedArtifacts {
    /// `artifacts`, defaults filled in.
    pub artifacts: Artifacts,
    /// `artifacts.s3.accessKeyId`; `None` unless `artifacts.store` is `s3`.
    pub s3_access_key_id: Option<Secret>,
    /// `artifacts.s3.secretAccessKey`; `None` unless `artifacts.store` is `s3`.
    pub s3_secret_access_key: Option<Secret>,
    /// `log.format`.
    pub log_format: LogFormat,
}

/// The database and the secret store of a configuration, and nothing else of it: what a process
/// that only re-seals secrets reads ([`Config::validate_user_secrets`], `orchestrator secrets
/// rewrap`, ADR 0046). `Debug` shows references, never values.
#[derive(Debug, Clone)]
pub struct ValidatedUserSecrets {
    /// `database.url`.
    pub database_url: Secret,
    /// `database.directUrl`, when the file sets it.
    pub database_direct_url: Option<Secret>,
    /// `secrets`, defaults filled in.
    pub secrets: UserSecrets,
    /// `secrets.pg.keys`, resolved; empty unless `secrets.store` is `pg`.
    pub keys: Vec<UserSecretKeyValue>,
    /// `secrets.openbao.token`; `None` unless `secrets.store` is `openbao`.
    pub openbao_token: Option<Secret>,
    /// `secrets.openbao.caFile`, read; `None` unless the file names one.
    pub openbao_ca: Option<Secret>,
    /// `log.format`.
    pub log_format: LogFormat,
}

/// The database of a configuration, and nothing else of it: what a process that only reads the
/// database through a command needs ([`Config::validate_database`], `orchestrator usage backfill`,
/// ADR 0065). `Debug` shows references, never values.
#[derive(Debug, Clone)]
pub struct ValidatedDatabase {
    /// `database.url`.
    pub database_url: Secret,
    /// `database.directUrl`, when the file sets it.
    pub database_direct_url: Option<Secret>,
    /// `log.format`.
    pub log_format: LogFormat,
}

fn join(base: &Path, path: &str) -> PathBuf {
    let path = Path::new(path);
    if path.is_absolute() {
        path.to_owned()
    } else {
        base.join(path)
    }
}

impl Config {
    /// The surfaces this configuration mounts: the list, or `[agui]` when none is given.
    pub fn mounted_surfaces(&self) -> Vec<Surface> {
        self.server
            .surfaces
            .clone()
            .unwrap_or_else(|| vec![Surface::Agui])
    }

    /// This configuration with the defaults that depend on other keys filled in, as
    /// `--print-config` shows it: the surfaces, and the attempts a gate allows.
    #[must_use]
    pub fn effective(&self) -> Config {
        let mut config = self.clone();
        config.server.surfaces = Some(self.mounted_surfaces());
        // the pool with every default applied, under its own name (the alias is folded in)
        let pool = self.database.pool_values();
        config.database.max_connections = None;
        config.database.pool = crate::DatabasePool {
            max_connections: Some(pool.max_connections),
            min_connections: Some(pool.min_connections),
            acquire_timeout_ms: Some(pool.acquire_timeout_ms),
            idle_timeout_ms: Some(pool.idle_timeout_ms),
            max_lifetime_ms: Some(pool.max_lifetime_ms),
        };
        config.gate.max_attempts = Some(
            self.gate
                .max_attempts
                .unwrap_or_else(|| DEFAULT_MAX_ATTEMPTS.min(self.gate.max_attempts_cap)),
        );
        config
    }

    /// Pass 3: checks the rules between keys and resolves every secret through `resolver`.
    /// `base_dir` is the directory of the configuration file, which relative paths are relative
    /// to.
    ///
    /// # Errors
    ///
    /// Every error, sorted by key path. None carries a value.
    pub fn validate(
        self,
        base_dir: &Path,
        resolver: &dyn Resolve,
    ) -> Result<Validated, Vec<ConfigError>> {
        let mut checker = Checker {
            errors: Vec::new(),
            base_dir,
            resolver,
        };
        checker.rules(&self);
        let secrets = checker.secrets(&self);
        let prompts = checker.prompts(&self);
        let mut errors = checker.errors;
        match secrets {
            Some(secrets) if errors.is_empty() => Ok(Validated {
                config: self,
                secrets,
                prompts,
                base_dir: base_dir.to_owned(),
            }),
            _ => {
                errors.sort();
                errors.dedup();
                Err(errors)
            }
        }
    }
}

impl Config {
    /// Pass 3 for a process that needs the artifact store and nothing else: only the rules of the
    /// `artifacts` section (the store has its section and the other has none, a bucket, a region,
    /// an endpoint, a prefix and the fetch hosts can be used; the download, presign and upload
    /// settings and the public endpoint, which the server refuses to start with when they are
    /// wrong, so a process that writes to that bucket refuses them too), and only the secrets of the store
    /// (`artifacts.s3.accessKeyId` and `secretAccessKey`) resolved. The database, the agents, the
    /// thread-tools key, the model keys and every other section are neither checked nor read: a
    /// process that does not use them is not given them, and an error about them is not its
    /// business. The file's shape (pass 2) has been checked whole by [`check`](crate::check).
    ///
    /// # Errors
    ///
    /// Every error of the section, sorted by key path. None carries a value.
    pub fn validate_artifacts(
        self,
        base_dir: &Path,
        resolver: &dyn Resolve,
    ) -> Result<ValidatedArtifacts, Vec<ConfigError>> {
        let Some(artifacts) = self.artifacts else {
            return Err(vec![ConfigError::invalid(
                "artifacts",
                "required: this command reads the artifact store from the configuration file",
            )]);
        };
        let mut checker = Checker {
            errors: Vec::new(),
            base_dir,
            resolver,
        };
        // everything the server checks of the section and needs nothing else for: the store, the
        // download and upload settings and the public endpoint. (What an upload needs of the
        // thread-tools surface is the service's business, and is not checked here.)
        checker.artifacts(&artifacts);
        checker.downloads(&artifacts);
        checker.uploads_of_the_section(
            &artifacts,
            self.server.environment == Environment::Production,
        );
        let (s3_access_key_id, s3_secret_access_key) = match (artifacts.store, &artifacts.s3) {
            (ArtifactStoreKind::S3, Some(s3)) => (
                checker.resolve(&s3.access_key_id, "artifacts.s3.accessKeyId", true),
                checker.resolve(&s3.secret_access_key, "artifacts.s3.secretAccessKey", true),
            ),
            _ => (None, None),
        };
        let mut errors = checker.errors;
        if errors.is_empty() {
            Ok(ValidatedArtifacts {
                artifacts,
                s3_access_key_id,
                s3_secret_access_key,
                log_format: self.log.format,
            })
        } else {
            errors.sort();
            errors.dedup();
            Err(errors)
        }
    }
}

impl Config {
    /// Pass 3 for a process that needs the database and the secret store and nothing else: only
    /// the rules of the `secrets` section (the store has its section, every key is an id and 64
    /// hexadecimal characters, `current` names one), and only `database.url` and the keys
    /// resolved. The agents, the thread-tools key, the model keys and every other section are
    /// neither checked nor read: a process that does not use them is not given them. The file's
    /// shape (pass 2) has been checked whole by [`check`](crate::check).
    ///
    /// # Errors
    ///
    /// Every error of the section and of `database.url`, sorted by key path. None carries a
    /// value.
    pub fn validate_user_secrets(
        self,
        base_dir: &Path,
        resolver: &dyn Resolve,
    ) -> Result<ValidatedUserSecrets, Vec<ConfigError>> {
        let Some(section) = self.secrets else {
            return Err(vec![ConfigError::invalid(
                "secrets",
                "required: this command reads the secret store's keys from the configuration file",
            )]);
        };
        let mut checker = Checker {
            errors: Vec::new(),
            base_dir,
            resolver,
        };
        checker.user_secrets(&section);
        let (database_url, database_direct_url) = checker.database(&self.database);
        let keys = checker.user_secret_keys(&section);
        let (openbao_token, openbao_ca) = checker.user_secrets_openbao(&section);
        let mut errors = checker.errors;
        match database_url {
            Some(database_url) if errors.is_empty() => Ok(ValidatedUserSecrets {
                database_url,
                database_direct_url,
                secrets: section,
                keys,
                openbao_token,
                openbao_ca,
                log_format: self.log.format,
            }),
            _ => {
                errors.sort();
                errors.dedup();
                Err(errors)
            }
        }
    }
}

impl Config {
    /// Pass 3 for a process that needs the database and nothing else: only `database.url` is
    /// resolved. The agents, the thread-tools key, the model keys, the secret store and every
    /// other section are neither checked nor read: a process that does not use them is not given
    /// them. The file's shape (pass 2) has been checked whole by [`check`](crate::check).
    ///
    /// # Errors
    ///
    /// Every error of `database.url`, sorted by key path. None carries a value.
    pub fn validate_database(
        self,
        base_dir: &Path,
        resolver: &dyn Resolve,
    ) -> Result<ValidatedDatabase, Vec<ConfigError>> {
        let mut checker = Checker {
            errors: Vec::new(),
            base_dir,
            resolver,
        };
        let (database_url, database_direct_url) = checker.database(&self.database);
        let mut errors = checker.errors;
        match database_url {
            Some(database_url) if errors.is_empty() => Ok(ValidatedDatabase {
                database_url,
                database_direct_url,
                log_format: self.log.format,
            }),
            _ => {
                errors.sort();
                errors.dedup();
                Err(errors)
            }
        }
    }
}

struct Checker<'a> {
    errors: Vec<ConfigError>,
    base_dir: &'a Path,
    resolver: &'a dyn Resolve,
}

impl Checker<'_> {
    fn invalid(&mut self, path: impl Into<String>, reason: impl Into<String>) {
        self.errors.push(ConfigError::invalid(path, reason));
    }

    fn rules(&mut self, cfg: &Config) {
        let surfaces = cfg.mounted_surfaces();
        let mounts = |s: Surface| surfaces.contains(&s);
        let serves = cfg.server.role.runs_control_plane();

        // server
        if cfg.server.listen.parse::<SocketAddr>().is_err() {
            self.invalid("server.listen", "not a socket address like 0.0.0.0:8080");
        }
        self.internal(cfg);
        self.agent_listener(
            cfg,
            mounts(Surface::ThreadTools) || cfg.model_relay.is_some(),
        );
        self.leaf(cfg);
        if let Some(listed) = &cfg.server.surfaces {
            for (i, surface) in listed.iter().enumerate() {
                if listed[..i].contains(surface) {
                    self.invalid(
                        format!("server.surfaces[{i}]"),
                        "a surface is listed more than once",
                    );
                }
            }
        }
        if let Some(url) = &cfg.server.public_url
            && !is_origin(url)
        {
            self.invalid(
                "server.publicUrl",
                "must be an origin such as https://chat.example.com: http or https, a host, no \
                 credentials, path, query or fragment",
            );
        }

        self.database_pool(&cfg.database);
        self.cors(cfg);
        self.min_client_version(cfg);
        self.base_path(cfg);

        // ui.history: the web may not ask for more turns than a page may hold
        for (key, turns) in [
            ("ui.history.initialTurns", cfg.ui.history.initial_turns),
            ("ui.history.pageTurns", cfg.ui.history.page_turns),
        ] {
            if turns > cfg.server.history.max_turns {
                self.invalid(
                    key,
                    "is above server.history.maxTurns, and the server would refuse it",
                );
            }
        }

        // ui.languages (ADR 0085): the interface languages the screens offer. The list is the web's
        // picker, so a tag is held to the shape the client sends (a language, an optional script and
        // an optional region), not to the wider grammar a message may carry. Its size is the
        // schema's (`minItems` 1, `maxItems` MAX_UI_LANGUAGES); the grammar and the case-insensitive
        // uniqueness the schema cannot say are checked here.
        for (i, tag) in cfg.ui.languages.iter().enumerate() {
            if !is_locale_tag(tag) {
                self.invalid(
                    format!("ui.languages[{i}]"),
                    "not a language tag an interface offers (a language, an optional script and an optional region), like en-GB",
                );
            }
            if cfg.ui.languages[..i]
                .iter()
                .any(|earlier| earlier.eq_ignore_ascii_case(tag))
            {
                self.invalid(
                    format!("ui.languages[{i}]"),
                    "a language is listed more than once",
                );
            }
        }

        // agents
        let registry_url = cfg.agents.registry.as_ref().map(|r| r.url.as_str());
        if cfg.agents.file.is_none() && registry_url.is_none() {
            self.invalid(
                "agents.file",
                "required unless agents.registry.url is set (the agents have to come from somewhere)",
            );
        }
        if let Some(url) = registry_url
            && !is_plain_http_url(url)
        {
            self.invalid(
                "agents.registry.url",
                "expected an absolute http:// or https:// URL with a host and no user name or \
                 password, like https://platform.example.com/registry/v1/agents",
            );
        }

        // gate
        if let Some(attempts) = cfg.gate.max_attempts
            && attempts > cfg.gate.max_attempts_cap
        {
            self.invalid("gate.maxAttempts", "is above gate.maxAttemptsCap");
        }

        // usage
        self.usage(&cfg.usage);

        // models and tasks
        for (name, endpoint) in &cfg.models.endpoints {
            let at = format!("models.endpoints.{}", crate::tree::display_key(name));
            if !is_slug(name) {
                self.invalid(
                    &at,
                    "an endpoint name is a slug: a to z, 0 to 9 and -, 1 to 32 characters",
                );
            }
            // a written URL is checked here; one read through a reference is checked once it
            // has been read, with the secrets (`secrets`), under the same key and message
            if let UrlRef::Literal(url) = &endpoint.base_url
                && !is_http_url(url)
            {
                self.invalid(format!("{at}.baseUrl"), BASE_URL_EXPECTED);
            }
        }
        // a task names an endpoint that exists: the model port answers `NotConfigured` for any
        // other, so this check is what makes that a bug and never a configuration outcome
        let tasks = [
            ("tasks.title", cfg.tasks.title.as_ref().map(|t| &t.endpoint)),
            (
                "tasks.description",
                cfg.tasks.description.as_ref().map(|t| &t.endpoint),
            ),
            (
                "tasks.suggestions",
                cfg.tasks.suggestions.as_ref().map(|t| &t.endpoint),
            ),
        ];
        // the voice note task names one only when it is on and says so: its absence is the default,
        // which is skipped when the file has no such endpoint
        let transcription = cfg
            .tasks
            .transcription
            .as_ref()
            .filter(|t| t.enabled)
            .map(|t| &t.endpoint);
        let tasks = tasks
            .into_iter()
            .chain([("tasks.transcription", transcription)]);
        for (path, endpoint) in tasks {
            if let Some(endpoint) = endpoint
                && !cfg.models.endpoints.contains_key(endpoint)
            {
                self.invalid(
                    format!("{path}.endpoint"),
                    "names no endpoint of models.endpoints",
                );
            }
        }

        // artifacts
        if let Some(artifacts) = &cfg.artifacts {
            self.artifacts(artifacts);
            self.downloads(artifacts);
            self.uploads(
                cfg,
                artifacts,
                mounts(Surface::ThreadTools),
                cfg.server.environment == Environment::Production,
            );
        }

        // secrets
        if let Some(section) = &cfg.secrets {
            self.user_secrets(section);
        }

        // provisioner
        if let Some(section) = &cfg.provisioner {
            self.provisioner(section);
            // ADR 0108: a person's own agent carries their account, and the account is the `sub`.
            // The alphabet alone cannot tell: a user name or another claim passes it.
            if !reads_sub(&cfg.auth) {
                self.invalid(
                    "provisioner",
                    "needs auth.mode jwt with auth.jwt.userClaim: sub: a person's own agent is \
                     charged to the identity provider's sub, never an e-mail address or another \
                     claim (ADR 0108). The owner key moves to the sub with the owner-key \
                     migration (ANR-1524): run `orchestrator owners report` first (ANR-1523)",
                );
            }
        }

        if let Some(section) = &cfg.cloud_agents {
            self.cloud_agents(cfg, section);
        }

        // ownKeys (ADR 0137)
        if let Some(section) = &cfg.model_relay {
            self.model_relay(cfg, section);
        }
        if let Some(section) = &cfg.own_keys {
            self.own_keys_section(cfg, section);
        }
        if let Some(gateway) = cfg.projects.as_ref().and_then(|p| p.gateway.as_ref()) {
            self.projects_gateway(cfg, gateway);
        }

        if let Some(section) = &cfg.projects {
            self.projects(section);
        }

        if let Some(section) = &cfg.marketplace {
            let mut seen = std::collections::BTreeSet::new();
            for (i, skill) in section.skills.iter().enumerate() {
                let at = format!("marketplace.skills[{i}]");
                let id = skill.id.as_str();
                let plain = !id.is_empty()
                    && id.len() <= 64
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    && !id.starts_with('-')
                    && !id.ends_with('-')
                    && !id.contains("--");
                if !plain {
                    self.invalid(
                        format!("{at}.id"),
                        "1 to 64 of a-z, 0-9 and `-`, not opening or closing with `-`, no `--`",
                    );
                } else if !seen.insert(id) {
                    self.invalid(format!("{at}.id"), "is listed twice");
                }
                if skill.path.trim().is_empty() {
                    self.invalid(format!("{at}.path"), "names a folder");
                }
            }
        }

        if let Some(section) = &cfg.dac_plane_provisioner {
            if !reads_sub(&cfg.auth) {
                self.invalid(
                    "dacPlaneProvisioner",
                    "needs auth.mode jwt with auth.jwt.userClaim: sub (ADR 0108)",
                );
            }
            if cfg.provisioner.is_some() && section.owners.is_empty() {
                self.invalid(
                    "dacPlaneProvisioner.owners",
                    "list the dac-plane owners when the platform provisioner is also configured",
                );
            }
        }

        // userToolServers
        if let Some(section) = &cfg.user_tool_servers {
            self.user_tool_servers(cfg, section);
        }

        // threadTools
        let tools = &cfg.thread_tools;
        match (&tools.url, &tools.secret) {
            (Some(_), Some(_)) => {}
            (None, None) if mounts(Surface::ThreadTools) => {
                for key in ["url", "secret"] {
                    self.invalid(
                        format!("threadTools.{key}"),
                        "required when server.surfaces mounts thread-tools (in every role)",
                    );
                }
            }
            (None, None) => {}
            (Some(_), None) => self.invalid(
                "threadTools.secret",
                "required with threadTools.url: set both or neither",
            ),
            (None, Some(_)) => self.invalid(
                "threadTools.url",
                "required with threadTools.secret: set both or neither",
            ),
        }
        if tools.previous_secret.is_some() && tools.secret.is_none() {
            self.invalid(
                "threadTools.previousSecret",
                "needs threadTools.secret: the previous key only verifies",
            );
        }
        if let Some(url) = &tools.url
            && !is_base_url(url)
        {
            self.invalid(
                "threadTools.url",
                "expected an http:// or https:// URL with a host, without credentials, query or fragment",
            );
        }
        self.hosts("threadTools.allowedHosts", tools.allowed_hosts.as_deref());
        if let Some(person) = &cfg.person {
            self.person(cfg, person);
        }
        if let Some(links) = &cfg.links {
            self.links(cfg, links);
        }
        if let Some(push) = &cfg.push {
            self.push(cfg, push);
        }
        if let Some(erase) = cfg.account.as_ref().and_then(|a| a.erase.as_ref()) {
            self.account_erase(erase);
        }
        if let Some(signup) = &cfg.signup {
            self.signup(cfg, signup);
        }
        if let Some(limits) = &cfg.limits {
            self.limits(cfg, limits);
        }

        // sharing (ADR 0040): a key that does nothing is an error, as ADR 0034 asks
        let sharing = &cfg.sharing;
        if sharing.mode != SharingMode::Disabled && sharing.secret.is_none() {
            self.invalid(
                "sharing.secret",
                "required unless sharing.mode is disabled (a link is made with it)",
            );
        }
        if sharing.previous_secret.is_some() && sharing.secret.is_none() {
            self.invalid(
                "sharing.previousSecret",
                "needs sharing.secret: the previous secret only verifies",
            );
        }
        if sharing.mode != SharingMode::Public {
            for (present, key) in [
                (sharing.public.is_some(), "sharing.public"),
                (sharing.rate_limit.is_some(), "sharing.rateLimit"),
            ] {
                if present {
                    self.invalid(
                        key,
                        "only with sharing.mode public: it would silently do nothing",
                    );
                }
            }
        }
        if let Some(limit) = &sharing.rate_limit {
            self.sharing_rate_limit(limit);
        }

        // mcp
        if mounts(Surface::Mcp) && serves && cfg.mcp.allowed_hosts.is_none() {
            self.invalid(
                "mcp.allowedHosts",
                "required when server.surfaces mounts mcp",
            );
        }
        self.hosts("mcp.allowedHosts", cfg.mcp.allowed_hosts.as_deref());
        for (i, origin) in cfg.mcp.allowed_origins.iter().enumerate() {
            if !is_allowed_origin(origin) {
                self.invalid(
                    format!("mcp.allowedOrigins[{i}]"),
                    "not an origin: write https://host or https://host:port, with no path",
                );
            }
        }

        // webhooks
        if mounts(Surface::WebhookGeneric) && serves && cfg.webhooks.generic.is_none() {
            self.invalid(
                "webhooks.generic",
                "required when server.surfaces mounts webhook-generic",
            );
        }
        if mounts(Surface::WebhookGithub) && serves && cfg.webhooks.github.is_none() {
            self.invalid(
                "webhooks.github",
                "required when server.surfaces mounts webhook-github",
            );
        }

        if mounts(Surface::WebhookGithubApps) && serves {
            match &cfg.webhooks.github_apps {
                None => self.invalid(
                    "webhooks.githubApps",
                    "required when server.surfaces mounts webhook-github-apps",
                ),
                Some(section) => self.github_apps(cfg, section),
            }
        }

        // retention.inboxDays (ADR 0094, decision 5): an age shorter than the redelivery window of an
        // enabled sender would turn a late redelivery into a new message, so it is a startup error
        if let RetentionAge::Days(days) = cfg.retention.inbox_days
            && days < INBOX_REDELIVERY_FLOOR_DAYS
        {
            let senders: Vec<&str> = [
                Surface::WebhookGithub,
                Surface::WebhookGithubApps,
                Surface::WebhookGeneric,
            ]
            .into_iter()
            .filter(|s| mounts(*s))
            .map(Surface::as_str)
            .collect();
            if !senders.is_empty() {
                self.invalid(
                    "retention.inboxDays",
                    format!(
                        "below the redelivery window of {} ({INBOX_REDELIVERY_FLOOR_DAYS} days): a late \
                         redelivery would look new; raise it or write forever",
                        senders.join(", ")
                    ),
                );
            }
        }

        // retention.orphanFilesDays: a presigned upload URL can live seven days, and the object it
        // writes is named by no artifact until the run says so, so a younger age would remove a
        // file still on its way in
        if let RetentionAge::Days(days) = cfg.retention.orphan_files_days
            && days < ORPHAN_FILES_FLOOR_DAYS
        {
            self.invalid(
                "retention.orphanFilesDays",
                format!(
                    "below {ORPHAN_FILES_FLOOR_DAYS} days, the life of a presigned upload URL: an \
                     upload still in flight would be removed; raise it or write forever"
                ),
            );
        }

        // retention.files (ADR 0094, decision 2): the lifecycle rule is the bucket's, so only the S3
        // store has one to read; a directory or no store would never start
        if cfg.retention.files == RetentionFiles::Bucket
            && !cfg
                .artifacts
                .as_ref()
                .is_some_and(|a| a.store == ArtifactStoreKind::S3)
        {
            self.invalid(
                "retention.files",
                "bucket needs artifacts.store: s3, a bucket with a lifecycle rule; \
                 use orchestrator for a directory or no store",
            );
        }

        self.tool_servers(&cfg.tool_servers);
        self.stamped_tool_servers(cfg);
        self.per_agent_tool_servers(cfg);
        self.project_documents(cfg);
        self.auth(cfg);
    }

    /// `server.internal` (ADR 0084 decision 5): the run routes' own address, and the agent ids the
    /// tokens are keyed by. The tokens themselves are resolved with the secrets.
    fn internal(&mut self, cfg: &Config) {
        let Some(internal) = &cfg.server.internal else {
            return;
        };
        match internal.listen.parse::<SocketAddr>() {
            Err(_) => self.invalid(
                "server.internal.listen",
                "not a socket address like 0.0.0.0:8081",
            ),
            Ok(addr) => {
                // Port 0 asks the operating system for a port, and two such requests never collide.
                if addr.port() != 0
                    && let Ok(listen) = cfg.server.listen.parse::<SocketAddr>()
                    && listen == addr
                {
                    self.invalid(
                        "server.internal.listen",
                        "is server.listen: one process cannot serve two listeners on one address",
                    );
                }
            }
        }
        // ADR 0108: the meter is answered the person's `sub`, and only a deployment that reads `sub`
        // has one. An e-mail is not an account id (the platform's alphabet has no `@`), so a meter
        // token with any other claim could only ever be refused at the route: it is refused here.
        if internal.meter.is_some() && !reads_sub(&cfg.auth) {
            self.invalid(
                "server.internal.meter",
                "needs auth.mode jwt with auth.jwt.userClaim: sub: the meter is answered the \
                 identity provider's sub, never an e-mail address (ADR 0108). The owner key moves \
                 to the sub with the owner-key migration (ANR-1524): run `orchestrator owners \
                 report` first (ANR-1523)",
            );
        }
        if internal.eraser.is_some() {
            // The service names an account by its `sub`. Under any other claim nobody has that key, so every erase
            // would find nothing and answer that it is done.
            if !reads_sub(&cfg.auth) {
                self.invalid(
                    "server.internal.eraser",
                    "needs people known by the identity provider's sub (auth.jwt.userClaim: sub, and no mode that \
                     reads the identity header): the service names an account by its sub",
                );
            }
            if cfg.account.as_ref().is_none_or(|a| a.erase.is_none()) {
                self.invalid(
                    "server.internal.eraser",
                    "needs account.erase: without it no account is ever erased",
                );
            }
        }
        if internal.blocker.is_some() {
            // As for the eraser: under any other claim a block would be kept under a key nobody has.
            if !reads_sub(&cfg.auth) {
                self.invalid(
                    "server.internal.blocker",
                    "needs people known by the identity provider's sub (auth.jwt.userClaim: sub, and no mode that \
                     reads the identity header): the service names a person by their sub",
                );
            }
            if cfg.kill_switch.is_none() {
                self.invalid(
                    "server.internal.blocker",
                    "needs killSwitch: without it no block stops anybody",
                );
            }
        }
        if internal.project_reader.is_some() {
            if !reads_sub(&cfg.auth) {
                self.invalid(
                    "server.internal.projectReader",
                    "needs people known by the identity provider's sub (auth.jwt.userClaim: sub, and no mode that \
                     reads the identity header): the service names a person by their sub",
                );
            }
            if cfg.projects.is_none() {
                self.invalid(
                    "server.internal.projectReader",
                    "needs projects: without it there is no project to ask about",
                );
            }
        }
        for agent in internal.agents.keys() {
            if !is_agent_id(agent) {
                self.invalid(
                    format!("server.internal.agents.{}", crate::tree::display_key(agent)),
                    "not an agent id: lower-case letters, digits and -, at most 63, starting with \
                     a letter or a digit",
                );
            }
        }
    }

    /// `leaf` (ADR 0126): the settings of the source that is named, and none of another source's. A setting that
    /// belongs to another source is never ignored.
    fn leaf(&mut self, cfg: &Config) {
        let leaf = &cfg.leaf;
        let set = |v: &Option<String>| v.as_deref().is_some_and(|v| !v.trim().is_empty());
        let source = leaf.source.as_str();
        // `(key, set)` for every key of the section, and which sources take it.
        let keys = [
            ("issuerUrl", set(&leaf.issuer_url), LeafSourceKind::Issuer),
            (
                "issuerAudience",
                set(&leaf.issuer_audience),
                LeafSourceKind::Issuer,
            ),
            ("tokenPath", set(&leaf.token_path), LeafSourceKind::Issuer),
            ("chainFile", set(&leaf.chain_file), LeafSourceKind::Files),
            ("keyFile", set(&leaf.key_file), LeafSourceKind::Files),
        ];
        for (key, is_set, takes) in keys {
            if takes == leaf.source {
                // issuerAudience and tokenPath have defaults; the others are required with their source
                if !is_set && !matches!(key, "issuerAudience" | "tokenPath") {
                    self.invalid(
                        format!("leaf.{key}"),
                        format!("required with leaf.source {source}"),
                    );
                }
            } else if is_set {
                self.invalid(
                    format!("leaf.{key}"),
                    format!("does not fit leaf.source {source}: remove it or change the source"),
                );
            }
        }
        if let Some(url) = leaf.issuer_url.as_deref().filter(|u| !u.trim().is_empty()) {
            let ok = Url::parse(url.trim()).is_ok_and(|parsed| {
                matches!(parsed.scheme(), "http" | "https")
                    && parsed.host_str().is_some()
                    && parsed.username().is_empty()
                    && parsed.password().is_none()
                    && parsed.query().is_none()
                    && parsed.fragment().is_none()
            });
            if !ok {
                self.invalid(
                    "leaf.issuerUrl",
                    "not an absolute http or https URL with a host, and no user name, password, query or fragment",
                );
            }
        }
    }

    /// `server.agentListener` (ADR 0122): its own address, the one surface it serves, and the modes
    /// that cannot do without it. `agents_call` is whether a surface the agents call is mounted: the
    /// thread tools or the model relay.
    fn agent_listener(&mut self, cfg: &Config, agents_call: bool) {
        let Some(section) = &cfg.server.agent_listener else {
            // The agents call the thread tools. On the listener that reads the edge's stamp, any of
            // them could write one and be any person: they get a listener of their own.
            if cfg.auth.mode.reads_edge() && agents_call {
                self.invalid(
                    "server.agentListener",
                    format!(
                        "required when auth.mode is {} and server.surfaces mounts thread-tools or modelRelay is set: \
                         the agents call them, and on the listener that reads the \
                         edge's stamp any of them could write one (ADR 0122)",
                        cfg.auth.mode.as_str()
                    ),
                );
            }
            return;
        };
        if !agents_call {
            self.invalid(
                "server.agentListener",
                "only with the thread-tools surface in server.surfaces, or modelRelay: it serves nothing else, \
                 so it would silently do nothing",
            );
        }
        if let Some(tls) = &section.tls {
            for (key, path) in [("certFile", &tls.cert_file), ("keyFile", &tls.key_file)] {
                if path.trim().is_empty() {
                    self.invalid(
                        format!("server.agentListener.tls.{key}"),
                        "an empty path: name the PEM file the listener reads at start",
                    );
                }
            }
        }
        if let Some(verify) = &section.verify {
            self.agent_verify(verify);
        }
        let Ok(addr) = section.listen.parse::<SocketAddr>() else {
            self.invalid(
                "server.agentListener.listen",
                "not a socket address like 0.0.0.0:8082",
            );
            return;
        };
        // Port 0 asks the operating system for a port, and two such requests never collide.
        if addr.port() == 0 {
            return;
        }
        if cfg.server.listen.parse::<SocketAddr>().ok() == Some(addr) {
            self.invalid(
                "server.agentListener.listen",
                "is server.listen: one process cannot serve two listeners on one address",
            );
        }
        if cfg
            .server
            .internal
            .as_ref()
            .and_then(|internal| internal.listen.parse::<SocketAddr>().ok())
            == Some(addr)
        {
            self.invalid(
                "server.agentListener.listen",
                "is server.internal.listen: one process cannot serve two listeners on one address",
            );
        }
    }

    /// `server.agentListener.verify` (ADR 0126, decision 3): the seal keys, the audience, the prefixes and the CA file. The Redis URL is
    /// read, and checked as a `redis` or `rediss` URL, by the secrets pass.
    fn agent_verify(&mut self, verify: &ServerAgentVerify) {
        let keys = &verify.idp_keys;
        if keys.is_empty() || keys.len() > 4 {
            self.invalid(
                "server.agentListener.verify.idpKeys",
                "1 to 4 keys: the identity provider's seal key, and its old one while it rotates",
            );
        }
        for (i, key) in keys.iter().enumerate() {
            // 32 bytes in base64url without padding are 43 characters.
            let fits = key.len() == 43
                && key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            if !fits {
                self.invalid(
                    format!("server.agentListener.verify.idpKeys[{i}]"),
                    "an Ed25519 public key is 32 bytes in base64url without padding (43 characters)",
                );
            }
        }
        if verify.audience.trim().is_empty() {
            self.invalid(
                "server.agentListener.verify.audience",
                "empty: name the audience the agents sign for, the listener's origin as they are told it",
            );
        }
        for (key, prefix) in [
            ("recordsPrefix", &verify.records_prefix),
            ("replayPrefix", &verify.replay_prefix),
        ] {
            if prefix.trim().is_empty() || prefix.contains(char::is_whitespace) {
                self.invalid(
                    format!("server.agentListener.verify.{key}"),
                    "a key prefix with no space, like `edge:`",
                );
            }
        }
        if verify
            .redis
            .ca_file
            .as_deref()
            .is_some_and(|p| p.trim().is_empty())
        {
            self.invalid(
                "server.agentListener.verify.redis.caFile",
                "an empty path: name the PEM file or leave the key out",
            );
        }
    }

    /// `toolServers[].signing` (ADR 0080): no bearer beside it, a header of its own that no `headers` entry takes, an audience
    /// the contract can carry. The lifetime's bounds are a shape error (`range`), checked before this runs.
    fn tool_server_signing(&mut self, at: &str, server: &ToolServer, signing: &ToolServerSigning) {
        let here = format!("{at}.signing");
        if server.bearer.is_some() {
            self.invalid(
                &here,
                "a server that takes signed requests takes no bearer: signing replaces it",
            );
        }
        if server
            .headers
            .keys()
            .any(|name| name.eq_ignore_ascii_case("tool-request-claims"))
        {
            self.invalid(
                format!("{at}.headers"),
                "Tool-Request-Claims is the header the signed requests carry, set by signing",
            );
        }
        let audience = signing.audience.as_str();
        if audience.is_empty() || audience.len() > 256 || audience.chars().any(char::is_control) {
            self.invalid(
                format!("{here}.audience"),
                "an audience is 1 to 256 bytes of one line: the name the tool server calls itself",
            );
        }
        if !(1..=crate::types::MAX_TOOL_SIGNING_TTL_SECS).contains(&signing.ttl_secs) {
            self.invalid(
                format!("{here}.ttlSecs"),
                "a signed request lives 1 to 60 seconds",
            );
        }
    }

    /// `toolServers[].personStamp`: the stamp is the one identity a request carries, it is of a person the edge
    /// knows.
    fn stamped_tool_servers(&mut self, cfg: &Config) {
        for (i, server) in cfg.tool_servers.iter().enumerate() {
            if !server.person_stamp {
                continue;
            }
            let at = format!("toolServers[{i}]");
            let here = format!("{at}.personStamp");
            if server.bearer.is_some() || server.signing.is_some() {
                self.invalid(
                    &here,
                    "a server that takes the person's stamp takes no bearer and no signing beside it",
                );
            }
            if !matches!(cfg.auth.mode, AuthMode::Edge | AuthMode::JwtOrEdge) {
                self.invalid(
                    &here,
                    "needs auth.mode edge or jwt_or_edge: the stamp names a person as the edge does",
                );
            }
            if server.headers.keys().any(|name| {
                let name = name.to_ascii_lowercase();
                name == "x-account-id"
                    || ["x-edge-", "x-auth-", "x-user-"]
                        .iter()
                        .any(|prefix| name.starts_with(prefix))
            }) {
                self.invalid(
                    format!("{at}.headers"),
                    "x-account-id, x-edge-*, x-auth-* and x-user-* say who is calling: personStamp sets them",
                );
            }
        }
    }

    /// A server with one address per cloud agent (`personStamp`, `signing.perAgent`) belongs to the cloud agents that
    /// name it and to nobody's thread.
    fn per_agent_tool_servers(&mut self, cfg: &Config) {
        for (i, server) in cfg.tool_servers.iter().enumerate() {
            if !server.per_agent() {
                continue;
            }
            let here = if server.person_stamp {
                format!("toolServers[{i}].personStamp")
            } else {
                format!("toolServers[{i}].signing.perAgent")
            };
            if server.agents.is_some() || server.default_for.is_some() {
                self.invalid(
                    &here,
                    "takes no agents and no defaultFor: the cloud agents that name the server have it",
                );
            }
            if !cfg
                .cloud_agents
                .as_ref()
                .is_some_and(|section| section.tool_servers.contains(&server.id))
                && project_documents_of(cfg).is_none_or(|documents| documents.server != server.id)
            {
                self.invalid(
                    &here,
                    "the server is not in cloudAgents.toolServers, so no agent could name it",
                );
            }
        }
    }

    /// `projects.documents`: a server that is told the person and the project, and where it erases one.
    fn project_documents(&mut self, cfg: &Config) {
        let Some(documents) = project_documents_of(cfg) else {
            return;
        };
        if !cfg
            .tool_servers
            .iter()
            .any(|server| server.id == documents.server && server.person_stamp)
        {
            self.invalid(
                "projects.documents.server",
                "is not the id of a server in toolServers with personStamp: it must know who asks",
            );
        }
        if !is_plain_http_url(&documents.erase_url)
            || Url::parse(&documents.erase_url)
                .is_ok_and(|u| u.query().is_some() || u.fragment().is_some())
        {
            self.invalid(
                "projects.documents.eraseUrl",
                "expected an absolute http:// or https:// URL with a host and no user name, password, query or fragment",
            );
        }
    }

    /// `toolServers` (ADR 0024): ids that tell the servers apart and make `<id>__<tool>` unambiguous,
    /// a URL with no credential in it, an icon that is a small `data:` image, header names the
    /// client can send, tool and agent lists that name something.
    fn tool_servers(&mut self, servers: &[ToolServer]) {
        let mut ids: Vec<&str> = Vec::new();
        for (i, server) in servers.iter().enumerate() {
            let at = format!("toolServers[{i}]");
            if !is_server_id(&server.id) {
                self.invalid(
                    format!("{at}.id"),
                    "an id is a to z, 0 to 9 and -, starting with a letter or a digit, 1 to 31 \
                     characters",
                );
            } else if ids.contains(&server.id.as_str()) {
                self.invalid(format!("{at}.id"), "another server has this id");
            }
            ids.push(&server.id);
            if server.name.trim().is_empty()
                || server.name.chars().count() > 80
                || server.name.chars().any(char::is_control)
            {
                self.invalid(
                    format!("{at}.name"),
                    "a name is 1 to 80 characters of one line, and not blank",
                );
            }
            if let Some(description) = &server.description
                && (description.chars().count() > 500 || description.chars().any(char::is_control))
            {
                self.invalid(
                    format!("{at}.description"),
                    "a description is at most 500 characters of one line",
                );
            }
            if !is_plain_http_url(&server.url)
                || Url::parse(&server.url)
                    .is_ok_and(|u| u.query().is_some() || u.fragment().is_some())
            {
                self.invalid(
                    format!("{at}.url"),
                    "expected an absolute http:// or https:// URL with a host and no user name, \
                     password, query or fragment: a credential goes in bearer or headers",
                );
            }
            if let Some(icon) = &server.icon
                && !is_icon(icon)
            {
                self.invalid(
                    format!("{at}.icon"),
                    format!(
                        "an icon is a data: URI, data:image/svg+xml;base64,... (or image/png, \
                         image/webp), at most {MAX_ICON_BYTES} bytes: an icon at a URL is never \
                         fetched"
                    ),
                );
            }
            if server.bearer.is_some()
                && server
                    .headers
                    .keys()
                    .any(|h| h.eq_ignore_ascii_case("authorization"))
            {
                self.invalid(
                    format!("{at}.headers"),
                    "Authorization is set by bearer, once",
                );
            }
            if let Some(signing) = &server.signing {
                self.tool_server_signing(&at, server, signing);
            }
            let mut names: Vec<String> = Vec::new();
            for name in server.headers.keys() {
                let header = format!("{at}.headers.{}", crate::tree::display_key(name));
                let lower = name.to_ascii_lowercase();
                if !is_header_name(name) {
                    self.invalid(&header, "not a header name: letters, digits and - only");
                } else if RESERVED_HEADERS.contains(&lower.as_str()) {
                    self.invalid(
                        &header,
                        if lower == "authorization" {
                            "Authorization is set by bearer".to_owned()
                        } else {
                            "this header is the orchestrator's own to set".to_owned()
                        },
                    );
                } else if names.contains(&lower) {
                    self.invalid(
                        &header,
                        "the same header is named twice (names do not differ by case)",
                    );
                }
                names.push(lower);
            }
            // (an empty list is a shape error: `minItems`)
            if let Some(tools) = &server.tools {
                for (j, tool) in tools.iter().enumerate() {
                    let tool_at = format!("{at}.tools[{j}]");
                    if !is_tool_name(tool) || server.id.len() + 2 + tool.len() > 64 {
                        self.invalid(
                            &tool_at,
                            "a tool the relay can expose: a to z, A to Z, 0 to 9, _ and -, not \
                             starting with _, and <id>__<tool> at most 64 characters",
                        );
                    } else if tools[..j].contains(tool) {
                        self.invalid(&tool_at, "a tool is listed more than once");
                    }
                }
            }
            if let Some(agents) = &server.agents {
                for (j, agent) in agents.iter().enumerate() {
                    let agent_at = format!("{at}.agents[{j}]");
                    if agent.trim().is_empty() || agent.trim() != agent {
                        self.invalid(
                            &agent_at,
                            "an agent id is not empty and has no space around it",
                        );
                    } else if agents[..j].contains(agent) {
                        self.invalid(&agent_at, "an agent is listed more than once");
                    }
                }
            }
            // (an empty list is a shape error: `minItems`)
            if let Some(defaults) = &server.default_for {
                for (j, agent) in defaults.iter().enumerate() {
                    let agent_at = format!("{at}.defaultFor[{j}]");
                    if agent.as_str() == EVERY_AGENT {
                        // `*` is every agent `agents` allows: it needs no id of the list, and it
                        // cannot be beside one (the list would say the same thing twice, or
                        // seem to exclude something)
                        if defaults.len() > 1 {
                            self.invalid(
                                &agent_at,
                                "`*` means every agent and stands alone: remove it or the ids \
                                 beside it",
                            );
                        }
                    } else if agent.trim().is_empty() || agent.trim() != agent {
                        self.invalid(
                            &agent_at,
                            "an agent id is not empty and has no space around it",
                        );
                    } else if defaults[..j].contains(agent) {
                        self.invalid(&agent_at, "an agent is listed more than once");
                    } else if server
                        .agents
                        .as_ref()
                        .is_some_and(|agents| !agents.contains(agent))
                    {
                        self.invalid(
                            &agent_at,
                            "an agent the server's `agents` does not name: the server could never \
                             be attached for it",
                        );
                    }
                }
            }
        }
    }

    /// The modes that read the edge's stamp (ADR 0119): what the stamp may give and how a person is
    /// named. Who may send a stamp is the network's to say (ADR 0122): `auth.edge.trustedPeers` is
    /// gone, and the agents call `server.agentListener` (checked with the server's keys).
    fn edge(&mut self, auth: &Auth) {
        if auth.mode.reads_edge() {
            // The edge stamps no role yet, so every person it verifies has the default role and
            // nothing more (fail closed): that role never holds `admin`. When the edge stamps
            // `x-edge-roles`, the stamped roles replace it.
            if let Some(Some(name)) = &auth.default_role {
                let admin = match &auth.roles {
                    None => name == "admin",
                    Some(roles) => roles
                        .get(name)
                        .is_some_and(|role| role.permissions.contains(&AuthPermission::Admin)),
                };
                if admin {
                    self.invalid(
                            "auth.defaultRole",
                            "must not hold admin with an edge mode: the edge does not stamp roles yet, \
                             so this role is every verified person's, and admin is never given by default",
                        );
                }
            }
            // Both ways in name the person by the provider's `sub`: a token whose user is the
            // e-mail would make the same person two owners.
            if auth.mode == AuthMode::JwtOrEdge
                && auth
                    .jwt
                    .as_ref()
                    .is_some_and(|jwt| jwt.user_claim.trim() != "sub")
            {
                self.invalid(
                    "auth.jwt.userClaim",
                    "must be sub with auth.mode jwt_or_edge: the edge names a person by the \
                         provider's sub, and a token that named them by another claim would make \
                         one person two owners",
                );
            }
        }
    }

    /// `auth` (ADR 0033): the mode has what it needs, nothing is set that the mode ignores, and
    /// a production process does not trust the identity header.
    fn auth(&mut self, cfg: &Config) {
        let auth = &cfg.auth;
        if let Some(user) = &auth.dev_user {
            if !user.contains('@') {
                self.invalid("auth.devUser", "expected an e-mail address");
            }
            if auth.mode != AuthMode::ProxyHeader {
                self.invalid(
                    "auth.devUser",
                    "only with auth.mode proxy_header: a development identity beside token validation would let anyone in",
                );
            }
        }
        if cfg.server.environment == Environment::Production && auth.mode == AuthMode::ProxyHeader {
            self.invalid(
                "auth.mode",
                "proxy_header is for a single user on a local machine and is refused when \
                 server.environment is production: use jwt (or jwt_or_proxy_header for the \
                 one release of migration)",
            );
        }
        // `internal` authenticates nobody: the loopback listener is the only unauthenticated one
        // this process may serve, and a production process never serves one (ADR 0099 decision 6).
        if auth.mode.is_unauthenticated() {
            if cfg.server.environment == Environment::Production {
                self.invalid(
                    "auth.mode",
                    "internal authenticates nobody: it is refused when server.environment is \
                     production. Use jwt (or proxy_header behind a proxy that strips the header)",
                );
            }
            // A bad address is the shape pass's error; here it is only the address that counts.
            if let Ok(addr) = cfg.server.listen.parse::<SocketAddr>()
                && !addr.ip().is_loopback()
            {
                self.invalid(
                    "auth.mode",
                    format!(
                        "internal has no authenticator, so the listener must be a loopback \
                         address; server.listen (LISTEN_ADDR) is {addr}, which is not loopback. \
                         Bind 127.0.0.1 or [::1], or configure an authenticator (auth.mode jwt)"
                    ),
                );
            }
            // The broker's run routes are a listener of the same process (ADR 0084 decision 5),
            // and theirs defaults to the wildcard: in a mode whose premise is "the loopback
            // only", a port a network reaches is the same mistake as a wildcard `server.listen`.
            if let Some(internal) = &cfg.server.internal
                && let Ok(addr) = internal.listen.parse::<SocketAddr>()
                && !addr.ip().is_loopback()
            {
                self.invalid(
                    "server.internal.listen",
                    format!(
                        "internal has no authenticator, so every listener of this process must \
                         be a loopback address; server.internal.listen is {addr}, which is not \
                         loopback. Bind 127.0.0.1 or [::1], or leave the section out"
                    ),
                );
            }
            // The agents' listener defaults to the wildcard too (ADR 0122).
            if let Some(agents) = &cfg.server.agent_listener
                && let Ok(addr) = agents.listen.parse::<SocketAddr>()
                && !addr.ip().is_loopback()
            {
                self.invalid(
                    "server.agentListener.listen",
                    format!(
                        "internal has no authenticator, so every listener of this process must \
                         be a loopback address; server.agentListener.listen is {addr}, which is \
                         not loopback. Bind 127.0.0.1 or [::1], or leave the section out"
                    ),
                );
            }
        }
        self.roles(cfg, auth);
        self.signing_clients(auth);
        self.public_origin(cfg);
        self.edge(auth);
        match (&auth.jwt, auth.mode.reads_tokens()) {
            (None, true) => self.invalid(
                "auth.jwt",
                format!("required when auth.mode is {}", auth.mode.as_str()),
            ),
            (Some(_), false) => self.invalid(
                "auth.jwt",
                "only with auth.mode jwt, jwt_or_proxy_header or jwt_or_edge: it would silently do nothing",
            ),
            (None, false) => {}
            (Some(jwt), true) => {
                if !is_base_url(&jwt.issuer) {
                    self.invalid(
                        "auth.jwt.issuer",
                        "expected an http:// or https:// URL with a host, without credentials, \
                         query or fragment, like https://idp.example/realms/main",
                    );
                }
                for (i, audience) in jwt.audiences.iter().enumerate() {
                    if audience.trim().is_empty() {
                        self.invalid(
                            format!("auth.jwt.audiences[{i}]"),
                            "an audience is not empty",
                        );
                    }
                }
                if jwt.audiences.is_empty() {
                    self.invalid("auth.jwt.audiences", "at least one audience is needed");
                }
                if let Some(url) = &jwt.jwks_url
                    && !is_plain_http_url(url)
                {
                    self.invalid(
                        "auth.jwt.jwksUrl",
                        "expected an absolute http:// or https:// URL with a host and no user name \
                         or password",
                    );
                }
                // In production the keys that decide who is calling come over TLS only: anyone on
                // the path to a plain-http issuer could serve their own keys.
                if cfg.server.environment == Environment::Production {
                    let plain = |url: &str| url.trim().to_ascii_lowercase().starts_with("http://");
                    if plain(&jwt.issuer) {
                        self.invalid(
                            "auth.jwt.issuer",
                            "an https:// URL when server.environment is production: the issuer's \
                             keys decide who is calling",
                        );
                    }
                    // A cluster-local name (`<service>.<namespace>.svc`, `.svc.cluster.local`) is the
                    // in-cluster address of an issuer whose public name is `auth.jwt.issuer`: the keys
                    // never leave the cluster network, and `iss` is still compared with the public issuer.
                    if jwt
                        .jwks_url
                        .as_deref()
                        .is_some_and(|u| plain(u) && !is_cluster_local_url(u))
                    {
                        self.invalid(
                            "auth.jwt.jwksUrl",
                            "an https:// URL when server.environment is production, or an http:// URL \
                             to a cluster-local name (`<service>.<namespace>.svc`): the issuer's keys \
                             decide who is calling",
                        );
                    }
                }
                if jwt.user_claim.trim().is_empty() {
                    self.invalid("auth.jwt.userClaim", "a claim name is not empty");
                }
                if jwt
                    .roles_claim
                    .as_deref()
                    .is_some_and(|c| c.trim().is_empty())
                {
                    self.invalid("auth.jwt.rolesClaim", "a claim name is not empty");
                }
            }
        }
        self.dpop(cfg);
        self.follow_roles(cfg);
        self.browser(cfg);
    }

    /// `server.cors` (ADR 0047): an allow-list of exact origins, at least one, never a wildcard.
    /// `usage.prices` (ADR 0065): the currency has the shape of an ISO 4217 code, every price is
    /// a decimal string read exactly, a model is named once, and a label is one the ledger can
    /// hold. The messages are written here and quote nothing of the file.
    fn usage(&mut self, usage: &crate::types::Usage) {
        let Some(prices) = &usage.prices else {
            return;
        };
        if !is_currency(&prices.currency) {
            self.invalid(
                "usage.prices.currency",
                "expected exactly three upper-case ASCII letters, like EUR",
            );
        }
        for (i, entry) in prices.models.iter().enumerate() {
            let at = format!("usage.prices.models[{i}]");
            if let Some(provider) = &entry.provider
                && !is_usage_label(provider)
            {
                self.invalid(format!("{at}.provider"), USAGE_LABEL_EXPECTED);
            }
            if !is_usage_label(&entry.model) {
                self.invalid(format!("{at}.model"), USAGE_LABEL_EXPECTED);
            }
            for (key, text) in [
                ("input", &entry.input),
                ("cachedInput", &entry.cached_input),
                ("output", &entry.output),
            ] {
                self.price(format!("{at}.{key}"), text);
            }
            if let Some(earlier) = prices.models[..i]
                .iter()
                .position(|e| e.provider == entry.provider && e.model == entry.model)
            {
                self.invalid(
                    &at,
                    format!(
                        "prices the same provider and model as usage.prices.models[{earlier}]: a model has one price"
                    ),
                );
            }
        }
        if let Some(sandbox) = &prices.sandbox {
            self.price(
                "usage.prices.sandbox.cpuCoreHour".to_owned(),
                &sandbox.cpu_core_hour,
            );
            self.price("usage.prices.sandbox.gibHour".to_owned(), &sandbox.gib_hour);
        }
    }

    fn price(&mut self, path: String, text: &str) {
        if let Err(e) = crate::price::parse_price(text) {
            self.invalid(path, e.to_string());
        }
    }

    /// `server.minClientVersion`: one to four dotted decimal numbers of at most nine digits.
    fn min_client_version(&mut self, cfg: &Config) {
        let Some(version) = &cfg.server.min_client_version else {
            return;
        };
        let parts: Vec<&str> = version.split('.').collect();
        let ok = parts.len() <= 4
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.len() <= 9 && p.bytes().all(|b| b.is_ascii_digit()));
        if !ok {
            self.invalid(
                "server.minClientVersion",
                "one to four dotted decimal numbers of at most nine digits, such as `1.4.0`, or leave it out",
            );
        }
    }

    /// `server.basePath`: a path the router can nest every route under, and nothing it would read
    /// two ways. An error names the key, never the value.
    fn base_path(&mut self, cfg: &Config) {
        let Some(path) = &cfg.server.base_path else {
            return;
        };
        if !is_base_path(path) {
            self.invalid(
                "server.basePath",
                "expected / or a path like /chat or /agentic/v1: it starts with /, has no trailing \
                 slash, at most 256 bytes, and each segment is one or more letters, digits, -, ., _ \
                 or ~ but not . or .. (no //, query, fragment, percent sign or space)",
            );
        }
    }

    fn cors(&mut self, cfg: &Config) {
        let Some(cors) = &cfg.server.cors else {
            return;
        };
        if cors.allowed_origins.is_empty() {
            self.invalid(
                "server.cors.allowedOrigins",
                "at least one origin, or leave server.cors out: an empty list allows nobody",
            );
        }
        let production = cfg.server.environment == Environment::Production;
        for (i, origin) in cors.allowed_origins.iter().enumerate() {
            let at = format!("server.cors.allowedOrigins[{i}]");
            if !is_cors_origin(origin) {
                self.invalid(
                    at,
                    "expected one exact origin, scheme://host[:port], with no path, query, fragment, \
                     credentials or trailing slash, like tauri://localhost; never * or null; an http(s) \
                     one as a browser sends it: lower case, no default port, the host in ASCII",
                );
            } else if production && is_plain_http_origin(origin) && !is_local_origin(origin) {
                self.invalid(
                    at,
                    "an https:// (or an app's own) origin when server.environment is production: \
                     http:// only for localhost, a loopback address or a name under .localhost",
                );
            } else if cors.allowed_origins[..i].contains(origin) {
                self.invalid(at, "an origin is listed more than once");
            }
        }
    }

    /// `auth.dpop` (RFC 9449, ADR 0054): a mode that reads tokens, and public origins that are origins.
    /// The window's numbers are the schema's (`maxAgeSeconds` 1 to 600, `futureSkewSeconds` 0 to 60).
    fn dpop(&mut self, cfg: &Config) {
        let auth = &cfg.auth;
        let Some(dpop) = &auth.dpop else {
            return;
        };
        if !auth.mode.reads_tokens() {
            self.invalid(
                "auth.dpop",
                "only with auth.mode jwt, jwt_or_proxy_header or jwt_or_edge: it would silently do nothing",
            );
        }
        if dpop.public_origins.is_empty() {
            self.invalid(
                "auth.dpop.publicOrigins",
                "at least one origin is needed: a proof is for a URL, and the orchestrator cannot \
                 rebuild the public one behind its proxy",
            );
        }
        let production = cfg.server.environment == Environment::Production;
        for (i, origin) in dpop.public_origins.iter().enumerate() {
            let at = format!("auth.dpop.publicOrigins[{i}]");
            if !is_allowed_origin(origin) {
                self.invalid(
                    at,
                    "expected an http:// or https:// origin with a host, without credentials, path, \
                     query or fragment, like https://chat.example.com",
                );
            } else if production && is_plain_http_origin(origin) && !is_loopback_origin(origin) {
                self.invalid(
                    at,
                    "an https:// origin when server.environment is production (http:// only for \
                     localhost): the people's browsers call this API over TLS",
                );
            }
        }
    }

    /// `auth.followRoles` (draft ADR amendment to ADR 0083): a roles claim to read the roles from, and an age
    /// in the schema's range (`maxAgeHours` 1 to 720).
    fn follow_roles(&mut self, cfg: &Config) {
        let auth = &cfg.auth;
        let Some(follow) = &auth.follow_roles else {
            return;
        };
        if auth
            .jwt
            .as_ref()
            .and_then(|jwt| jwt.roles_claim.as_ref())
            .is_none()
        {
            self.invalid(
                "auth.followRoles",
                "needs auth.jwt.rolesClaim: without a roles claim the deployment cannot know a person's roles, \
                 and it would silently do nothing",
            );
        }
        if !(1..=720).contains(&follow.max_age_hours) {
            self.invalid("auth.followRoles.maxAgeHours", "1 to 720 hours");
        }
    }

    /// `auth.browser` (ADR 0054): the web's client of the issuer, which needs tokens and DPoP.
    fn browser(&mut self, cfg: &Config) {
        let auth = &cfg.auth;
        let Some(browser) = &auth.browser else {
            return;
        };
        if !auth.mode.reads_tokens() {
            self.invalid(
                "auth.browser",
                "only with auth.mode jwt, jwt_or_proxy_header or jwt_or_edge: the web signs in at the token issuer",
            );
        }
        if auth.dpop.is_none() {
            self.invalid(
                "auth.browser",
                "needs auth.dpop: the web's tokens are bound to its key (ADR 0054), and a bound token \
                 is refused without it",
            );
        }
        let client_id = browser.client_id.as_str();
        if client_id.is_empty()
            || client_id
                .chars()
                .any(|c| c.is_whitespace() || c.is_control())
        {
            self.invalid(
                "auth.browser.clientId",
                "expected a non-empty client id without spaces",
            );
        }
        if !is_scope(&browser.scope) {
            self.invalid(
                "auth.browser.scope",
                "expected scope tokens separated by single spaces, like \"openid email profile\" \
                 (RFC 6749 section 3.3)",
            );
        }
    }

    /// `server.publicOrigin` (ADR 0087): there, in its normal form, whenever a signing client is
    /// listed: it is the audience a person's device signs a prompt for, which the model gateway
    /// checks, and it is never read from a request. The orchestrator does not read it for the
    /// envelope. An empty value is no value (fail closed). With no signing client the key may be
    /// absent, and a value that is given is checked all the same.
    fn public_origin(&mut self, cfg: &Config) {
        const KEY: &str = "server.publicOrigin";
        let given = cfg.server.public_origin.as_deref();
        match given.filter(|origin| !origin.is_empty()) {
            None if cfg.auth.signing_clients.is_empty() => {}
            None => self.invalid(
                KEY,
                "required when auth.signingClients lists a client: it is the audience a signed \
                 prompt is made for, which is never taken from a request",
            ),
            Some(origin) if !is_normal_origin(origin) => self.invalid(
                KEY,
                "expected an origin in its normal form, like https://chat.example.com: http or \
                 https, a lower-case host (an international name as punycode), no default port, \
                 credentials, path, query, fragment or trailing slash",
            ),
            Some(origin)
                if cfg.server.environment == Environment::Production
                    && is_plain_http_origin(origin)
                    && !is_loopback_origin(origin) =>
            {
                self.invalid(
                    KEY,
                    "an https:// origin when server.environment is production (http:// only for \
                     localhost, 127.0.0.1 and [::1])",
                );
            }
            Some(_) => {}
        }
    }

    /// `auth.signingClients` (ADR 0087): client ids that can be told apart and bounded. The web's client may be one.
    /// An error names the key and the index, never the value.
    fn signing_clients(&mut self, auth: &Auth) {
        if auth.signing_clients.len() > 64 {
            self.invalid("auth.signingClients", "at most 64 clients");
        }
        let mut seen = std::collections::BTreeSet::new();
        for (i, client) in auth.signing_clients.iter().enumerate() {
            let at = format!("auth.signingClients[{i}]");
            if client.is_empty()
                || client.len() > 256
                || !client.bytes().all(|b| b.is_ascii_graphic())
            {
                self.invalid(
                    at,
                    "expected a client id: 1 to 256 printable characters, no space",
                );
            } else if !seen.insert(client.as_str()) {
                self.invalid(at, "a client is listed more than once");
            }
        }
    }

    /// `auth.roles` and `auth.defaultRole` (ADR 0033): every role can be told apart, nothing is set
    /// that its role ignores, and the default role is one of the roles.
    fn roles(&mut self, cfg: &Config, auth: &Auth) {
        use AuthPermission::{AgentInvoke, AgentRead, ArtifactRead, ThreadRead, ThreadWrite};
        let mut names: Vec<&str> = Vec::new();
        match &auth.roles {
            // The built-in roles.
            None => names.extend(["user", "admin"]),
            Some(roles) if roles.is_empty() => self.invalid(
                "auth.roles",
                "at least one role is needed (leave the key out for the built-in user and admin)",
            ),
            Some(roles) => {
                for (name, role) in roles {
                    let at = child("auth.roles", name);
                    // A role is compared exactly: a space around it is a role nobody has.
                    if name.trim().is_empty() || name.trim() != name {
                        self.invalid(&at, "a role name is not empty and has no space around it");
                    }
                    names.push(name);
                    for (i, permission) in role.permissions.iter().enumerate() {
                        if role.permissions[..i].contains(permission) {
                            self.invalid(
                                format!("{at}.permissions[{i}]"),
                                format!("{} is listed twice", permission.as_str()),
                            );
                        }
                    }
                    let holds = |wanted: &[AuthPermission]| {
                        role.permissions.iter().any(|p| wanted.contains(p))
                    };
                    if role.scope.is_some() && !holds(&[ThreadRead, ThreadWrite, ArtifactRead]) {
                        self.invalid(
                            format!("{at}.scope"),
                            "only with a role that holds thread.read, thread.write or \
                             artifact.read: it would silently do nothing",
                        );
                    }
                    if let Some(scopes) = &role.scope {
                        // ADR 0039: no role reaches another person's thread. The key stays for
                        // `version: 1` files, and what it could grant widely is refused by name.
                        let wide = match scopes {
                            AuthScopes::Both(scope) => {
                                vec![(format!("{at}.scope"), *scope)]
                            }
                            AuthScopes::Split(split) => vec![
                                (format!("{at}.scope.read"), split.read),
                                (format!("{at}.scope.write"), split.write),
                            ],
                        };
                        for (key, scope) in wide {
                            if scope == AuthScope::Any {
                                self.invalid(
                                    key,
                                    "any is refused: reading or acting on another person's \
                                     thread is not a permission (ADR 0039); share the thread \
                                     instead",
                                );
                            }
                        }
                    }
                    if role.max_tier.is_some() && !holds(&[AgentInvoke]) {
                        self.invalid(
                            format!("{at}.maxTier"),
                            "only with a role that holds agent.invoke: it would silently do nothing",
                        );
                    }
                    if role.max_network_tier.is_some() && !holds(&[AgentInvoke]) {
                        self.invalid(
                            format!("{at}.maxNetworkTier"),
                            "only with a role that holds agent.invoke: it would silently do nothing",
                        );
                    }
                    if let Some(models) = &role.models {
                        self.role_models(
                            cfg,
                            &format!("{at}.models"),
                            models,
                            holds(&[AgentInvoke]),
                        );
                    }
                    if let Some(agents) = &role.agents {
                        if !holds(&[AgentRead, AgentInvoke]) {
                            self.invalid(
                                format!("{at}.agents"),
                                "only with a role that holds agent.read or agent.invoke: it \
                                 would silently do nothing",
                            );
                        } else if agents.is_empty() {
                            self.invalid(
                                format!("{at}.agents"),
                                "at least one agent id, or \"*\" for every agent",
                            );
                        }
                        for (i, agent) in agents.iter().enumerate() {
                            if agent.trim().is_empty() {
                                self.invalid(
                                    format!("{at}.agents[{i}]"),
                                    "an agent id is not empty",
                                );
                            }
                        }
                    }
                }
            }
        }
        if let Some(Some(default)) = &auth.default_role
            && !names.contains(&default.as_str())
        {
            self.invalid(
                "auth.defaultRole",
                format!("not one of the roles ({})", names.join(", ")),
            );
        }
        // `internal` authenticates nobody, and the one user it answers has no token, so no token's
        // roles: a file that lists `auth.roles` leaves them with none, and every route but
        // `/api/me` is a 403 (ADR 0033). Naming one as the default is the only way to give them a
        // role, so it is what a file with `auth.roles` under this mode must do.
        if auth.mode.is_unauthenticated()
            && auth.roles.is_some()
            && !matches!(&auth.default_role, Some(Some(_)))
        {
            self.invalid(
                "auth.roles",
                "internal authenticates nobody: the one user, local@localhost, has no token and \
                 so no roles from one, and a file that lists auth.roles leaves them with none \
                 (every route but /api/me would be a 403). Name one of them in auth.defaultRole, \
                 or leave auth.roles out for the built-in user and admin",
            );
        }
    }

    /// The store `artifacts.store` names has its section, the other one has none, and what the
    /// section holds can be used.
    fn artifacts(&mut self, artifacts: &Artifacts) {
        let (wanted, other, other_name) = match artifacts.store {
            ArtifactStoreKind::Fs => (artifacts.fs.is_some(), artifacts.s3.is_some(), "s3"),
            ArtifactStoreKind::S3 => (artifacts.s3.is_some(), artifacts.fs.is_some(), "fs"),
        };
        let store = artifacts.store.as_str();
        self.hosts("artifacts.fetchHosts", Some(&artifacts.fetch_hosts));
        if !wanted {
            self.invalid(
                format!("artifacts.{store}"),
                format!("required when artifacts.store is {store}"),
            );
        }
        if other {
            self.invalid(
                format!("artifacts.{other_name}"),
                format!("only with artifacts.store: {other_name}; this file's store is {store}"),
            );
        }
        if let Some(fs) = &artifacts.fs
            && fs.root.trim().is_empty()
        {
            self.invalid("artifacts.fs.root", "must name a directory");
        }
        if let Some(s3) = &artifacts.s3 {
            if !is_bucket_name(&s3.bucket) {
                self.invalid(
                    "artifacts.s3.bucket",
                    "a bucket name is 3 to 63 characters: lower case letters, digits, - and ., \
                     starting and ending with a letter or a digit",
                );
            }
            if !is_slug(&s3.region) {
                self.invalid(
                    "artifacts.s3.region",
                    "a region is a slug: a to z, 0 to 9 and -, 1 to 32 characters (us-east-1)",
                );
            }
            if let Some(endpoint) = &s3.endpoint
                && !is_base_url(endpoint)
            {
                self.invalid(
                    "artifacts.s3.endpoint",
                    "expected an http:// or https:// URL with a host, without credentials, query \
                     or fragment, like https://minio.example.com:9000",
                );
            }
            if let Some(prefix) = &s3.prefix
                && !is_key_prefix(prefix)
            {
                self.invalid(
                    "artifacts.s3.prefix",
                    "a prefix is made of a to z, A to Z, 0 to 9, ., _, - and /, has no .. part and \
                     is at most 128 characters",
                );
            }
        }
    }

    /// `artifacts.s3.publicEndpoint` and `artifacts.upload` (ADR 0058): a public endpoint is an
    /// https URL (http outside production), and an upload needs everything the extension rides on.
    fn uploads(
        &mut self,
        cfg: &Config,
        artifacts: &Artifacts,
        thread_tools_mounted: bool,
        production: bool,
    ) {
        self.uploads_of_the_section(artifacts, production);
        if artifacts.upload.is_none() {
            return;
        }
        if cfg.thread_tools.url.is_none() || cfg.thread_tools.secret.is_none() {
            self.invalid(
                "artifacts.upload",
                "needs threadTools.url and threadTools.secret: the extension rides on thread-tools/v1 \
                 and its upload ids are signed with the thread-tools key",
            );
        }
        if !thread_tools_mounted {
            self.invalid(
                "artifacts.upload",
                "needs the thread-tools surface in server.surfaces: request_upload is a tool of its endpoint",
            );
        }
    }

    /// The part of [`uploads`](Self::uploads) that reads the `artifacts` section and nothing else:
    /// the public endpoint, and the limits, the store and the endpoint an upload needs.
    fn uploads_of_the_section(&mut self, artifacts: &Artifacts, production: bool) {
        let public = artifacts
            .s3
            .as_ref()
            .and_then(|s3| s3.public_endpoint.as_deref());
        if let Some(public) = public {
            if !is_base_url(public) {
                self.invalid(
                    "artifacts.s3.publicEndpoint",
                    "expected an https:// URL with a host, without credentials, query or fragment, \
                     like https://agentic-files.example.com",
                );
            } else if production && !public.trim().to_ascii_lowercase().starts_with("https://") {
                self.invalid(
                    "artifacts.s3.publicEndpoint",
                    "an https:// URL when server.environment is production: a presigned URL is a \
                     credential for its minutes and the files travel on it",
                );
            }
        }
        let Some(upload) = &artifacts.upload else {
            return;
        };
        if !(1..=MAX_UPLOAD_BYTES_LIMIT).contains(&upload.max_bytes) {
            self.invalid(
                "artifacts.upload.maxBytes",
                format!("from 1 to {MAX_UPLOAD_BYTES_LIMIT} (5 GiB, what one S3 PUT takes)"),
            );
        } else if upload.max_bytes > artifacts.max_per_job_bytes {
            self.invalid(
                "artifacts.upload.maxBytes",
                format!(
                    "more than artifacts.maxPerJobBytes ({}): a file larger than a job may keep \
                     could never be kept; raise artifacts.maxPerJobBytes or lower this",
                    artifacts.max_per_job_bytes
                ),
            );
        }
        if !(MIN_UPLOAD_TTL_SECS..=MAX_UPLOAD_TTL_SECS).contains(&upload.ttl_secs) {
            self.invalid(
                "artifacts.upload.ttlSecs",
                format!("from {MIN_UPLOAD_TTL_SECS} to {MAX_UPLOAD_TTL_SECS} seconds"),
            );
        }
        if artifacts.store != ArtifactStoreKind::S3 {
            self.invalid(
                "artifacts.upload",
                "needs artifacts.store: s3: the directory store cannot presign a URL",
            );
        } else if public.is_none() {
            self.invalid(
                "artifacts.upload",
                "needs artifacts.s3.publicEndpoint: the host of the presigned URLs, which an agent \
                 reaches the bucket at",
            );
        }
    }

    /// `artifacts.s3.downloads` and `artifacts.s3.presignTtlSecs` (ADR 0058, A1): a redirect needs the
    /// host the browser is sent to, and the lifetime of its URL is a number a signature can carry.
    fn downloads(&mut self, artifacts: &Artifacts) {
        let Some(s3) = &artifacts.s3 else {
            return;
        };
        if !(MIN_PRESIGN_TTL_SECS..=MAX_PRESIGN_TTL_SECS).contains(&s3.presign_ttl_secs) {
            self.invalid(
                "artifacts.s3.presignTtlSecs",
                format!("from {MIN_PRESIGN_TTL_SECS} to {MAX_PRESIGN_TTL_SECS} seconds"),
            );
        }
        if s3.downloads == ArtifactDownloads::Redirect && s3.public_endpoint.is_none() {
            self.invalid(
                "artifacts.s3.downloads",
                "redirect needs artifacts.s3.publicEndpoint: the host the browser is sent to",
            );
        }
    }

    fn hosts(&mut self, path: &str, hosts: Option<&[String]>) {
        for (i, host) in hosts.unwrap_or_default().iter().enumerate() {
            if !is_authority(host) {
                self.invalid(
                    format!("{path}[{i}]"),
                    "not a host name or address, with or without a port (no scheme, path, \
                     wildcard or credentials): write orch.example.com or orch.example.com:8443",
                );
            }
        }
    }

    /// The tokens of `server.internal` (ADR 0084 decision 5): the orchestrator's own and one per
    /// agent, each at least as long as a key, and no two callers sharing one. The door compares
    /// the orchestrator's token first, so a duplicate would silently make one caller another.
    fn internal_tokens(&mut self, cfg: &Config) -> InternalTokens {
        let Some(section) = &cfg.server.internal else {
            return (None, BTreeMap::new(), None, None, None, None, None, None);
        };
        let token = self.resolve(&section.token, "server.internal.token", true);
        if let Some(token) = &token {
            self.at_least(token, "server.internal.token");
        }
        let mut agents = BTreeMap::new();
        for (agent, reference) in &section.agents {
            let at = format!("server.internal.agents.{}", crate::tree::display_key(agent));
            if let Some(secret) = self.resolve(reference, &at, true) {
                self.at_least(&secret, &at);
                agents.insert(agent.clone(), secret);
            }
        }
        let meter = section.meter.as_ref().and_then(|reference| {
            let secret = self.resolve(reference, "server.internal.meter", true)?;
            self.at_least(&secret, "server.internal.meter");
            Some(secret)
        });
        let injector = section.injector.as_ref().and_then(|reference| {
            let secret = self.resolve(reference, "server.internal.injector", true)?;
            self.at_least(&secret, "server.internal.injector");
            Some(secret)
        });
        let eraser = section.eraser.as_ref().and_then(|reference| {
            let secret = self.resolve(reference, "server.internal.eraser", true)?;
            self.at_least(&secret, "server.internal.eraser");
            Some(secret)
        });
        let blocker = section.blocker.as_ref().and_then(|reference| {
            let secret = self.resolve(reference, "server.internal.blocker", true)?;
            self.at_least(&secret, "server.internal.blocker");
            Some(secret)
        });
        let report_reader = section.report_reader.as_ref().and_then(|reference| {
            let secret = self.resolve(reference, "server.internal.reportReader", true)?;
            self.at_least(&secret, "server.internal.reportReader");
            Some(secret)
        });
        let project_reader = section.project_reader.as_ref().and_then(|reference| {
            let secret = self.resolve(reference, "server.internal.projectReader", true)?;
            self.at_least(&secret, "server.internal.projectReader");
            Some(secret)
        });
        let mut seen: Vec<(String, &str)> = Vec::new();
        if let Some(token) = &token {
            seen.push(("server.internal.token".to_owned(), token.expose()));
        }
        if let Some(injector) = &injector {
            if seen.iter().any(|(_, value)| *value == injector.expose()) {
                self.invalid(
                    "server.internal.injector",
                    "is the same token as another caller of the run routes: each caller has its own",
                );
            } else {
                seen.push(("server.internal.injector".to_owned(), injector.expose()));
            }
        }
        if let Some(meter) = &meter {
            if seen.iter().any(|(_, value)| *value == meter.expose()) {
                self.invalid(
                    "server.internal.meter",
                    "is the same token as another caller of the run routes: each caller has its own",
                );
            } else {
                seen.push(("server.internal.meter".to_owned(), meter.expose()));
            }
        }
        if let Some(eraser) = &eraser {
            if seen.iter().any(|(_, value)| *value == eraser.expose()) {
                self.invalid(
                    "server.internal.eraser",
                    "is the same token as another caller of the run routes: each caller has its own",
                );
            } else {
                seen.push(("server.internal.eraser".to_owned(), eraser.expose()));
            }
        }
        if let Some(blocker) = &blocker {
            if seen.iter().any(|(_, value)| *value == blocker.expose()) {
                self.invalid(
                    "server.internal.blocker",
                    "is the same token as another caller of the run routes: each caller has its own",
                );
            } else {
                seen.push(("server.internal.blocker".to_owned(), blocker.expose()));
            }
        }
        if let Some(reader) = &report_reader {
            if seen.iter().any(|(_, value)| *value == reader.expose()) {
                self.invalid(
                    "server.internal.reportReader",
                    "is the same token as another caller of the run routes: each caller has its own",
                );
            } else {
                seen.push(("server.internal.reportReader".to_owned(), reader.expose()));
            }
        }
        if let Some(reader) = &project_reader {
            if seen.iter().any(|(_, value)| *value == reader.expose()) {
                self.invalid(
                    "server.internal.projectReader",
                    "is the same token as another caller of the run routes: each caller has its own",
                );
            } else {
                seen.push(("server.internal.projectReader".to_owned(), reader.expose()));
            }
        }
        for (agent, secret) in &agents {
            let at = format!("server.internal.agents.{}", crate::tree::display_key(agent));
            if seen.iter().any(|(_, value)| *value == secret.expose()) {
                self.invalid(
                    &at,
                    "is the same token as another caller of the run routes: each caller has its own",
                );
            } else {
                seen.push((at, secret.expose()));
            }
        }
        (
            token,
            agents,
            meter,
            injector,
            eraser,
            blocker,
            report_reader,
            project_reader,
        )
    }

    /// Resolves every secret the process uses. `None` when `database.url` cannot be.
    fn secrets(&mut self, cfg: &Config) -> Option<Secrets> {
        let surfaces = cfg.mounted_surfaces();
        let serves = cfg.server.role.runs_control_plane();
        let generic_mounted = serves && surfaces.contains(&Surface::WebhookGeneric);
        let github_mounted = serves && surfaces.contains(&Surface::WebhookGithub);

        let (database_url, database_direct_url) = self.database(&cfg.database);
        let (registry_token, registry_agent_token) = match &cfg.agents.registry {
            Some(registry) => (
                self.optional(&registry.token, "agents.registry.token"),
                self.optional(&registry.agent_token, "agents.registry.agentToken"),
            ),
            None => (None, None),
        };
        let thread_tools_secret = self.optional(&cfg.thread_tools.secret, "threadTools.secret");
        let thread_tools_previous_secret = self.optional(
            &cfg.thread_tools.previous_secret,
            "threadTools.previousSecret",
        );
        for (secret, path) in [
            (&thread_tools_secret, "threadTools.secret"),
            (&thread_tools_previous_secret, "threadTools.previousSecret"),
        ] {
            if let Some(secret) = secret {
                self.at_least(secret, path);
            }
        }
        if let (Some(current), Some(previous)) =
            (&thread_tools_secret, &thread_tools_previous_secret)
            && current.expose() == previous.expose()
        {
            self.invalid(
                "threadTools.previousSecret",
                "is the same as threadTools.secret",
            );
        }
        // the secrets of a link (ADR 0040): as long as a key, and never the key of another purpose
        let sharing_secret = self.optional(&cfg.sharing.secret, "sharing.secret");
        let sharing_previous_secret =
            self.optional(&cfg.sharing.previous_secret, "sharing.previousSecret");
        for (secret, path) in [
            (&sharing_secret, "sharing.secret"),
            (&sharing_previous_secret, "sharing.previousSecret"),
        ] {
            if let Some(secret) = secret {
                self.at_least(secret, path);
            }
        }
        if let (Some(current), Some(previous)) = (&sharing_secret, &sharing_previous_secret)
            && current.expose() == previous.expose()
        {
            self.invalid("sharing.previousSecret", "is the same as sharing.secret");
        }
        for (secret, path) in [
            (&sharing_secret, "sharing.secret"),
            (&sharing_previous_secret, "sharing.previousSecret"),
        ] {
            let Some(secret) = secret else { continue };
            for (tools, name) in [
                (&thread_tools_secret, "threadTools.secret"),
                (&thread_tools_previous_secret, "threadTools.previousSecret"),
            ] {
                if tools
                    .as_ref()
                    .is_some_and(|t| t.expose() == secret.expose())
                {
                    self.invalid(
                        path,
                        format!(
                            "is the same as {name}: a link and a tool token are not made with one key"
                        ),
                    );
                }
            }
        }
        // the credentials of the S3 store; the section of another store is already an error
        let (s3_access_key_id, s3_secret_access_key) = match &cfg.artifacts {
            Some(artifacts) if artifacts.store == ArtifactStoreKind::S3 => match &artifacts.s3 {
                Some(s3) => (
                    self.resolve(&s3.access_key_id, "artifacts.s3.accessKeyId", true),
                    self.resolve(&s3.secret_access_key, "artifacts.s3.secretAccessKey", true),
                ),
                None => (None, None),
            },
            _ => (None, None),
        };
        let mut model_base_urls = BTreeMap::new();
        for (name, endpoint) in &cfg.models.endpoints {
            let UrlRef::Ref(reference) = &endpoint.base_url else {
                continue;
            };
            let path = format!(
                "models.endpoints.{}.baseUrl",
                crate::tree::display_key(name)
            );
            if let Some(url) = self.resolve(reference, &path, true) {
                // never the value in the message: it is the address the deployment keeps private
                if is_http_url(url.expose()) {
                    model_base_urls.insert(name.clone(), url);
                } else {
                    self.invalid(&path, BASE_URL_EXPECTED);
                }
            }
        }
        let agent_verify_redis_url = cfg
            .server
            .agent_listener
            .as_ref()
            .and_then(|section| section.verify.as_ref())
            .and_then(|verify| {
                let at = "server.agentListener.verify.redis.url";
                let url = self.resolve(&verify.redis.url, at, true)?;
                // never the value in the message: it holds the password
                if url.expose().starts_with("redis://") || url.expose().starts_with("rediss://") {
                    Some(url)
                } else {
                    self.invalid(at, "not a `redis://` or `rediss://` URL");
                    None
                }
            });
        let lease_rate_limit_redis_url = cfg
            .links
            .as_ref()
            .and_then(|links| links.github.as_ref())
            .and_then(|github| github.lease_rate_limit.redis.as_ref())
            .and_then(|redis| {
                let at = "links.github.leaseRateLimit.redis.url";
                let url = self.resolve(&redis.url, at, true)?;
                // never the value in the message: it holds the password
                if url.expose().starts_with("redis://") || url.expose().starts_with("rediss://") {
                    Some(url)
                } else {
                    self.invalid(at, "not a `redis://` or `rediss://` URL");
                    None
                }
            });
        // The CA file of the lease Redis is read and checked like `provisioner.credentials.caFile`; an empty path is the
        // shape rule's (`limit_redis_shape`), so it is not read twice.
        if let Some(path) = cfg
            .links
            .as_ref()
            .and_then(|links| links.github.as_ref())
            .and_then(|github| github.lease_rate_limit.redis.as_ref())
            .and_then(|redis| redis.ca_file.as_deref())
            .filter(|path| !path.trim().is_empty())
        {
            let _ = self.pem_file(Some(path), "links.github.leaseRateLimit.redis.caFile");
        }
        let sharing_rate_limit_redis_url = cfg
            .sharing
            .rate_limit
            .as_ref()
            .and_then(|limit| limit.redis.as_ref())
            .and_then(|redis| {
                let at = "sharing.rateLimit.redis.url";
                let url = self.resolve(&redis.url, at, true)?;
                // never the value in the message: it holds the password
                if url.expose().starts_with("redis://") || url.expose().starts_with("rediss://") {
                    Some(url)
                } else {
                    self.invalid(at, "not a `redis://` or `rediss://` URL");
                    None
                }
            });
        // The CA file of the public limiter's Redis is read and checked like `provisioner.credentials.caFile`; an empty
        // path is the shape rule's (`limit_redis_shape`), so it is not read twice.
        if let Some(path) = cfg
            .sharing
            .rate_limit
            .as_ref()
            .and_then(|limit| limit.redis.as_ref())
            .and_then(|redis| redis.ca_file.as_deref())
            .filter(|path| !path.trim().is_empty())
        {
            let _ = self.pem_file(Some(path), "sharing.rateLimit.redis.caFile");
        }
        let (
            internal_token,
            internal_agent_tokens,
            internal_meter_token,
            internal_injector_token,
            internal_eraser_token,
            internal_blocker_token,
            internal_report_reader_token,
            internal_project_reader_token,
        ) = self.internal_tokens(cfg);
        let webhook_generic = match &cfg.webhooks.generic {
            Some(section) if serves => self.list(
                &section.secrets,
                "webhooks.generic.secrets",
                generic_mounted,
            ),
            _ => Vec::new(),
        };
        let webhook_github = match &cfg.webhooks.github {
            Some(section) if serves => {
                self.list(&section.secrets, "webhooks.github.secrets", github_mounted)
            }
            _ => Vec::new(),
        };
        let mut tool_servers = BTreeMap::new();
        for (i, server) in cfg.tool_servers.iter().enumerate() {
            let at = format!("toolServers[{i}]");
            let bearer = self.optional(&server.bearer, &format!("{at}.bearer"));
            let mut headers = Vec::new();
            for (name, reference) in &server.headers {
                let path = format!("{at}.headers.{}", crate::tree::display_key(name));
                if let Some(secret) = self.resolve(reference, &path, true) {
                    // A value the HTTP client cannot send (a newline in a file, a control
                    // character) is refused here, naming the key, never the value.
                    if is_header_value(secret.expose()) {
                        headers.push((name.clone(), secret));
                    } else {
                        self.invalid(&path, "the value is not one a header can hold");
                    }
                }
            }
            if let Some(bearer) = &bearer
                && !is_header_value(bearer.expose())
            {
                self.invalid(
                    format!("{at}.bearer"),
                    "the value is not one a header can hold",
                );
            }
            let signing_key = server.signing.as_ref().and_then(|signing| {
                let path = format!("{at}.signing.key");
                let key = self.resolve(&signing.key, &path, true)?;
                if key.expose().trim().is_empty() {
                    self.invalid(&path, "the key is empty");
                    return None;
                }
                Some(key)
            });
            if bearer.is_some() || !headers.is_empty() || signing_key.is_some() {
                tool_servers.insert(
                    server.id.clone(),
                    ToolServerSecrets {
                        bearer,
                        headers,
                        signing_key,
                    },
                );
            }
        }
        let (person_subject_key, person_signing_keys) = match &cfg.person {
            Some(person) => self.person_secrets(person),
            None => (None, Vec::new()),
        };
        let person_lease_keys = match &cfg.person {
            Some(person) => self.person_lease_keys(person),
            None => BTreeMap::new(),
        };
        let links_github_client_secret = match cfg.links.as_ref().and_then(|l| l.github.as_ref()) {
            Some(github) => {
                let secret = self.resolve(&github.client_secret, "links.github.clientSecret", true);
                if let Some(secret) = &secret
                    && secret.expose().trim().is_empty()
                {
                    self.invalid("links.github.clientSecret", "the secret is empty");
                }
                secret
            }
            None => None,
        };
        // the secret of the sign-up hook (issue #295): as long as a key, and never the secret of another purpose
        let signup_hook_secret = match cfg.signup.as_ref().and_then(|s| s.hook.as_ref()) {
            Some(hook) => {
                let secret = self.resolve(&hook.secret, "signup.hook.secret", true);
                if let Some(secret) = &secret {
                    self.at_least(secret, "signup.hook.secret");
                }
                secret
            }
            None => None,
        };
        let (push_address_key, push_vapid_private_key) = match &cfg.push {
            Some(push) => self.push_secrets(push),
            None => (None, None),
        };
        let account_erase_pseudonym_key = match cfg.account.as_ref().and_then(|a| a.erase.as_ref())
        {
            Some(erase) => {
                let secret = self.resolve(
                    &SecretRef::Env(erase.pseudonym_key_env.clone()),
                    "account.erase.pseudonymKeyEnv",
                    true,
                );
                if let Some(secret) = &secret
                    && secret.expose().len() < MIN_PSEUDONYM_KEY_CHARS
                {
                    self.invalid(
                        "account.erase.pseudonymKeyEnv",
                        format!(
                            "the variable must hold a key of at least {MIN_PSEUDONYM_KEY_CHARS} characters"
                        ),
                    );
                }
                secret
            }
            None => None,
        };
        let user_secret_keys = match &cfg.secrets {
            Some(section) => self.user_secret_keys(section),
            None => Vec::new(),
        };
        let (openbao_token, openbao_ca) = match &cfg.secrets {
            Some(section) => self.user_secrets_openbao(section),
            None => (None, None),
        };
        let (provisioner_client_secret, provisioner_openbao_ca, provisioner_server_ca) =
            match &cfg.provisioner {
                Some(Provisioner {
                    credentials: ProvisionerCredentials::DevOidc { client_secret, .. },
                    ..
                }) => (
                    self.resolve(client_secret, "provisioner.credentials.clientSecret", true),
                    None,
                    None,
                ),
                Some(Provisioner {
                    credentials:
                        ProvisionerCredentials::OpenbaoPki {
                            ca_file,
                            server_ca_file,
                            ..
                        },
                    ..
                }) => (
                    None,
                    self.pem_file(ca_file.as_deref(), "provisioner.credentials.caFile"),
                    self.pem_file(
                        server_ca_file.as_deref(),
                        "provisioner.credentials.serverCaFile",
                    ),
                ),
                None => (None, None, None),
            };
        let github_apps_openbao_ca = match &cfg.webhooks.github_apps {
            Some(section) if serves && surfaces.contains(&Surface::WebhookGithubApps) => self
                .pem_file(
                    section.openbao.ca_file.as_deref(),
                    "webhooks.githubApps.openbao.caFile",
                ),
            _ => None,
        };
        let (own_keys_vault_ca, own_keys_gateway_ca) = match &cfg.own_keys {
            Some(section) if serves => (
                self.pem_file(section.vault.ca_file.as_deref(), "ownKeys.vault.caFile"),
                self.pem_file(section.gateway.ca_file.as_deref(), "ownKeys.gateway.caFile"),
            ),
            _ => (None, None),
        };
        let projects_gateway = cfg.projects.as_ref().and_then(|p| p.gateway.as_ref());
        let projects_gateway_ca = match projects_gateway {
            Some(gateway) if serves => {
                self.pem_file(gateway.ca_file.as_deref(), "projects.gateway.caFile")
            }
            _ => None,
        };
        // The keys that must be their own, checked once every secret is resolved, so that no section is left out.
        // What they are compared with is every other secret of the file, each under its key. Not the URLs
        // (`database.url`, the Redis URLs, the model endpoints), which are addresses, nor the CA certificates.
        let mut others: Vec<(String, &Secret)> = Vec::new();
        let named = [
            ("threadTools.secret", &thread_tools_secret),
            ("threadTools.previousSecret", &thread_tools_previous_secret),
            ("sharing.secret", &sharing_secret),
            ("sharing.previousSecret", &sharing_previous_secret),
            ("server.internal.token", &internal_token),
            ("server.internal.meter", &internal_meter_token),
            ("server.internal.eraser", &internal_eraser_token),
            ("server.internal.blocker", &internal_blocker_token),
            (
                "server.internal.reportReader",
                &internal_report_reader_token,
            ),
            (
                "server.internal.projectReader",
                &internal_project_reader_token,
            ),
            ("server.internal.injector", &internal_injector_token),
            ("agents.registry.token", &registry_token),
            ("agents.registry.agentToken", &registry_agent_token),
            ("artifacts.s3.accessKeyId", &s3_access_key_id),
            ("artifacts.s3.secretAccessKey", &s3_secret_access_key),
            ("links.github.clientSecret", &links_github_client_secret),
            ("push.webPush.vapidPrivateKey", &push_vapid_private_key),
            (
                "account.erase.pseudonymKeyEnv",
                &account_erase_pseudonym_key,
            ),
            ("secrets.openbao.token", &openbao_token),
            (
                "provisioner.credentials.clientSecret",
                &provisioner_client_secret,
            ),
        ];
        for (name, secret) in named {
            others.extend(secret.as_ref().map(|s| (name.to_owned(), s)));
        }
        for (agent, secret) in &internal_agent_tokens {
            let name = format!("server.internal.agents.{}", crate::tree::display_key(agent));
            others.push((name, secret));
        }
        if let Some(section) = &cfg.webhooks.generic {
            for secret in &webhook_generic {
                let at = section.secrets.iter().position(|r| r == secret.reference());
                let name = format!("webhooks.generic.secrets[{}]", at.unwrap_or_default());
                others.push((name, secret));
            }
        }
        if let Some(section) = &cfg.webhooks.github {
            for secret in &webhook_github {
                let at = section.secrets.iter().position(|r| r == secret.reference());
                let name = format!("webhooks.github.secrets[{}]", at.unwrap_or_default());
                others.push((name, secret));
            }
        }
        for (i, server) in cfg.tool_servers.iter().enumerate() {
            let Some(secrets) = tool_servers.get(&server.id) else {
                continue;
            };
            let at = format!("toolServers[{i}]");
            others.extend(secrets.bearer.as_ref().map(|s| (format!("{at}.bearer"), s)));
            for (header, secret) in &secrets.headers {
                let name = format!("{at}.headers.{}", crate::tree::display_key(header));
                others.push((name, secret));
            }
            let signing = secrets.signing_key.as_ref();
            others.extend(signing.map(|s| (format!("{at}.signing.key"), s)));
        }
        if let Some(person) = &cfg.person {
            for key in &person_signing_keys {
                let at = person.signing.keys.iter().position(|k| k.id == key.id);
                let name = format!("person.signing.keys[{}].key", at.unwrap_or_default());
                others.push((name, &key.key));
            }
        }
        if let Some(pg) = cfg.secrets.as_ref().and_then(|s| s.pg.as_ref()) {
            for key in &user_secret_keys {
                let at = pg.keys.iter().position(|k| k.id == key.id);
                let name = format!("secrets.pg.keys[{}].key", at.unwrap_or_default());
                others.push((name, &key.key));
            }
        }
        let mut own: Vec<(String, &Secret, &str)> = Vec::new();
        own.extend(person_subject_key.as_ref().map(|s| {
            let why = "a pseudonym and another key are not made with one secret";
            ("person.subjectKey".to_owned(), s, why)
        }));
        own.extend(push_address_key.as_ref().map(|s| {
            let why = "a digest and another key are not made with one secret";
            ("push.addressKey".to_owned(), s, why)
        }));
        own.extend(signup_hook_secret.as_ref().map(|s| {
            let why = "a hook and another purpose are not signed with one key";
            ("signup.hook.secret".to_owned(), s, why)
        }));
        for (agent, secret) in &person_lease_keys {
            let name = format!("person.agents.{}.leaseKey", crate::tree::display_key(agent));
            own.push((name, secret, "each key has one purpose and one holder"));
        }
        self.own_keys(own, others);
        Some(Secrets {
            database_url: database_url?,
            database_direct_url,
            registry_token,
            registry_agent_token,
            thread_tools_secret,
            thread_tools_previous_secret,
            sharing_secret,
            sharing_previous_secret,
            person_subject_key,
            person_signing_keys,
            links_github_client_secret,
            person_lease_keys,
            signup_hook_secret,
            push_address_key,
            push_vapid_private_key,
            account_erase_pseudonym_key,
            s3_access_key_id,
            s3_secret_access_key,
            model_base_urls,
            agent_verify_redis_url,
            lease_rate_limit_redis_url,
            sharing_rate_limit_redis_url,
            internal_token,
            internal_agent_tokens,
            internal_meter_token,
            internal_eraser_token,
            internal_blocker_token,
            internal_report_reader_token,
            internal_project_reader_token,
            internal_injector_token,
            webhook_generic,
            webhook_github,
            tool_servers,
            user_secret_keys,
            openbao_token,
            openbao_ca,
            provisioner_client_secret,
            provisioner_openbao_ca,
            provisioner_server_ca,
            github_apps_openbao_ca,
            own_keys_vault_ca,
            own_keys_gateway_ca,
            projects_gateway_ca,
        })
    }

    /// Refuses each key of `own` that another secret of the file holds: one of `others`, or an earlier key of
    /// `own`. The error is on the key that must be its own and names both, never a value. Of the pair
    /// `push.addressKey` and the VAPID key, the error is [`push_secrets`](Self::push_secrets)'s.
    fn own_keys<'a>(
        &mut self,
        own: Vec<(String, &'a Secret, &str)>,
        mut others: Vec<(String, &'a Secret)>,
    ) {
        for (path, secret, why) in own {
            let clash = others.iter().find(|(name, other)| {
                other.expose() == secret.expose()
                    && !(path == "push.addressKey" && name == "push.webPush.vapidPrivateKey")
            });
            if let Some((name, _)) = clash {
                self.invalid(&path, format!("is the same as {name}: {why}"));
            }
            others.push((path, secret));
        }
    }

    /// A file of PEM certificates, read: `None` when the key is absent, an error naming `path` when
    /// the file cannot be read or holds no certificate.
    fn pem_file(&mut self, file: Option<&str>, path: &str) -> Option<Secret> {
        let secret = self.resolve(&SecretRef::File(file?.to_owned()), path, true)?;
        if secret.expose().contains("-----BEGIN CERTIFICATE-----") {
            Some(secret)
        } else {
            self.invalid(
                path,
                "the file holds no PEM certificate (-----BEGIN CERTIFICATE-----)",
            );
            None
        }
    }

    /// `projects` (ADR 0139): the agent of every line is named as the registry names it.
    fn projects(&mut self, section: &Projects) {
        if section
            .line_agent
            .as_deref()
            .is_some_and(|id| !is_agent_id(id))
        {
            self.invalid(
                "projects.lineAgent",
                "not an agent id (lower-case letters, digits and `-`, starting with a letter or digit)",
            );
        }
    }

    /// `webhooks.githubApps` (ADR 0136): the platform's registry is reached through `provisioner`, OpenBao is a
    /// URL the reader can use, and every name is one a path and a label can hold.
    fn github_apps(&mut self, cfg: &Config, section: &WebhookGithubApps) {
        const AT: &str = "webhooks.githubApps";
        if cfg.provisioner.is_none() {
            self.invalid(
                AT,
                "needs the provisioner section: the platform's registry finds the App of a hook through it",
            );
        }
        let name = |s: &str| {
            !s.is_empty()
                && s.len() <= 128
                && s.split('/').all(|p| {
                    !p.is_empty()
                        && p != "."
                        && p != ".."
                        && p.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
                })
        };
        if !name(&section.secrets_path) {
            self.invalid(
                format!("{AT}.secretsPath"),
                "not a path of letters, digits, `-`, `_` and `.` joined by `/`",
            );
        }
        for (key, value) in [
            ("openbao.mount", &section.openbao.mount),
            ("openbao.kubernetesMount", &section.openbao.kubernetes_mount),
            ("openbao.authRole", &section.openbao.auth_role),
        ] {
            if !name(value) {
                self.invalid(
                    format!("{AT}.{key}"),
                    "not a name of letters, digits, `-`, `_` and `.`",
                );
            }
        }
        let url_ok = url::Url::parse(section.openbao.address.trim()).is_ok_and(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.host_str().is_some()
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
        });
        if !url_ok {
            self.invalid(
                format!("{AT}.openbao.address"),
                "not an absolute http or https URL with a host, and no user name, password, query or fragment",
            );
        }
        let label_ok = !section.label.is_empty()
            && section.label.len() <= 40
            && section
                .label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !label_ok {
            self.invalid(
                format!("{AT}.label"),
                "lower-case letters, digits and `-`, 1 to 40",
            );
        }
        if !is_agent_id(&section.default_agent) {
            self.invalid(
                format!("{AT}.defaultAgent"),
                "not an agent id (lower-case letters, digits and `-`, starting with a letter or digit)",
            );
        }
        let mut seen = Vec::new();
        for (i, t) in section.triggers.iter().enumerate() {
            if seen.contains(t) {
                self.invalid(format!("{AT}.triggers[{i}]"), "listed twice");
            }
            seen.push(*t);
        }
        if section.limits.starts_per_sender_per_hour > section.limits.starts_per_hour {
            self.invalid(
                format!("{AT}.limits.startsPerSenderPerHour"),
                "more than startsPerHour: the App's limit would always come first",
            );
        }
    }

    /// `auth.roles.<role>.models` (ADR 0063): ids of the relay, and a role they can mean something for.
    fn role_models(&mut self, cfg: &Config, at: &str, models: &[String], invokes: bool) {
        if !invokes {
            self.invalid(
                at,
                "only with a role that holds agent.invoke: it would silently do nothing",
            );
        }
        if models.is_empty() {
            self.invalid(
                at,
                "at least one model id; leave the key out for every model",
            );
        }
        for (i, id) in models.iter().enumerate() {
            let known = cfg
                .model_relay
                .as_ref()
                .is_some_and(|relay| relay.models.iter().any(|m| &m.id == id));
            if !known {
                self.invalid(format!("{at}[{i}]"), "names no model of modelRelay.models");
            }
        }
    }

    /// `modelRelay` (ADR 0063): what it needs, its models and its bounds.
    fn model_relay(&mut self, cfg: &Config, relay: &ModelRelay) {
        if cfg.thread_tools.url.is_none() || cfg.thread_tools.secret.is_none() {
            self.invalid(
                "modelRelay",
                "needs threadTools.url and threadTools.secret: its address is under that URL and its tokens are signed with that key",
            );
        }
        if matches!(cfg.leaf.source, crate::types::LeafSourceKind::None) {
            self.invalid(
                "modelRelay",
                "needs leaf.source (issuer or files): every call to the model gateway is signed with the orchestrator's own leaf, \
                 and a process with none sends nothing",
            );
        }
        if relay.models.is_empty() || relay.models.len() > MAX_RELAY_MODELS {
            self.invalid(
                "modelRelay.models",
                format!("expected 1 to {MAX_RELAY_MODELS} models"),
            );
        }
        for (i, model) in relay.models.iter().enumerate() {
            let at = format!("modelRelay.models[{i}]");
            let named = !model.id.is_empty()
                && model.id.len() <= 64
                && model
                    .id
                    .bytes()
                    .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'));
            if !named || model.id.starts_with("own.") {
                self.invalid(
                    format!("{at}.id"),
                    "expected 1 to 64 characters of a-z, 0-9, ., _ and -, not beginning with own.",
                );
            }
            if relay.models[..i].iter().any(|m| m.id == model.id) {
                self.invalid(format!("{at}.id"), "listed twice");
            }
            if let Some(label) = &model.label
                && (label.trim().is_empty()
                    || label.chars().count() > 64
                    || label.chars().any(char::is_control))
            {
                self.invalid(
                    format!("{at}.label"),
                    "expected 1 to 64 characters, none of them a control character",
                );
            }
            if !cfg.models.endpoints.contains_key(&model.endpoint) {
                self.invalid(
                    format!("{at}.endpoint"),
                    "names no endpoint of models.endpoints",
                );
            }
            if model.upstream.trim().is_empty() {
                self.invalid(
                    format!("{at}.upstream"),
                    "the model's name at the endpoint is not empty",
                );
            }
            if model
                .context_window
                .is_some_and(|n| !(1..1 << 53).contains(&n))
            {
                self.invalid(
                    format!("{at}.contextWindow"),
                    "expected 1 to 9007199254740991 tokens",
                );
            }
        }
        if let Some(default) = &relay.default
            && !relay.models.iter().any(|m| &m.id == default)
        {
            self.invalid("modelRelay.default", "names no model of modelRelay.models");
        }
        if relay.agents.is_empty() || relay.agents.iter().any(|a| a.trim().is_empty()) {
            self.invalid(
                "modelRelay.agents",
                "at least one agent id, or \"*\" for every agent, and none of them empty",
            );
        }
        if relay.thread_token_budget == Some(0) {
            self.invalid("modelRelay.threadTokenBudget", "expected at least 1 token");
        }
        if !(1024..=MAX_RELAY_REQUEST_BYTES).contains(&relay.max_request_bytes) {
            self.invalid(
                "modelRelay.maxRequestBytes",
                format!("expected 1024 to {MAX_RELAY_REQUEST_BYTES} bytes"),
            );
        }
        if !(1..=MAX_RELAY_CONCURRENT).contains(&relay.max_concurrent_per_thread) {
            self.invalid(
                "modelRelay.maxConcurrentPerThread",
                format!("expected 1 to {MAX_RELAY_CONCURRENT} calls"),
            );
        }
        for (key, secs) in [
            ("connectTimeoutSecs", relay.connect_timeout_secs),
            ("firstByteTimeoutSecs", relay.first_byte_timeout_secs),
            ("idleSecs", relay.idle_secs),
            ("maxCallSecs", relay.max_call_secs),
        ] {
            if !(1..=MAX_RELAY_CALL_SECS).contains(&secs) {
                self.invalid(
                    format!("modelRelay.{key}"),
                    format!("expected 1 to {MAX_RELAY_CALL_SECS} seconds"),
                );
            }
        }
    }

    /// `projects.gateway` (ADR 0139): an address and a name, a leaf to sign with, and people named as the gateway names them.
    fn projects_gateway(&mut self, cfg: &Config, gateway: &ProjectsGateway) {
        if matches!(cfg.leaf.source, crate::types::LeafSourceKind::None) {
            self.invalid(
                "projects.gateway",
                "needs leaf.source (issuer or files): every call to the model gateway is signed with the orchestrator's own leaf",
            );
        }
        if !reads_sub(&cfg.auth) {
            self.invalid(
                "projects.gateway",
                "needs auth.mode jwt with auth.jwt.userClaim: sub: the model gateway names a project's owner by it",
            );
        }
        let usable = Url::parse(gateway.url.trim()).is_ok_and(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.host_str().is_some()
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
        });
        if !usable {
            self.invalid(
                "projects.gateway.url",
                "an http:// or https:// URL with a host and no user name, password, query or fragment",
            );
        }
        let audience = &gateway.audience;
        if audience.trim().is_empty() || audience.chars().any(char::is_control) {
            self.invalid(
                "projects.gateway.audience",
                "1 to 253 characters, no control character",
            );
        }
    }

    /// `provisioner`: a URL the adapter can use, each kind once and with a form, and the
    /// credentials' endpoint and ids. Whether the issuer answers is for the process to find out.
    /// `cloudAgents` (ADR 0131).
    /// `ownKeys` (ADR 0137): `https` only, and an insecure address only in a development stack.
    fn own_keys_section(&mut self, cfg: &Config, section: &OwnKeys) {
        let production = cfg.server.environment == Environment::Production;
        if matches!(cfg.leaf.source, crate::types::LeafSourceKind::None) {
            self.invalid(
                "ownKeys",
                "needs leaf.source (issuer or files): every call to the model gateway is signed with the orchestrator's own leaf, \
                 and a process with none sends nothing",
            );
        }
        if !reads_sub(&cfg.auth) {
            self.invalid(
                "ownKeys",
                "needs auth.mode jwt with auth.jwt.userClaim: sub: a person's key belongs to the identity provider's sub, \
                 and the model gateway names the person by it",
            );
        }
        if section.allow_insecure && production {
            self.invalid(
                "ownKeys.allowInsecure",
                "refused when server.environment is production: a key travels in the body of the write to the vault",
            );
        }
        let mut seen = std::collections::BTreeSet::new();
        for (i, name) in section.providers.iter().enumerate() {
            let at = format!("ownKeys.providers[{i}]");
            let edge = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
            let b = name.as_bytes();
            let sound = !b.is_empty()
                && b.len() <= 32
                && b.iter().all(|&c| edge(c) || c == b'-')
                && edge(b[0])
                && edge(b[b.len() - 1]);
            if !sound {
                self.invalid(&at, "1 to 32 characters of a-z, 0-9 and '-', opening and closing with a letter or a digit");
            } else if !seen.insert(name.as_str()) {
                self.invalid(&at, "is listed more than once");
            }
        }
        // The vault takes the key in the body of a write: `https`, and `http` only for a development stack. The gateway's
        // internal API carries no key (a vault id and a version, signed), so its address follows the rule of the
        // orchestrator's connection to the model gateway: `http` or `https`.
        for (key, value, secure_only) in [
            ("ownKeys.vault.address", &section.vault.address, true),
            ("ownKeys.gateway.url", &section.gateway.url, false),
        ] {
            match Url::parse(value.trim()) {
                Ok(u) if matches!(u.scheme(), "http" | "https")
                    && u.host_str().is_some()
                    && u.username().is_empty()
                    && u.password().is_none()
                    && u.query().is_none()
                    && u.fragment().is_none() =>
                {
                    if secure_only && u.scheme() == "http" && !section.allow_insecure {
                        self.invalid(
                            key,
                            "an https:// URL: a key travels in the body of the write \
                             (ownKeys.allowInsecure is for a development stack only)",
                        );
                    }
                }
                _ => self.invalid(
                    key,
                    "an http:// or https:// URL with a host and no user name, password, query or fragment",
                ),
            }
        }
        let name_ok = |s: &str| {
            !s.is_empty()
                && s.split('/').all(|p| {
                    !p.is_empty()
                        && p != "."
                        && p != ".."
                        && p.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
                })
        };
        for (key, value) in [
            ("ownKeys.vault.mount", section.vault.mount.as_str()),
            (
                "ownKeys.vault.pathPrefix",
                section.vault.path_prefix.as_str(),
            ),
            (
                "ownKeys.vault.kubernetesMount",
                section.vault.kubernetes_mount.as_str(),
            ),
            ("ownKeys.vault.authRole", section.vault.auth_role.as_str()),
        ] {
            if !name_ok(value) {
                self.invalid(
                    key,
                    "letters, digits, '-', '_' and '.', in parts separated by '/'",
                );
            }
        }
        let audience = &section.gateway.audience;
        if audience.trim().is_empty() || audience.chars().any(char::is_control) {
            self.invalid(
                "ownKeys.gateway.audience",
                "1 to 253 characters, no control character",
            );
        }
        if section
            .offers_per_hour
            .is_some_and(|n| !(1..=1000).contains(&n))
        {
            self.invalid("ownKeys.offersPerHour", "1 to 1000");
        }
        if section
            .lock_wait_secs
            .is_some_and(|n| !(1..=60).contains(&n))
        {
            self.invalid("ownKeys.lockWaitSecs", "1 to 60");
        }
        if section
            .vault
            .timeout_secs
            .is_some_and(|n| !(1..=10).contains(&n))
        {
            self.invalid("ownKeys.vault.timeoutSecs", "1 to 10");
        }
    }

    fn cloud_agents(&mut self, cfg: &Config, section: &CloudAgents) {
        if cfg.provisioner.is_none() {
            self.invalid(
                "cloudAgents",
                "needs the provisioner section: a cloud agent is made on the platform through it",
            );
        }
        if section.forms.is_empty() {
            self.invalid(
                "cloudAgents.forms",
                "name the form of at least one kind (folder)",
            );
        }
        for (kind, form) in &section.forms {
            let at = format!("cloudAgents.forms.{}", kind.as_str());
            if *kind == CloudAgentKindName::Coder {
                self.invalid(
                    &at,
                    "a coder cloud agent needs the GitHub App flow, which is not built yet: \
                     leave coder out",
                );
            }
            if let Some(key) = [
                "name",
                "owner",
                "account",
                "suspend",
                "title",
                "description",
                "tags",
            ]
            .into_iter()
            .find(|key| form.contains_key(*key))
            {
                self.invalid(
                    format!("{at}.{key}"),
                    "the orchestrator sets name, owner, account, suspend, title, description \
                     and tags: leave it out",
                );
            }
            // `model` may carry the platform's other settings of a model, such as `auth: injector`
            // (a keyless endpoint needs it). The person's choice sets `endpoint` and `model`.
            match form.get("model") {
                None => {}
                Some(serde_json::Value::Object(model)) => {
                    if let Some(key) = ["endpoint", "model"]
                        .into_iter()
                        .find(|key| model.contains_key(*key))
                    {
                        self.invalid(
                            format!("{at}.model.{key}"),
                            "the person's model sets endpoint and model: leave it out",
                        );
                    }
                }
                Some(_) => self.invalid(format!("{at}.model"), "expected a mapping"),
            }
            // ADR 0132: a cloud agent always sleeps when idle. The deployment's form carries the
            // platform's `spec.scaling.idleTimeout`, and a person's input can neither set nor remove it.
            match form.get("idleTimeout") {
                None => self.invalid(
                    format!("{at}.idleTimeout"),
                    "required: a cloud agent always sleeps when idle (for example 10m)",
                ),
                Some(value) => {
                    if !value.as_str().is_some_and(idle_timeout_ok) {
                        self.invalid(
                            format!("{at}.idleTimeout"),
                            "expected a string of digits and one of s, m or h (for example 10m), from 1m to 24h",
                        );
                    }
                }
            }
            let declared = form
                .get("agent")
                .and_then(|a| a.get("kind"))
                .and_then(serde_json::Value::as_str);
            if declared != Some(kind.as_str()) {
                self.invalid(
                    format!("{at}.agent.kind"),
                    format!(
                        "is {}: the form of {kind} is a {kind} form",
                        declared.map_or_else(|| "not set".to_owned(), |d| format!("{d:?}")),
                        kind = kind.as_str()
                    ),
                );
            }
            if form
                .get("agent")
                .and_then(|a| a.get("files"))
                .and_then(|f| f.get("instructions.md"))
                .is_some()
            {
                self.invalid(
                    format!("{at}.agent.files.instructions.md"),
                    "the person's instructions are the folder's instructions.md: leave it out",
                );
            }
        }
        let model_id = |id: &str| {
            !id.is_empty()
                && id.len() <= 64
                && id.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
                })
        };
        if section.models.is_empty() {
            self.invalid("cloudAgents.models", "list at least one model");
        }
        for (i, m) in section.models.iter().enumerate() {
            let at = format!("cloudAgents.models[{i}]");
            if !model_id(&m.id) {
                self.invalid(format!("{at}.id"), "1 to 64 of a-z, 0-9, '.', '_' and '-'");
            } else if m.id.starts_with("own.") {
                self.invalid(
                    format!("{at}.id"),
                    "must not start with 'own.': those names belong to people's own model keys",
                );
            } else if section.models[..i].iter().any(|o| o.id == m.id) {
                self.invalid(format!("{at}.id"), "is listed more than once");
            }
            let label = m.label.trim();
            if label.is_empty() || label.chars().count() > 80 || label.chars().any(char::is_control)
            {
                self.invalid(
                    format!("{at}.label"),
                    "1 to 80 characters, no control character",
                );
            }
            for (key, value) in [("endpoint", &m.endpoint), ("model", &m.model)] {
                if value.trim().is_empty() || value.len() > 253 {
                    self.invalid(format!("{at}.{key}"), "1 to 253 characters");
                }
            }
            // the alias the endpoint serves is a name too: an own name belongs to a person's key
            if m.model.starts_with("own.") {
                self.invalid(
                    format!("{at}.model"),
                    "must not start with 'own.': those names belong to people's own model keys",
                );
            }
        }
        for (i, id) in section.tool_servers.iter().enumerate() {
            let at = format!("cloudAgents.toolServers[{i}]");
            if !cfg.tool_servers.iter().any(|t| &t.id == id) {
                self.invalid(&at, "is not the id of a server in toolServers");
            } else if id.split('-').any(str::is_empty) {
                // The platform keeps a cloud agent's servers as registry tags `tool-<id>`, which are
                // words joined by single dashes.
                self.invalid(
                    &at,
                    "a cloud agent's server id has no double, leading or trailing dash",
                );
            } else if section.tool_servers[..i].contains(id) {
                self.invalid(&at, "is listed more than once");
            }
        }
        if let Some(skills) = &section.skills {
            let skill = skills.max_skill_bytes;
            let total = skills.max_total_bytes;
            for (key, value, max) in [
                ("maxSkillBytes", skill, 16_777_216u32),
                ("maxTotalBytes", total, 67_108_864u32),
            ] {
                let at = format!("cloudAgents.skills.{key}");
                if let Some(n) = value {
                    if n < 1024 {
                        self.invalid(&at, "at least 1024 bytes");
                    } else if n > max {
                        self.invalid(&at, format!("at most {max} bytes"));
                    }
                }
            }
            let skill = skill.unwrap_or(262_144);
            let total = total.unwrap_or(8_388_608);
            if skill > total {
                self.invalid(
                    "cloudAgents.skills.maxSkillBytes",
                    "is more than maxTotalBytes: one skill must fit in all of them",
                );
            }
        }
        if let Some(limit) = &section.limit {
            let header = limit.tier_header.as_str();
            let header_ok = header.len() <= 64
                && header.starts_with("x-")
                && header.len() > 2
                && header
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            if !header_ok {
                self.invalid(
                    "cloudAgents.limit.tierHeader",
                    "a header name in lower case: x- then letters, digits and '-', at most 64",
                );
            } else if [
                "x-edge-verified",
                "x-edge-sub",
                "x-account-id",
                "x-edge-kind",
                "x-edge-device",
                "x-edge-roles",
            ]
            .contains(&header)
            {
                self.invalid(
                    "cloudAgents.limit.tierHeader",
                    "names a header of the person's identity: name the stamp's tier header",
                );
            }
            if !matches!(cfg.auth.mode, AuthMode::Edge | AuthMode::JwtOrEdge) {
                self.invalid(
                    "cloudAgents.limit",
                    "the tier comes from the edge's stamp: it needs auth.mode edge or jwt_or_edge",
                );
            }
            for (tier, n) in &limit.tiers {
                if !model_id(tier) {
                    self.invalid(
                        format!("cloudAgents.limit.tiers.{tier}"),
                        "a tier is 1 to 64 of a-z, 0-9, '.', '_' and '-'",
                    );
                }
                if *n == 0 {
                    self.invalid(
                        format!("cloudAgents.limit.tiers.{tier}"),
                        "a limit is at least 1",
                    );
                }
            }
            if limit.unknown == 0 {
                self.invalid("cloudAgents.limit.unknown", "a limit is at least 1");
            }
        }
    }

    fn provisioner(&mut self, section: &Provisioner) {
        let url_ok = |text: &str| {
            url::Url::parse(text.trim()).is_ok_and(|u| {
                matches!(u.scheme(), "http" | "https")
                    && u.host_str().is_some()
                    && u.username().is_empty()
                    && u.password().is_none()
            })
        };
        if !url_ok(&section.url) {
            self.invalid(
                "provisioner.url",
                "expected an absolute http:// or https:// URL with a host and no user name or password",
            );
        }
        for (i, kind) in section.kinds.iter().enumerate() {
            if section.kinds[..i].contains(kind) {
                self.invalid(
                    format!("provisioner.kinds[{i}]"),
                    "is listed more than once",
                );
            }
            match section.forms.get(kind) {
                None => self.invalid(
                    format!("provisioner.forms.{}", kind.as_str()),
                    "a kind that is provisioned needs its agent form",
                ),
                Some(form) => {
                    if let Some(key) = ["name", "owner", "account", "suspend"]
                        .into_iter()
                        .find(|key| form.contains_key(*key))
                    {
                        self.invalid(
                            format!("provisioner.forms.{}.{key}", kind.as_str()),
                            "the orchestrator sets name, owner, account and suspend: leave it out",
                        );
                    }
                }
            }
        }
        for kind in section.forms.keys() {
            if !section.kinds.contains(kind) {
                self.invalid(
                    format!("provisioner.forms.{}", kind.as_str()),
                    "a form for a kind that is not in provisioner.kinds",
                );
            }
        }
        match &section.credentials {
            ProvisionerCredentials::DevOidc {
                token_url,
                client_id,
                ..
            } => {
                if !url_ok(token_url) {
                    self.invalid(
                        "provisioner.credentials.tokenUrl",
                        "expected an absolute http:// or https:// URL with a host and no user name or password",
                    );
                }
                if client_id.trim().is_empty() {
                    self.invalid("provisioner.credentials.clientId", "must not be blank");
                }
            }
            ProvisionerCredentials::OpenbaoPki {
                address,
                kubernetes_mount,
                auth_role,
                service_account_token_file,
                pki_mount,
                pki_role,
                spiffe_id,
                ttl_secs,
                renewal_margin_secs,
                ..
            } => {
                // The workload certificate is presented on the TLS connection: an `http` URL has
                // none, and a platform reached in the clear would be sent no identity at all.
                if !url::Url::parse(section.url.trim()).is_ok_and(|u| u.scheme() == "https") {
                    self.invalid(
                        "provisioner.url",
                        "must be an https:// URL when the credentials are openbao-pki: the \
                         certificate is presented on the TLS connection",
                    );
                }
                if !is_openbao_address(address) {
                    self.invalid(
                        "provisioner.credentials.address",
                        "expected an https URL with a host, at most 2 KiB, with no user name, \
                         password, query or fragment: the service-account token goes to it",
                    );
                }
                if !is_openbao_mount(kubernetes_mount) {
                    self.invalid(
                        "provisioner.credentials.kubernetesMount",
                        "parts of A-Z a-z 0-9 . _ - joined by single /, 1 to 128 characters",
                    );
                }
                if !is_openbao_mount(pki_mount) {
                    self.invalid(
                        "provisioner.credentials.pkiMount",
                        "parts of A-Z a-z 0-9 . _ - joined by single /, 1 to 128 characters",
                    );
                }
                for (key, role) in [("authRole", auth_role), ("pkiRole", pki_role)] {
                    if role.contains('/') || !is_openbao_mount(role) {
                        self.invalid(
                            format!("provisioner.credentials.{key}"),
                            "1 to 128 characters of A-Z a-z 0-9 . _ -",
                        );
                    }
                }
                let is_spiffe = spiffe_id.len() <= 2048
                    && url::Url::parse(spiffe_id).is_ok_and(|u| {
                        u.scheme() == "spiffe"
                            && u.host_str()
                                .is_some_and(|h| !h.is_empty() && h == h.to_ascii_lowercase())
                            && u.port().is_none()
                            && u.username().is_empty()
                            && u.password().is_none()
                            && u.query().is_none()
                            && u.fragment().is_none()
                            && u.path().len() > 1
                            && u.as_str() == spiffe_id
                    });
                if !is_spiffe {
                    self.invalid(
                        "provisioner.credentials.spiffeId",
                        "expected spiffe://<trust domain>/<path> in its plain form (lower-case \
                         host, a path, no user name, port, query or fragment)",
                    );
                }
                if service_account_token_file
                    .as_deref()
                    .is_some_and(|file| !file.starts_with('/'))
                {
                    self.invalid(
                        "provisioner.credentials.serviceAccountTokenFile",
                        "must be an absolute path: it is read at each login, not at startup",
                    );
                }
                if !(60..=604_800).contains(ttl_secs) {
                    self.invalid(
                        "provisioner.credentials.ttlSecs",
                        "expected 60 to 604800 seconds",
                    );
                }
                if renewal_margin_secs >= ttl_secs || *renewal_margin_secs == 0 {
                    self.invalid(
                        "provisioner.credentials.renewalMarginSecs",
                        "must be at least 1 and less than ttlSecs, so that a certificate is \
                         renewed before it expires and not at every call",
                    );
                }
            }
        }
    }

    /// `userToolServers` (ADR 0046): the lists are host patterns the egress guard reads, the plain
    /// `http` switch is not on in production, the OAuth client has a name and (when it has one) a
    /// metadata URL the broker can use, and, when the feature is on, no deployment server has an id
    /// that a person's server has. Checked whether the section is on or off, so that a typo is heard
    /// now and not on the day it is turned on (only the id rule needs `enabled`).
    fn user_tool_servers(&mut self, cfg: &Config, section: &UserToolServers) {
        for (list, name) in [
            (&section.egress.allow, "allow"),
            (&section.egress.deny, "deny"),
        ] {
            for (i, entry) in list.iter().enumerate() {
                let at = format!("userToolServers.egress.{name}[{i}]");
                if !is_host_pattern(entry) {
                    self.invalid(
                        &at,
                        "not a host pattern: a host name (mcp.example.com), an address \
                         (203.0.113.7 or [2001:db8::7]) or *. and a domain (*.example.com)",
                    );
                } else if list[..i].contains(entry) {
                    self.invalid(&at, "is listed more than once");
                }
            }
        }
        if section.egress.allow_http && cfg.server.environment == Environment::Production {
            self.invalid(
                "userToolServers.egress.allowHttp",
                "refused when server.environment is production: a person's credential would \
                 travel in the clear (ADR 0046)",
            );
        }
        let name = &section.oauth.client_name;
        if name.trim().is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control)
        {
            self.invalid(
                "userToolServers.oauth.clientName",
                "a name is 1 to 80 characters of one line, and not blank",
            );
        }
        let production = cfg.server.environment == Environment::Production;
        let callback = cfg.user_tool_callback_url();
        let explicit = section.oauth.callback_url.as_deref();
        if explicit.is_some_and(|url| !is_oauth_callback_url(url, production)) {
            self.invalid(
                "userToolServers.oauth.callbackUrl",
                if production {
                    "expected an https URL with a host, at most 2 KiB, with no user name, \
                     password, query or fragment: the address the browser comes back to after a \
                     person authorizes a server"
                } else {
                    "expected an https URL, or an http URL on 127.0.0.1 or [::1] (the loopback \
                     address is not the name localhost), with a host, at most 2 KiB, with no user \
                     name, password, query or fragment: the address the browser comes back to \
                     after a person authorizes a server"
                },
            );
        } else if explicit.is_some_and(|url| !has_callback_path(url, &cfg.oauth_callback_path())) {
            // the router serves the callback at one path (axum matches exactly), so any other path
            // ends every authorization at a 404 and makes the document list a redirect nobody serves
            self.invalid(
                "userToolServers.oauth.callbackUrl",
                format!(
                    "its path must be {}, the only path the orchestrator serves the callback at \
                     (server.basePath and {OAUTH_CALLBACK_PATH}, which the edge lets through): the \
                     key may name another origin, not another path",
                    cfg.oauth_callback_path()
                ),
            );
        } else if section.enabled && cfg.secrets.is_some() {
            // credentials are kept here, so an `oauth2` server can be added and has to be authorized
            match (&callback, &section.oauth.callback_url) {
                (None, _) => self.invalid(
                    "userToolServers.oauth.callbackUrl",
                    "required when userToolServers.enabled and secrets are set, unless \
                     server.publicUrl is: where the browser comes back to after a person \
                     authorizes a server (server.publicUrl and /api/user-tool-servers/oauth/callback \
                     by default)",
                ),
                (Some(url), None) if !is_oauth_callback_url(url, production) => self.invalid(
                    "server.publicUrl",
                    "with /api/user-tool-servers/oauth/callback is not an address OAuth takes as \
                     a redirect (https, or http on 127.0.0.1 or [::1], the latter outside \
                     production): use such an origin or set userToolServers.oauth.callbackUrl",
                ),
                _ => {}
            }
        }
        if let Some(url) = &section.oauth.client_metadata_url {
            if !is_client_metadata_url(url) {
                self.invalid(
                    "userToolServers.oauth.clientMetadataUrl",
                    "expected an https URL with a host and a path (not just /), at most 2 KiB, \
                     with no user name, password or fragment: an authorization server is given it \
                     as the client_id",
                );
            } else {
                self.client_metadata_url(url, callback.as_deref(), cfg.route_prefix());
            }
        }
        if section.enabled {
            for (i, server) in cfg.tool_servers.iter().enumerate() {
                if server.id.starts_with("u-") {
                    self.invalid(
                        format!("toolServers[{i}].id"),
                        "starts with u-, which is how the ids of people's own servers begin while \
                         userToolServers.enabled is true: the two must never meet in <id>__<tool>",
                    );
                }
            }
        }
    }

    /// The orchestrator serves the Client ID Metadata Document at the path of `url`, so the path must
    /// be one nothing else is served at and the origin one the orchestrator is reached at (the
    /// origin of the OAuth callback, which the document lists as the redirect URI).
    ///
    /// Under a `server.basePath` other than `/` the document is served under it like every other
    /// route, so the path must start with it, and what follows it is held to the same reserved
    /// paths.
    fn client_metadata_url(&mut self, url: &str, callback: Option<&str>, prefix: &str) {
        let Ok(parsed) = Url::parse(url) else {
            return;
        };
        let path = if prefix.is_empty() {
            parsed.path()
        } else {
            match parsed.path().strip_prefix(prefix) {
                Some(rest) if rest.starts_with('/') && rest != "/" => rest,
                _ => {
                    self.invalid(
                        "userToolServers.oauth.clientMetadataUrl",
                        "its path must be under server.basePath, where the orchestrator serves \
                         every route but its probes, such as <basePath>/oauth/client-metadata.json",
                    );
                    return;
                }
            }
        };
        if let Some(prefix) = CLIENT_METADATA_RESERVED_PATHS
            .iter()
            .find(|p| path == **p || path.starts_with(&format!("{p}/")))
        {
            self.invalid(
                "userToolServers.oauth.clientMetadataUrl",
                format!(
                    "its path is under {prefix}, which the orchestrator or its edge serves \
                     already: pick another, such as /oauth/client-metadata.json"
                ),
            );
        }
        // with no callback known there is nothing to compare (when credentials are kept the rule
        // above has asked for one)
        match callback.and_then(|c| Url::parse(c).ok()) {
            None => {}
            Some(callback) if callback.origin() != parsed.origin() => self.invalid(
                "userToolServers.oauth.clientMetadataUrl",
                "must be on the origin of the OAuth callback (the orchestrator serves the \
                 document there, and the edge lets a GET of its path through): publish the \
                 document elsewhere yourself and leave this key out, or use the same origin",
            ),
            Some(_) => {}
        }
    }

    /// The rules of `secrets` that need no secret read: the store has its section and no other, ids
    /// are of a small alphabet and not repeated, `current` names a key; for OpenBao, an `https`
    /// address and a mount of the alphabet the adapter writes paths in.
    fn user_secrets(&mut self, section: &UserSecrets) {
        let store = section.store.as_str();
        let other = match section.store {
            SecretStoreKind::Pg => section.openbao.is_some().then_some("openbao"),
            SecretStoreKind::Openbao => section.pg.is_some().then_some("pg"),
        };
        if let Some(other) = other {
            self.invalid(
                format!("secrets.{other}"),
                format!("is not used with secrets.store {store}: leave it out"),
            );
        }
        match section.store {
            SecretStoreKind::Pg => self.user_secrets_pg(section),
            SecretStoreKind::Openbao => {
                let Some(bao) = &section.openbao else {
                    self.invalid(
                        "secrets.openbao",
                        "required when secrets.store is openbao: the server's address and the token",
                    );
                    return;
                };
                if !is_openbao_address(&bao.address) {
                    self.invalid(
                        "secrets.openbao.address",
                        "must be an https URL with a host, no credential, query or fragment: the \
                         token is sent with every call and never in the clear",
                    );
                }
                if !is_openbao_mount(&bao.mount) {
                    self.invalid(
                        "secrets.openbao.mount",
                        "is 1 to 128 characters of A-Z, a-z, 0-9, '.', '_', '-' and '/', not \
                         starting or ending with '/' and with no empty part",
                    );
                }
            }
        }
    }

    fn user_secrets_pg(&mut self, section: &UserSecrets) {
        let store = section.store.as_str();
        let Some(pg) = &section.pg else {
            self.invalid(
                format!("secrets.{store}"),
                format!("required when secrets.store is {store}"),
            );
            return;
        };
        for (i, key) in pg.keys.iter().enumerate() {
            let at = format!("secrets.pg.keys[{i}].id");
            if !is_key_id(&key.id) {
                self.invalid(
                    &at,
                    "a key id is 1 to 64 characters of A-Z, a-z, 0-9, '.', '_' and '-'",
                );
            } else if let Some(first) = pg.keys[..i].iter().position(|k| k.id == key.id) {
                self.invalid(&at, format!("is the same as secrets.pg.keys[{first}].id"));
            }
        }
        if !pg.keys.iter().any(|key| key.id == pg.current) {
            self.invalid("secrets.pg.current", "names no key of secrets.pg.keys");
        }
    }

    /// Resolves `secrets.openbao.token` (required, a secret) and reads `secrets.openbao.caFile`
    /// (when named). Nothing when the store is not `openbao`. An error names the key and never the
    /// value.
    fn user_secrets_openbao(&mut self, section: &UserSecrets) -> (Option<Secret>, Option<Secret>) {
        let Some(bao) = section
            .openbao
            .as_ref()
            .filter(|_| section.store == SecretStoreKind::Openbao)
        else {
            return (None, None);
        };
        let token = self.resolve(&bao.token, "secrets.openbao.token", true);
        let ca = bao.ca_file.as_ref().and_then(|file| {
            let secret = self.resolve(
                &SecretRef::File(file.clone()),
                "secrets.openbao.caFile",
                true,
            )?;
            if secret.expose().contains("-----BEGIN CERTIFICATE-----") {
                Some(secret)
            } else {
                self.invalid(
                    "secrets.openbao.caFile",
                    "the file holds no PEM certificate (-----BEGIN CERTIFICATE-----)",
                );
                None
            }
        });
        (token, ca)
    }

    /// The secrets of `person` (ADR 0064): the subject key, as long as a key (that it is nobody else's is
    /// [`own_keys`](Self::own_keys)'s), and each signing key, a PKCS#8 PEM block. A key that does not resolve is an
    /// error naming its reference; one that does and is no key says what a key is, never what it read.
    fn person_secrets(&mut self, person: &Person) -> (Option<Secret>, Vec<PersonSigningKeyValue>) {
        let subject = self.resolve(&person.subject_key, "person.subjectKey", true);
        if let Some(subject) = &subject {
            self.at_least(subject, "person.subjectKey");
        }
        let mut keys = Vec::new();
        for (i, key) in person.signing.keys.iter().enumerate() {
            let path = format!("person.signing.keys[{i}].key");
            let Some(secret) = self.resolve(&key.key, &path, true) else {
                continue;
            };
            let text = secret.expose().trim();
            if !(text.starts_with("-----BEGIN PRIVATE KEY-----")
                && text.ends_with("-----END PRIVATE KEY-----"))
            {
                self.invalid(
                    &path,
                    "the secret is not a PKCS#8 PEM private key: generate one with \
                     `openssl genpkey -algorithm ed25519`",
                );
            } else if keys
                .iter()
                .any(|k: &PersonSigningKeyValue| k.key.expose() == secret.expose())
            {
                self.invalid(
                    &path,
                    "is the same key as an earlier entry of person.signing.keys",
                );
            } else {
                keys.push(PersonSigningKeyValue {
                    id: key.id.clone(),
                    key: secret,
                });
            }
        }
        (subject, keys)
    }

    /// The lease keys of `person.agents` (ADR 0064, the last slice): each as long as a key; that it is the key
    /// of no other purpose and no other agent is [`own_keys`](Self::own_keys)'s. A key that does not resolve is
    /// an error naming its reference, never its text.
    fn person_lease_keys(&mut self, person: &Person) -> BTreeMap<String, Secret> {
        let mut keys: BTreeMap<String, Secret> = BTreeMap::new();
        for (agent, entry) in &person.agents {
            let Some(reference) = &entry.lease_key else {
                continue;
            };
            let at = format!("person.agents.{}.leaseKey", crate::tree::display_key(agent));
            let Some(secret) = self.resolve(reference, &at, true) else {
                continue;
            };
            self.at_least(&secret, &at);
            keys.insert(agent.clone(), secret);
        }
        keys
    }

    /// `person` (ADR 0064): the address, the ids and the lifetime. The keys are resolved with the
    /// secrets.
    fn person(&mut self, cfg: &Config, person: &Person) {
        if cfg.thread_tools.url.is_none() || cfg.thread_tools.secret.is_none() {
            self.invalid(
                "person",
                "needs threadTools.url and threadTools.secret: the keys are served on the thread-tools surface",
            );
        }
        if !is_base_url(&person.issuer) || person.issuer.ends_with('/') {
            self.invalid(
                "person.issuer",
                "expected an http:// or https:// URL with a host, without credentials, query, fragment or trailing slash",
            );
        }
        if !(MIN_PERSON_ASSERTION_TTL_SECS..=MAX_PERSON_ASSERTION_TTL_SECS)
            .contains(&person.assertion_ttl_secs)
        {
            self.invalid(
                "person.assertionTtlSecs",
                format!(
                    "expected {MIN_PERSON_ASSERTION_TTL_SECS} to {MAX_PERSON_ASSERTION_TTL_SECS} seconds"
                ),
            );
        }
        let keys = &person.signing.keys;
        if keys.is_empty() || keys.len() > MAX_PERSON_SIGNING_KEYS {
            self.invalid(
                "person.signing.keys",
                format!("expected 1 to {MAX_PERSON_SIGNING_KEYS} keys"),
            );
        }
        let mut seen = BTreeSet::new();
        for (i, key) in keys.iter().enumerate() {
            let at = format!("person.signing.keys[{i}].id");
            let well_formed = (1..=64).contains(&key.id.len())
                && key
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
            if !well_formed {
                self.invalid(
                    &at,
                    "expected 1 to 64 characters of A-Z, a-z, 0-9, `.`, `_` and `-`",
                );
            } else if !seen.insert(key.id.as_str()) {
                self.invalid(&at, "is used twice in person.signing.keys");
            }
        }
        if !keys.iter().any(|k| k.id == person.signing.current) {
            self.invalid(
                "person.signing.current",
                "names no key of person.signing.keys",
            );
        }
        for (id, agent) in &person.agents {
            if id.trim().is_empty() || id.trim() != id {
                self.invalid(
                    format!("person.agents.{id}"),
                    "the agent id is empty or has space around it",
                );
            }
            if agent.lease_key.is_some()
                && cfg.links.as_ref().and_then(|l| l.github.as_ref()).is_none()
            {
                self.invalid(
                    format!("person.agents.{id}.leaseKey"),
                    "needs links.github: a lease is of the token a person linked there",
                );
            }
            let mut claims = BTreeSet::new();
            for claim in &agent.claims {
                if !claims.insert(*claim) {
                    self.invalid(format!("person.agents.{id}.claims"), "lists a claim twice");
                }
            }
        }
    }

    /// `account.erase` (ADR 0098): how long the counts are kept, the note about the identity provider, and
    /// the name of the variable that holds the key of the pseudonym (read with the secrets).
    /// `signup` (issue #295): an invitation names an e-mail address and the person redeeming it is matched by
    /// their key, so the key must be the address. A deployment whose people are named by the provider's `sub`
    /// would lock out everybody who is not an operator, so the file is refused. `mode: verify` has no invitation,
    /// so it takes people under any name, and it is nothing without the hook it asks.
    fn signup(&mut self, cfg: &Config, signup: &Signup) {
        if !(1..=MAX_SIGNUP_INVITE_DAYS).contains(&signup.invite_days) {
            self.invalid(
                "signup.inviteDays",
                format!("expected 1 to {MAX_SIGNUP_INVITE_DAYS} days"),
            );
        }
        if let Some(hook) = &signup.hook {
            let url_ok = Url::parse(&hook.url).is_ok_and(|u| {
                u.scheme() == "https"
                    && u.host_str().is_some_and(|h| !h.is_empty())
                    && u.username().is_empty()
                    && u.password().is_none()
                    && u.fragment().is_none()
            });
            if !url_ok {
                self.invalid(
                    "signup.hook.url",
                    "expected an https URL with a host, no user name or password and no fragment",
                );
            }
            if !(MIN_SIGNUP_HOOK_TIMEOUT_MS..=MAX_SIGNUP_HOOK_TIMEOUT_MS).contains(&hook.timeout_ms)
            {
                self.invalid(
                    "signup.hook.timeoutMs",
                    format!(
                        "expected {MIN_SIGNUP_HOOK_TIMEOUT_MS} to {MAX_SIGNUP_HOOK_TIMEOUT_MS} milliseconds"
                    ),
                );
            }
        }
        match signup.mode {
            SignupMode::Verify if signup.hook.is_none() => self.invalid(
                "signup.hook",
                "is required with signup.mode verify: the hook is what says who may start a first run",
            ),
            SignupMode::InviteOnly if reads_sub(&cfg.auth) => self.invalid(
                "signup",
                "needs people named by their e-mail address: an invitation is for an address, and \
                 with auth.jwt.userClaim sub (or the edge) a person's key is never one",
            ),
            SignupMode::Verify | SignupMode::InviteOnly => {}
        }
    }

    /// `limits` (issue #282): every rule fits its resource (window, `onExceed`, `waitSecs`), names a role, group
    /// or person that exists, and is written once; the profiles hold rules for nobody in particular; names and
    /// sizes are bounded.
    fn limits(&mut self, cfg: &Config, limits: &Limits) {
        const MAX_RULES: usize = 200;
        const MAX_NAMED: usize = 50;
        const MAX_MEMBERS: usize = 1000;
        let name_ok = |name: &str| {
            (1..=64).contains(&name.len())
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        };
        let person_ok = |key: &str| {
            let chars = key.trim().chars().count();
            (1..=254).contains(&chars) && !key.chars().any(char::is_control)
        };
        let roles: Vec<&str> = match &cfg.auth.roles {
            None => vec!["user", "admin"],
            Some(roles) => roles.keys().map(String::as_str).collect(),
        };
        if limits.groups.len() > MAX_NAMED {
            self.invalid("limits.groups", format!("at most {MAX_NAMED} groups"));
        }
        for (name, members) in &limits.groups {
            let at = child("limits.groups", name);
            if !name_ok(name) {
                self.invalid(&at, NAME_RULE);
            }
            if members.len() > MAX_MEMBERS {
                self.invalid(&at, format!("at most {MAX_MEMBERS} people"));
            }
            let mut seen = std::collections::BTreeSet::new();
            for (i, key) in members.iter().enumerate() {
                if !person_ok(key) {
                    self.invalid(
                        format!("{at}[{i}]"),
                        "a person's key is 1 to 254 characters, with no control character",
                    );
                } else if !seen.insert(key.trim().to_lowercase()) {
                    self.invalid(
                        format!("{at}[{i}]"),
                        "a person is listed twice in the group",
                    );
                }
            }
        }
        if limits.profiles.len() > MAX_NAMED {
            self.invalid("limits.profiles", format!("at most {MAX_NAMED} profiles"));
        }
        for (name, rules) in &limits.profiles {
            let at = child("limits.profiles", name);
            if !name_ok(name) {
                self.invalid(&at, NAME_RULE);
            }
            if rules.len() > MAX_RULES {
                self.invalid(&at, format!("at most {MAX_RULES} rules"));
            }
            let mut seen = std::collections::BTreeSet::new();
            for (i, rule) in rules.iter().enumerate() {
                let key = format!("{at}[{i}]");
                if rule.applies_to.is_some() {
                    self.invalid(
                        format!("{key}.appliesTo"),
                        "not allowed in a profile: the person assigned the profile is the target",
                    );
                }
                self.limit_rule(&key, rule);
                if !seen.insert((format!("{:?}", rule.resource), format!("{:?}", rule.window))) {
                    self.invalid(
                        &key,
                        "a second rule for this resource and window in the profile",
                    );
                }
            }
        }
        if limits.rules.len() > MAX_RULES {
            self.invalid("limits.rules", format!("at most {MAX_RULES} rules"));
        }
        let mut seen = std::collections::BTreeSet::new();
        for (i, rule) in limits.rules.iter().enumerate() {
            let key = format!("limits.rules[{i}]");
            match &rule.applies_to {
                Some(LimitAppliesTo::Role(role)) if !roles.contains(&role.as_str()) => {
                    self.invalid(
                        format!("{key}.appliesTo.role"),
                        format!("not one of the roles ({})", roles.join(", ")),
                    );
                }
                Some(LimitAppliesTo::Group(group)) if !limits.groups.contains_key(group) => {
                    self.invalid(format!("{key}.appliesTo.group"), "not one of limits.groups");
                }
                Some(LimitAppliesTo::Person(person)) if !person_ok(person) => {
                    self.invalid(
                        format!("{key}.appliesTo.person"),
                        "a person's key is 1 to 254 characters, with no control character",
                    );
                }
                _ => {}
            }
            self.limit_rule(&key, rule);
            let target = match &rule.applies_to {
                None => String::new(),
                Some(LimitAppliesTo::Person(p)) => format!("person:{}", p.trim().to_lowercase()),
                Some(other) => format!("{other:?}"),
            };
            if !seen.insert((
                target,
                format!("{:?}", rule.resource),
                format!("{:?}", rule.window),
            )) {
                self.invalid(
                    &key,
                    "a second rule for this target, resource and window: write one, or give them \
                     different windows",
                );
            }
        }
    }

    /// One rule of `limits`: the window, the `onExceed` and the `waitSecs` fit the resource.
    fn limit_rule(&mut self, key: &str, rule: &LimitRule) {
        let windows: &[LimitWindow] = match rule.resource {
            LimitResource::RunsAtOnce
            | LimitResource::Threads
            | LimitResource::FileStorage
            | LimitResource::SandboxCpu
            | LimitResource::SandboxMemory => &[],
            LimitResource::Messages => &[LimitWindow::Minute, LimitWindow::Hour, LimitWindow::Day],
            LimitResource::Tokens => &[LimitWindow::Month],
            LimitResource::SandboxTime => &[LimitWindow::Day, LimitWindow::Month],
        };
        match (windows, rule.window) {
            ([], Some(_)) => self.invalid(
                format!("{key}.window"),
                "runsAtOnce, threads and fileStorage have no window: each counts what the person holds now",
            ),
            (allowed, None) if !allowed.is_empty() => self.invalid(
                format!("{key}.window"),
                "this resource needs a window: messages takes minute, hour or day; tokens takes month; sandboxTime takes day or month",
            ),
            (allowed, Some(window)) if !allowed.is_empty() && !allowed.contains(&window) => {
                self.invalid(
                    format!("{key}.window"),
                    "messages takes minute, hour or day; tokens takes month; sandboxTime takes day or month",
                );
            }
            _ => {}
        }
        if rule.max == 0 {
            self.invalid(format!("{key}.max"), "at least 1");
        }
        let on_exceed = rule.on_exceed.unwrap_or(LimitOnExceed::Refuse);
        let allowed: &[LimitOnExceed] = match rule.resource {
            LimitResource::RunsAtOnce => &[LimitOnExceed::Refuse, LimitOnExceed::Queue],
            LimitResource::Messages | LimitResource::Tokens => {
                &[LimitOnExceed::Refuse, LimitOnExceed::Pause]
            }
            LimitResource::Threads
            | LimitResource::FileStorage
            | LimitResource::SandboxCpu
            | LimitResource::SandboxMemory
            | LimitResource::SandboxTime => &[LimitOnExceed::Refuse],
        };
        if !allowed.contains(&on_exceed) {
            self.invalid(
                format!("{key}.onExceed"),
                "runsAtOnce takes refuse or queue; messages and tokens take refuse or pause; threads, \
                 fileStorage, sandboxCpu, sandboxMemory and sandboxTime take refuse",
            );
        }
        match (on_exceed, rule.wait_secs) {
            (LimitOnExceed::Queue, Some(0)) => {
                self.invalid(format!("{key}.waitSecs"), "at least 1")
            }
            (LimitOnExceed::Queue, _) | (_, None) => {}
            (_, Some(_)) => self.invalid(
                format!("{key}.waitSecs"),
                "only with onExceed: queue: it would silently do nothing",
            ),
        }
    }

    fn account_erase(&mut self, erase: &AccountErase) {
        if !(1..=MAX_ACCOUNT_KEEP_DAYS).contains(&erase.keep_days) {
            self.invalid(
                "account.erase.keepDays",
                format!(
                    "expected 1 to {MAX_ACCOUNT_KEEP_DAYS} days: 0 is not a value, and the counts of an erased person are not kept for ever"
                ),
            );
        }
        if erase.identity_note.chars().count() > MAX_IDENTITY_NOTE_CHARS
            || erase.identity_note.chars().any(char::is_control)
        {
            self.invalid(
                "account.erase.identityNote",
                format!("expected at most {MAX_IDENTITY_NOTE_CHARS} characters of plain text, none a control character"),
            );
        }
        let name = &erase.pseudonym_key_env;
        let is_name = !name.is_empty()
            && name.len() <= 128
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !name.starts_with(|c: char| c.is_ascii_digit());
        if !is_name {
            self.invalid(
                "account.erase.pseudonymKeyEnv",
                "expected the name of an environment variable: letters, digits and underscores, not starting with a digit",
            );
        }
    }

    /// `push` (ADR 0077): it needs the store that seals the addresses, at least one channel and, for Web
    /// Push, a contact subject. The keys are resolved with the secrets.
    fn push(&mut self, cfg: &Config, push: &Push) {
        if cfg.secrets.is_none() {
            self.invalid(
                "push",
                "needs the secrets section: the addresses of the devices are kept sealed there",
            );
        }
        let Some(web) = &push.web_push else {
            self.invalid(
                "push",
                "names no channel: set push.webPush (the only channel there is)",
            );
            return;
        };
        let subject = &web.subject;
        let well_formed = (subject.starts_with("mailto:") || subject.starts_with("https://"))
            && subject.len() > "mailto:".len()
            && subject.chars().count() <= MAX_VAPID_SUBJECT_CHARS
            && !subject.chars().any(|c| c.is_control() || c == '"');
        if !well_formed {
            self.invalid(
                "push.webPush.subject",
                format!(
                    "expected a mailto: or https: URI of at most {MAX_VAPID_SUBJECT_CHARS} characters, \
                     none a control character or a double quote"
                ),
            );
        }
        self.push_test_only(cfg, web);
    }

    /// `push.webPush.testOnly` and `push.webPush.testOnlyEgressAllow`: the allowance that lets the local stack's
    /// mock push service pass the egress guard (ADR 0046). It is read only when the flag says the process is a
    /// development or test stack, and never in production.
    fn push_test_only(&mut self, cfg: &Config, web: &PushWebPush) {
        let production = cfg.server.environment == Environment::Production;
        if web.test_only && production {
            self.invalid(
                "push.webPush.testOnly",
                "refused when server.environment is production: it is for a development or test stack only",
            );
        }
        if web.test_only_egress_allow.is_empty() {
            return;
        }
        if !web.test_only {
            self.invalid(
                "push.webPush.testOnlyEgressAllow",
                "needs push.webPush.testOnly: true, the explicit flag that says this is a development or test stack",
            );
        }
        for host in &web.test_only_egress_allow {
            if !is_plain_host_name(host) {
                self.invalid(
                    "push.webPush.testOnlyEgressAllow",
                    "expected exact lower-case host names (`mock-push`): no address, no `*.` entry, no port, no scheme",
                );
                break;
            }
        }
    }

    /// The secrets of `push` (ADR 0077): the key of the address digests, as long as a key (that it is nobody
    /// else's is [`own_keys`](Self::own_keys)'s), and the VAPID private key, 32 octets as base64url. A key that does not resolve is an
    /// error naming its reference; one that does and is no key says what a key is, never what it read.
    fn push_secrets(&mut self, push: &Push) -> (Option<Secret>, Option<Secret>) {
        let address = self.resolve(&push.address_key, "push.addressKey", true);
        if let Some(address) = &address {
            self.at_least(address, "push.addressKey");
        }
        let vapid = push.web_push.as_ref().and_then(|web| {
            let path = "push.webPush.vapidPrivateKey";
            let secret = self.resolve(&web.vapid_private_key, path, true)?;
            let text = secret.expose().trim().trim_end_matches('=');
            let base64url = text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
            // 32 octets are 43 characters of base64url without padding
            if !(base64url && text.len() == 43) {
                self.invalid(
                    path,
                    "the secret is not a VAPID private key: 32 octets as base64url without padding \
                     (`npx web-push generate-vapid-keys` prints one)",
                );
                return None;
            }
            if address
                .as_ref()
                .is_some_and(|a| a.expose() == secret.expose())
            {
                self.invalid(path, "is the same as push.addressKey");
            }
            Some(secret)
        });
        (address, vapid)
    }

    /// `links.github.leaseRateLimit`: the Redis goes with the `redis` backend and with no other. Its URL is read, and
    /// checked as a `redis` or `rediss` URL, by the secrets pass.
    fn lease_rate_limit(&mut self, limit: &LeaseRateLimit) {
        let at = "links.github.leaseRateLimit";
        match (limit.backend, &limit.redis) {
            (LeaseRateLimitBackend::Redis, None) => self.invalid(
                format!("{at}.redis"),
                "required with backend `redis`: name the URL of the Redis",
            ),
            (LeaseRateLimitBackend::Memory | LeaseRateLimitBackend::Postgres, Some(_)) => self
                .invalid(
                    format!("{at}.redis"),
                    "only with backend `redis`: take it out, or set the backend",
                ),
            _ => {}
        }
        let Some(redis) = &limit.redis else {
            return;
        };
        self.limit_redis_shape(at, &redis.prefix, redis.ca_file.as_deref());
    }

    /// `sharing.rateLimit`: the Redis goes with the `redis` backend and with no other, as for the lease routes.
    fn sharing_rate_limit(&mut self, limit: &SharingRateLimit) {
        let at = "sharing.rateLimit";
        match (limit.backend, &limit.redis) {
            (SharingRateLimitBackend::Redis, None) => self.invalid(
                format!("{at}.redis"),
                "required with backend `redis`: name the URL of the Redis",
            ),
            (SharingRateLimitBackend::Memory | SharingRateLimitBackend::Postgres, Some(_)) => self
                .invalid(
                    format!("{at}.redis"),
                    "only with backend `redis`: take it out, or set the backend",
                ),
            _ => {}
        }
        let Some(redis) = &limit.redis else {
            return;
        };
        self.limit_redis_shape(at, &redis.prefix, redis.ca_file.as_deref());
    }

    /// The prefix and the CA file of a rate limit's Redis (`{at}.redis`).
    fn limit_redis_shape(&mut self, at: &str, prefix: &str, ca_file: Option<&str>) {
        if prefix.is_empty()
            || prefix.len() > 100
            || prefix
                .contains(|c: char| c.is_whitespace() || c.is_control() || c == '{' || c == '}')
        {
            self.invalid(
                format!("{at}.redis.prefix"),
                "1 to 100 characters with no space, control character or brace, like `orchestrator:lease:`",
            );
        }
        if ca_file.is_some_and(|p| p.trim().is_empty()) {
            self.invalid(
                format!("{at}.redis.caFile"),
                "an empty path: name the PEM file or leave the key out",
            );
        }
    }

    /// `links` (ADR 0064): GitHub needs the store that seals the tokens, a client id, the two addresses
    /// of GitHub and the pages the browser may come back to. The client secret is resolved with the
    /// secrets.
    fn links(&mut self, cfg: &Config, links: &Links) {
        let Some(github) = &links.github else {
            return;
        };
        if cfg.secrets.is_none() {
            self.invalid(
                "links",
                "needs the secrets section: the tokens of a linked account are kept sealed there",
            );
        }
        let id = &github.client_id;
        if !(1..=128).contains(&id.len()) || id.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            self.invalid(
                "links.github.clientId",
                "expected 1 to 128 characters, none a space or a control character",
            );
        }
        for (key, url) in [
            ("links.github.webUrl", &github.web_url),
            ("links.github.apiUrl", &github.api_url),
        ] {
            if !is_base_url(url) || url.ends_with('/') {
                self.invalid(
                    key,
                    "expected an http:// or https:// URL with a host, without credentials, query, fragment or trailing slash",
                );
            }
        }
        if !(MIN_GITHUB_LEASE_TTL_SECS..=MAX_GITHUB_LEASE_TTL_SECS).contains(&github.lease_ttl_secs)
        {
            self.invalid(
                "links.github.leaseTtlSecs",
                format!(
                    "expected {MIN_GITHUB_LEASE_TTL_SECS} to {MAX_GITHUB_LEASE_TTL_SECS} seconds"
                ),
            );
        }
        if github.lease_renew_max_secs > MAX_GITHUB_LEASE_RENEW_SECS {
            self.invalid(
                "links.github.leaseRenewMaxSecs",
                format!("expected 0 to {MAX_GITHUB_LEASE_RENEW_SECS} seconds"),
            );
        }
        if !(MIN_GITHUB_LEASE_RATE_PER_MINUTE..=MAX_GITHUB_LEASE_RATE_PER_MINUTE)
            .contains(&github.lease_rate_per_minute)
        {
            self.invalid(
                "links.github.leaseRatePerMinute",
                format!(
                    "expected {MIN_GITHUB_LEASE_RATE_PER_MINUTE} to {MAX_GITHUB_LEASE_RATE_PER_MINUTE} requests a minute"
                ),
            );
        }
        self.lease_rate_limit(&github.lease_rate_limit);
        let uris = &github.redirect_uris;
        if uris.is_empty() || uris.len() > MAX_LINK_REDIRECT_URIS {
            self.invalid(
                "links.github.redirectUris",
                format!("expected 1 to {MAX_LINK_REDIRECT_URIS} addresses"),
            );
        }
        for (i, uri) in uris.iter().enumerate() {
            let at = format!("links.github.redirectUris[{i}]");
            if !is_redirect_uri(uri) {
                self.invalid(
                    &at,
                    "expected an https URL, or an http URL on 127.0.0.1 or [::1] with a port, with no credentials or fragment",
                );
            } else if uris[..i].contains(uri) {
                self.invalid(&at, "is listed twice");
            }
        }
    }

    /// Resolves the keys of `secrets.pg`: each is 64 hexadecimal characters. A key that does not
    /// resolve is an error naming its reference; one that does and is not a key is an error that
    /// says what a key is, and never what it read.
    fn user_secret_keys(&mut self, section: &UserSecrets) -> Vec<UserSecretKeyValue> {
        let Some(pg) = &section.pg else {
            return Vec::new();
        };
        let mut keys = Vec::new();
        for (i, key) in pg.keys.iter().enumerate() {
            let path = format!("secrets.pg.keys[{i}].key");
            let Some(secret) = self.resolve(&key.key, &path, true) else {
                continue;
            };
            if !is_hex_key(secret.expose()) {
                self.invalid(
                    &path,
                    "the secret is not 64 hexadecimal characters (32 bytes): generate one with \
                     `openssl rand -hex 32`",
                );
            } else if is_zero_key(secret.expose()) {
                self.invalid(
                    &path,
                    "the secret is all zero bytes, which is no key: generate one with \
                     `openssl rand -hex 32`",
                );
            } else {
                keys.push(UserSecretKeyValue {
                    id: key.id.clone(),
                    key: secret,
                });
            }
        }
        keys
    }

    /// `database.url` and `database.directUrl`, resolved. The direct URL must not be the text of the
    /// pooled one: the file would say two endpoints and mean one, and every migration would go through
    /// the pooler it was meant to avoid. The error names the key and carries no value.
    fn database(&mut self, database: &Database) -> (Option<Secret>, Option<Secret>) {
        let url = self.resolve(&database.url, "database.url", true);
        let direct = self.optional(&database.direct_url, "database.directUrl");
        if let (Some(url), Some(direct)) = (&url, &direct)
            && url.expose() == direct.expose()
        {
            self.invalid(
                "database.directUrl",
                "is the same as database.url: leave it out when there is no pooler in front of the database",
            );
        }
        (url, direct)
    }

    /// The rules between the pool's keys: the alias and `pool.maxConnections` say one number, and
    /// the minimum is not above the size.
    fn database_pool(&mut self, database: &Database) {
        if let (Some(alias), Some(new)) = (database.max_connections, database.pool.max_connections)
            && alias != new
        {
            self.invalid(
                "database.maxConnections",
                "is the alias of database.pool.maxConnections and says another number: set one of them",
            );
        }
        let values = database.pool_values();
        if values.min_connections > values.max_connections {
            self.invalid(
                "database.pool.minConnections",
                format!(
                    "must be at most database.pool.maxConnections ({})",
                    values.max_connections
                ),
            );
        }
    }

    fn optional(&mut self, reference: &Option<SecretRef>, path: &str) -> Option<Secret> {
        reference.as_ref().and_then(|r| self.resolve(r, path, true))
    }

    /// The secrets of a webhook. A reference that cannot be resolved is an error only when the
    /// route is mounted; one that can be is checked either way.
    fn list(&mut self, references: &[SecretRef], path: &str, mounted: bool) -> Vec<Secret> {
        let mut secrets = Vec::new();
        for (i, reference) in references.iter().enumerate() {
            let at = format!("{path}[{i}]");
            if let Some(secret) = self.resolve(reference, &at, mounted) {
                self.at_least(&secret, &at);
                secrets.push(secret);
            }
        }
        secrets
    }

    fn at_least(&mut self, secret: &Secret, path: &str) {
        if secret.expose().len() < MIN_SECRET_BYTES {
            self.invalid(
                path,
                format!(
                    "the secret is shorter than {MIN_SECRET_BYTES} bytes (generate one with \
                     `openssl rand -hex 32`)"
                ),
            );
        }
    }

    /// Reads the prompts of the tasks: inline text as it is, a file through the resolver. Each is
    /// UTF-8 and, with the space around it cut, 1 to [`MAX_PROMPT_BYTES`] bytes. An error names
    /// the key and, for a file, its path; never the text.
    fn prompts(&mut self, cfg: &Config) -> Prompts {
        let title = cfg.tasks.title.as_ref().and_then(|t| t.system.as_ref());
        let description = cfg
            .tasks
            .description
            .as_ref()
            .and_then(|t| t.system.as_ref());
        let suggestions = cfg
            .tasks
            .suggestions
            .as_ref()
            .and_then(|t| t.system.as_ref());
        Prompts {
            title: title.and_then(|p| self.prompt(p, "tasks.title.system")),
            description: description.and_then(|p| self.prompt(p, "tasks.description.system")),
            suggestions: suggestions.and_then(|p| self.prompt(p, "tasks.suggestions.system")),
        }
    }

    fn prompt(&mut self, prompt: &Prompt, path: &str) -> Option<String> {
        let (text, from) = match prompt {
            Prompt::Inline(text) => (text.clone(), "the prompt".to_owned()),
            Prompt::File(file) => {
                if file.trim().is_empty() {
                    self.invalid(path, "`file` must name a file");
                    return None;
                }
                match self.resolver.read_file(&join(self.base_dir, file)) {
                    Ok(text) => (text, format!("the file {file}")),
                    Err(_) => {
                        self.invalid(path, format!("the file {file} cannot be read"));
                        return None;
                    }
                }
            }
        };
        let text = text.trim();
        if text.is_empty() {
            self.invalid(path, format!("{from} is empty"));
            return None;
        }
        if text.len() > MAX_PROMPT_BYTES {
            self.invalid(path, format!("{from} is larger than 4 KiB"));
            return None;
        }
        Some(text.to_owned())
    }

    /// Reads one reference. Whatever is wrong is an error naming the key and the variable or
    /// the path, when `required`; never a value.
    fn resolve(&mut self, reference: &SecretRef, path: &str, required: bool) -> Option<Secret> {
        let outcome = match reference {
            SecretRef::Env(name) => self.env_value(name),
            SecretRef::File(file) => self.file_value(file),
        };
        match outcome {
            Ok(value) => Some(Secret::new(reference.clone(), value)),
            Err(message) => {
                if required {
                    self.errors
                        .push(ConfigError::new(path, ErrorKind::Unresolved(message)));
                }
                None
            }
        }
    }

    fn env_value(&self, name: &str) -> Result<String, String> {
        if name.trim().is_empty() || name.contains(['=', '\0']) {
            return Err("`env` must name an environment variable".to_owned());
        }
        match self.resolver.env(name).map(|v| v.trim().to_owned()) {
            Some(value) if !value.is_empty() => Ok(value),
            _ => Err(format!("the environment variable {name} is unset or empty")),
        }
    }

    fn file_value(&self, file: &str) -> Result<String, String> {
        if file.trim().is_empty() {
            return Err("`file` must name a file".to_owned());
        }
        let text = self
            .resolver
            .read_file(&join(self.base_dir, file))
            .map_err(|_| format!("the file {file} cannot be read"))?;
        if text.len() > MAX_SECRET_FILE_BYTES {
            return Err(format!("the file {file} is larger than 64 KiB"));
        }
        let text = text
            .strip_suffix("\r\n")
            .or_else(|| text.strip_suffix('\n'))
            .unwrap_or(&text);
        if text.is_empty() {
            return Err(format!("the file {file} is empty"));
        }
        Ok(text.to_owned())
    }
}

/// The address of `secrets.openbao`: `https`, a host, no credential, query or fragment.
fn is_openbao_address(raw: &str) -> bool {
    raw.len() <= 2048
        && Url::parse(raw).is_ok_and(|u| {
            u.scheme() == "https"
                && u.host().is_some()
                && u.port() != Some(0)
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
        })
}

/// The mount of `secrets.openbao`: parts of `A-Z a-z 0-9 . _ -` joined by single `/`, 1 to 128
/// characters, neither `.` nor `..` as a part.
fn is_openbao_mount(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= 128
        && raw.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        })
}

/// A key id of `secrets.pg.keys`: 1 to 64 characters of `A-Z a-z 0-9 . _ -`.
fn is_key_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// A key as `openssl rand -hex 32` writes it: 64 hexadecimal characters, white space around them
/// cut.
fn is_hex_key(key: &str) -> bool {
    let key = key.trim();
    key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether a key that [`is_hex_key`] is 32 zero bytes: a template's placeholder or an empty buffer,
/// not something a generator makes. (`orch-secrets-pg` refuses it too.)
fn is_zero_key(key: &str) -> bool {
    key.trim().bytes().all(|b| b == b'0')
}

/// An entry of `userToolServers.egress.allow` or `deny`: what `orch_ports::HostPattern` reads, so
/// that a file that passes here is a file the binary can build the egress policy from. A host name
/// (`mcp.example.com`), an address in the standard library's strict form (`203.0.113.7`,
/// `2001:db8::7` or `[2001:db8::7]`) or `*.` and a domain. (`orch-config` depends on no other crate
/// of the workspace; the binary's tests hold the two to the same answers.)
fn is_host_pattern(text: &str) -> bool {
    // a name the guard can compare: lower case ASCII (the URL parser makes it so), letters, digits,
    // `-` and `_` in labels of 1 to 63 bytes, at most 253 bytes, one trailing dot ignored
    let is_name = |name: &str| {
        let name = name.strip_suffix('.').unwrap_or(name);
        !name.is_empty()
            && name.len() <= 253
            && name.split('.').all(|label| {
                (1..=63).contains(&label.len())
                    && label.bytes().all(|b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_'
                    })
            })
    };
    if let Some(domain) = text.strip_prefix("*.") {
        return matches!(Host::parse(domain), Ok(Host::Domain(name)) if is_name(&name));
    }
    let bare = text
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(text);
    if bare.parse::<Ipv6Addr>().is_ok() || text.parse::<Ipv4Addr>().is_ok() {
        return true;
    }
    // an address in a spelling only the URL parser reads (octal, hex, decimal, short) is no pattern
    matches!(Host::parse(text), Ok(Host::Domain(name)) if is_name(&name))
}

/// The longest interface language tag `ui.languages` accepts, in bytes: the bound BCP 47 (RFC
/// 5646 section 4.4.1) asks an implementation to accept, the same as the core's `MAX_LOCALE_LEN`.
const MAX_LOCALE_TAG_LEN: usize = 35;

/// Whether `tag` is a language tag the **interface** can offer: a language of two to eight ASCII
/// letters, an optional script of four letters, an optional region of two letters or three digits,
/// and nothing else, at most [`MAX_LOCALE_TAG_LEN`] bytes.
///
/// This is deliberately **narrower** than `orch_core`'s `locale::well_formed`, which stays the source
/// of truth for the tag a **message** carries (`locale/v1`, ADR 0085) and also takes extlangs,
/// variants, extensions and a private-use part. `ui.languages` is the list the **web's picker
/// offers**, and the client sends only the narrower shape (a tag it would not send would be a 400
/// that holds the person's message back: `web/src/features/locale/lib/locale.ts`). Holding the list
/// to the client's rule means an operator who names `de-CH-1901` is refused at startup, rather than
/// offering a language the picker cannot send.
fn is_locale_tag(tag: &str) -> bool {
    if tag.is_empty() || tag.len() > MAX_LOCALE_TAG_LEN {
        return false;
    }
    let parts: Vec<&str> = tag.split('-').collect();
    let alpha = |p: &str| p.bytes().all(|b| b.is_ascii_alphabetic());
    // language: 2 to 8 ASCII letters
    if !(2..=8).contains(&parts[0].len()) || !alpha(parts[0]) {
        return false;
    }
    let mut i = 1;
    // script: 4ALPHA
    if i < parts.len() && parts[i].len() == 4 && alpha(parts[i]) {
        i += 1;
    }
    // region: 2ALPHA or 3DIGIT
    if i < parts.len() {
        let p = parts[i];
        let region =
            (p.len() == 2 && alpha(p)) || (p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit()));
        if region {
            i += 1;
        }
    }
    i == parts.len()
}

/// The URL of the Client ID Metadata Document, as the broker takes it: `https`, a host, a path that
/// is not just `/` (the draft: the client identifier "MUST contain a path component"), no
/// fragment, no user information, at most 2 KiB.
fn is_client_metadata_url(raw: &str) -> bool {
    raw.len() <= 2048
        && Url::parse(raw).is_ok_and(|u| {
            u.scheme() == "https"
                && u.has_host()
                && u.path() != "/"
                && u.fragment().is_none()
                && u.username().is_empty()
                && u.password().is_none()
        })
}

/// The paths the orchestrator serves, or its edge sends elsewhere, that the Client ID Metadata
/// Document may not be served under: the API, the AG-UI routes, the MCP server, the thread tools,
/// the webhooks, the probes and the metrics, oauth2-proxy's own routes, and what the edge and the web
/// serve at the same origin (the edge's probe, the well-known documents, the web's pages, its
/// runtime configuration and its files). A test of the binary reads the chart's and the dev stack's
/// Caddyfiles and the web's routes, and fails when one of their paths is missing here.
pub const CLIENT_METADATA_RESERVED_PATHS: [&str; 38] = [
    // the orchestrator, and oauth2-proxy's own routes
    "/api",
    "/agui",
    // the chat API as CrateStack procedures (ADR 0125)
    "/rpc",
    "/public",
    "/mcp",
    "/thread-tools",
    "/webhooks",
    "/healthz",
    "/readyz",
    "/metrics",
    "/oauth2",
    // the edge's own (`/edge-healthz`) and the well-known documents the web serves (the mobile app
    // links)
    "/edge-healthz",
    "/.well-known",
    // the Platform API the edge serves for the admin area, and the admin area itself (ADR 0045)
    "/v1",
    "/admin",
    // the web: its pages, its runtime configuration, its files and the static export's own
    "/config.json",
    "/s",
    "/auth",
    "/signed-in",
    "/threads",
    "/usage",
    "/tools",
    "/prompts",
    "/schedules",
    "/keys",
    "/links",
    "/teams",
    "/_next",
    "/_not-found",
    "/brand",
    "/404.html",
    "/index.html",
    "/favicon.ico",
    "/icon.svg",
    "/apple-icon.png",
    "/manifest.webmanifest",
    // the web push client (N9): its settings page and its service worker
    "/notifications",
    "/push-sw.js",
];

/// The address the browser comes back to after an authorization: what `orch_ports::RedirectUri`
/// takes (this crate depends on no other of the workspace; the binary's tests hold the two to the
/// same answers), and, in production, `https` only. `https`, or `http` on `127.0.0.1` or `[::1]`
/// (not the name `localhost`, which a name server can point elsewhere); a host; a port that is not 0;
/// no user information, query or fragment; at most 2 KiB.
fn is_oauth_callback_url(raw: &str, production: bool) -> bool {
    raw.len() <= 2048
        && Url::parse(raw).is_ok_and(|u| {
            let scheme_and_host = match (u.scheme(), u.host()) {
                ("https", Some(_)) => true,
                ("http", Some(Host::Ipv4(ip))) => !production && ip == Ipv4Addr::LOCALHOST,
                ("http", Some(Host::Ipv6(ip))) => !production && ip == Ipv6Addr::LOCALHOST,
                _ => false,
            };
            scheme_and_host
                && u.port() != Some(0)
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
        })
}

/// Whether `raw` has the path the orchestrator serves the OAuth callback at, `served`
/// (`server.basePath` and [`OAUTH_CALLBACK_PATH`]), once it is read: the path the broker sends as
/// the `redirect_uri`, and the one the router matches (exactly: no trailing slash, no case folding,
/// no decoded `%2F`).
fn has_callback_path(raw: &str, served: &str) -> bool {
    Url::parse(raw).is_ok_and(|u| u.path() == served)
}

/// `server.basePath`: `/`, or `/` and segments of RFC 3986's unreserved characters (letters,
/// digits, `-`, `.`, `_`, `~`) joined by `/`, none empty, `.` or `..`, at most 256 bytes. So it has
/// no trailing slash, no `//`, nothing a URL normalises (a dot segment, a percent-encoding) and no
/// query or fragment: the router matches it byte for byte.
fn is_base_path(raw: &str) -> bool {
    if raw == "/" {
        return true;
    }
    let Some(rest) = raw.strip_prefix('/') else {
        return false;
    };
    raw.len() <= 256
        && rest.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
        })
}

/// A tool server's id: `^[a-z0-9][a-z0-9-]{0,30}$`.
fn is_server_id(id: &str) -> bool {
    let mut bytes = id.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    id.len() <= 31
        && (first.is_ascii_lowercase() || first.is_ascii_digit())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// An upstream tool name the relay can expose: `^[A-Za-z0-9_-]{1,64}$`, not starting with `_`.
fn is_tool_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && !name.starts_with('_')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A header name a client can send: an HTTP token of letters, digits and `-`.
fn is_header_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// A header value: visible ASCII, space and tab, nothing that ends a line.
fn is_header_value(value: &str) -> bool {
    value
        .bytes()
        .all(|b| b == b'\t' || (0x20..0x7f).contains(&b))
}

/// An icon: `data:image/(svg+xml|png|webp);base64,<base64>`, at most [`MAX_ICON_BYTES`] bytes.
fn is_icon(icon: &str) -> bool {
    let Some(rest) = icon.strip_prefix("data:image/") else {
        return false;
    };
    let Some((kind, data)) = rest.split_once(";base64,") else {
        return false;
    };
    icon.len() <= MAX_ICON_BYTES
        && matches!(kind, "svg+xml" | "png" | "webp")
        && !data.is_empty()
        && data.len() % 4 == 0
        && data
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
        && data.trim_end_matches('=').len() + 2 >= data.len()
        && !data.trim_end_matches('=').contains('=')
}

/// What `usage.prices.models[].provider` and `model` look like: a label the ledger holds (the
/// rule of a usage report's labels, `orch_core::MAX_USAGE_LABEL_BYTES`).
const USAGE_LABEL_EXPECTED: &str = "expected a name of 1 to 128 bytes with no control character (leave a provider out rather than empty)";

fn is_usage_label(label: &str) -> bool {
    !label.trim().is_empty() && label.len() <= 128 && !label.chars().any(char::is_control)
}

/// An ISO 4217 shaped code: exactly three upper-case ASCII letters.
fn is_currency(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase())
}

fn is_slug(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Whether every person's id is the identity provider's `sub` (ADR 0108): a mode that reads tokens
/// only, and `auth.jwt.userClaim: sub`. A mode that also reads the identity header gives some
/// people an e-mail for an id. What the meter and a `provisioner` section are held to.
const NAME_RULE: &str = "a name is 1 to 64 characters: lower-case letters, digits, `-` and `_`";

fn reads_sub(auth: &Auth) -> bool {
    !auth.mode.reads_header()
        && (auth.mode == AuthMode::Edge
            || auth
                .jwt
                .as_ref()
                .is_some_and(|jwt| jwt.user_claim.trim() == "sub"))
}

/// An agent id, the rule of `orch_core::is_valid_agent_id` (this crate depends on no core crate):
/// lower-case letters, digits and `-`, at most 63 bytes, starting with a letter or a digit.
fn is_agent_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id.len() <= 63
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// An S3 bucket name as the services take it: 3 to 63 characters of `a-z`, `0-9`, `-` and `.`,
/// starting and ending with a letter or a digit.
fn is_bucket_name(name: &str) -> bool {
    let edge = |b: Option<&u8>| b.is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    (3..=63).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
        && edge(name.as_bytes().first())
        && edge(name.as_bytes().last())
}

/// A key prefix: letters, digits, `.`, `_`, `-` and `/`, something besides `/`, no `..` part, at
/// most 128 characters.
fn is_key_prefix(prefix: &str) -> bool {
    prefix.bytes().any(|b| b != b'/')
        && prefix.len() <= 128
        && prefix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/'))
        && !prefix.split('/').any(|part| part == "..")
}

/// `http` or `https` with a host.
fn is_http_url(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
}

/// `http` or `https` with a host, and no user name or password.
/// A URL whose host is a cluster-local name: `<service>.<namespace>.svc` or
/// `<service>.<namespace>.svc.cluster.local` (at least a service and a namespace label), or a
/// loopback address. Anything else, another IP address or a public name included, is not.
fn is_cluster_local_url(raw: &str) -> bool {
    let Ok(u) = Url::parse(raw.trim()) else {
        return false;
    };
    match u.host() {
        Some(Host::Domain(d)) => {
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            d.strip_suffix(".svc.cluster.local")
                .or_else(|| d.strip_suffix(".svc"))
                .is_some_and(|n| {
                    let labels: Vec<&str> = n.split('.').collect();
                    labels.len() >= 2
                        && labels.iter().all(|l| {
                            !l.is_empty()
                                && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                        })
                })
        }
        Some(Host::Ipv4(a)) => a.is_loopback(),
        Some(Host::Ipv6(a)) => a.is_loopback(),
        None => false,
    }
}

/// The documents of shared projects, when the file has some.
fn project_documents_of(cfg: &Config) -> Option<&crate::ProjectDocuments> {
    cfg.projects.as_ref()?.documents.as_ref()
}

fn is_plain_http_url(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
    })
}

/// An origin: `http(s)://host[:port]`, no credentials, path, query or fragment.
fn is_origin(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
            && u.path() == "/"
            && u.query().is_none()
            && u.fragment().is_none()
    })
}

/// An `http(s)` origin written as it is compared: exactly its own ASCII serialisation (RFC 6454),
/// so lower case, no default port, no credentials, path, query, fragment or trailing slash.
fn is_normal_origin(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https") && raw == u.origin().ascii_serialization()
    })
}

/// Whether an origin is `http://` and not `https://`.
fn is_plain_http_origin(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|u| u.scheme() == "http")
}

/// Whether an origin's host is this machine: `localhost`, `127.0.0.1`, `[::1]`.
fn is_loopback_origin(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|u| match u.host() {
        Some(Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    })
}

/// An entry of `server.cors.allowedOrigins`: exactly what a browser sends as `Origin` for a page of
/// that origin, `scheme://host[:port]`, any scheme (an app's own, `tauri`, included), never `*` or
/// `null`.
fn is_cors_origin(raw: &str) -> bool {
    // `*` is a host code point the URL standard allows, and a wildcard to a reader: refused anywhere
    if raw.ends_with('/') || raw.trim() != raw || raw.contains('*') {
        return false;
    }
    Url::parse(raw).is_ok_and(|u| {
        u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
            && matches!(u.path(), "" | "/")
            && u.query().is_none()
            && u.fragment().is_none()
            && !raw[u.scheme().len()..]
                .trim_start_matches("://")
                .contains('/')
            // an http(s) origin as a browser sends it: lower case, no default port, the host in ASCII
            // (`HTTPS://X`, `https://x:443` or an IDN would never match a request's `Origin`)
            && (!matches!(u.scheme(), "http" | "https") || raw == u.origin().ascii_serialization())
    })
}

/// Whether an origin is of this machine: a loopback host, or a name under `.localhost` (RFC 6761).
fn is_local_origin(raw: &str) -> bool {
    is_loopback_origin(raw)
        || Url::parse(raw).is_ok_and(|u| {
            matches!(u.host(), Some(Host::Domain(name)) if name.to_ascii_lowercase().ends_with(".localhost"))
        })
}

/// A scope (RFC 6749 section 3.3): one or more scope tokens, each of printable ASCII but `"` and `\`,
/// separated by single spaces.
fn is_scope(raw: &str) -> bool {
    !raw.is_empty()
        && raw.split(' ').all(|token| {
            !token.is_empty()
                && token
                    .bytes()
                    .all(|b| b == 0x21 || (0x23..=0x5B).contains(&b) || (0x5D..=0x7E).contains(&b))
        })
}

/// An entry of `mcp.allowedOrigins`: an origin, written without a trailing slash.
fn is_allowed_origin(raw: &str) -> bool {
    is_origin(raw) && !raw.ends_with('/')
}

/// The base URL of the thread tools: an http(s) URL with a host, optionally a port and a path
/// prefix, and no credentials, query or fragment.
/// A redirect address of a client (ADR 0046's `RedirectUri` rule, which the port checks again): `https`, or
/// `http` on a loopback IP literal with a port; a host, no credentials, no fragment, at most 2 KiB.
fn is_redirect_uri(raw: &str) -> bool {
    if raw.len() > 2048 {
        return false;
    }
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    let loopback = match url.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    };
    let scheme_ok = match url.scheme() {
        "https" => true,
        "http" => loopback && url.port().is_some_and(|p| p != 0),
        _ => false,
    };
    scheme_ok
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
}

fn is_base_url(raw: &str) -> bool {
    Url::parse(raw.trim()).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
            && u.query().is_none()
            && u.fragment().is_none()
    })
}

/// A `Host` header value: a name or an address, with or without a port. The binary checks it
/// again with the HTTP library's own parser; this is the part that does not need one.
fn is_authority(host: &str) -> bool {
    if host.is_empty() || host.contains(['@', '*', '/', '?', '#', ' ', '\\']) {
        return false;
    }
    let (name, port) = match host.rsplit_once(':') {
        // An IPv6 literal has colons inside brackets; its port, if any, follows the bracket.
        Some((name, port)) if !port.contains(']') => (name, Some(port)),
        _ => (host, None),
    };
    if name.is_empty() || name.contains("://") {
        return false;
    }
    match port {
        None => true,
        Some(port) => !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()),
    }
}

/// The platform's own bounds for `spec.scaling.idleTimeout`: `^[1-9][0-9]*[smh]$`, from 1 minute to 24
/// hours inclusive.
fn idle_timeout_ok(text: &str) -> bool {
    let Some(unit) = text.chars().last() else {
        return false;
    };
    let digits = &text[..text.len() - unit.len_utf8()];
    if !digits.bytes().all(|b| b.is_ascii_digit()) || digits.starts_with('0') || digits.is_empty() {
        return false;
    }
    let per = match unit {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        _ => return false,
    };
    // More than 18 digits cannot be within 24 h, and would overflow.
    digits.len() <= 18
        && digits
            .parse::<u64>()
            .ok()
            .and_then(|n| n.checked_mul(per))
            .is_some_and(|secs| (60..=86_400).contains(&secs))
}

/// A host name as `push.webPush.testOnlyEgressAllow` takes it: lower-case letters, digits, `-` and `.`, labels of
/// 1 to 63 characters that do not start or end with `-`, at most 253 characters, and not an IPv4 address.
fn is_plain_host_name(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 || host.parse::<Ipv4Addr>().is_ok() {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    })
}

#[cfg(test)]
mod tests {
    use super::{MAX_LOCALE_TAG_LEN, is_locale_tag};

    /// The tags an interface may offer: a language, an optional script and an optional region, the
    /// shape the web sends (`web/src/features/locale/lib/locale.ts`). Narrower than the core's
    /// `locale::well_formed` on purpose: a tag outside it would never be sent by the picker, so it is
    /// refused here rather than offered to nobody.
    #[test]
    fn a_language_tag_is_the_one_the_interface_sends() {
        for tag in [
            // the deployment's own, from day 0 (ADR 0085)
            "en-GB",
            "fr-FR",
            "gsw-CH",
            "fur-IT",
            // the plain language, the script, the region, and the case a page may write
            "en",
            "fr",
            "de-DE",
            "en-US",
            "es-419",
            "zh-Hant-TW",
            "sr-Latn-RS",
            "EN-gb",
            "abcd",
            "abcdefgh",
            "ab-Latn",
        ] {
            assert!(is_locale_tag(tag), "{tag:?}");
        }
        for tag in [
            "",
            "e",
            "en_CM",
            "en CM",
            "en--CM",
            "-en",
            "en-",
            "en-GB-",
            "1234",
            "en-12",
            "en-GB-abcdefghi",
            "fr-é",
            "en-GB-x",
            "en-a-bbb-a-ccc",
            "en-GB-CM-CM",
            "i-klingon",
            "en-GB-oed",
            "en-GB;q=1",
            " en-GB",
            "en-GB ",
            // the shapes the core accepts and an interface does not offer: a variant, a private-use
            // part, an extension, a grandfathered tag
            "de-CH-1901",
            "sl-rozaj-biske",
            "x-twain",
            "en-x-twain",
        ] {
            assert!(!is_locale_tag(tag), "{tag:?}");
        }
        // the bound is the one the constant names, in bytes
        let long = format!("en-GB-{}", "a".repeat(MAX_LOCALE_TAG_LEN));
        assert!(!is_locale_tag(&long));
        assert!(!is_locale_tag(&"a".repeat(MAX_LOCALE_TAG_LEN)));
    }
}
