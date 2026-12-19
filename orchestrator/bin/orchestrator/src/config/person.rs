//! `person` of the configuration file (ADR 0064): the issuer of the assertion `identity/v1` and the
//! rule of what each agent may be told. Built from a valid file, so that a key that cannot be used
//! is refused at startup, naming the key and never its text.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use orch_config::Validated;
use orch_core::{AgentId, IdentityClaim, IdentityPolicy};
use orch_identity::{IdentityIssuer, IdentityKeys, SigningKey, SubjectKey};
use secrecy::SecretString;

use super::error::ConfigError;

/// What the process needs of `person`: the issuer that signs and publishes, and the policy the
/// dispatcher reads. `Debug` shows the address, the key ids and the agents, never a key.
#[derive(Clone)]
pub struct PersonSettings {
    /// Signs the assertions and serves the keys.
    pub issuer: Arc<IdentityIssuer>,
    /// The claims each named agent may be told.
    pub policy: IdentityPolicy,
    /// The lease key of each agent that has one (`person.agents.<id>.leaseKey`), and how long a lease
    /// lasts (`links.github.leaseTtlSecs`). Empty without a key.
    pub lease_keys: Vec<(AgentId, SecretString)>,
    /// How long a lease of a person's token lasts.
    pub lease_ttl: Duration,
    /// How long after its first lease a coder may renew without a fresh assertion; zero is renewal off.
    pub lease_renew_max: Duration,
    /// The most lease and renewal requests a minute of one lease key.
    pub lease_rate_per_minute: u32,
    /// Where the count of those requests is kept (`links.github.leaseRateLimit`).
    pub lease_rate_limit: RateLimitStoreSettings,
}

/// Where a rate limit's token buckets are kept (the lease routes, the public routes).
#[derive(Debug, Clone, Default)]
pub enum RateLimitStoreSettings {
    /// The memory of this process.
    #[default]
    Memory,
    /// The orchestrator's own PostgreSQL (`rate_buckets`).
    Postgres,
    /// A Redis.
    Redis(RateLimitRedisSettings),
}

/// The Redis of a rate limit's buckets. `Debug` shows no URL: it holds the password.
#[derive(Clone)]
pub struct RateLimitRedisSettings {
    /// `redis://` or `rediss://`, with its credentials.
    pub url: SecretString,
    /// The URL is a seed node of a Redis cluster.
    pub cluster: bool,
    /// The PEM file of the CA a `rediss://` server's certificate is checked against.
    pub ca_file: Option<String>,
    /// The prefix of the keys.
    pub prefix: String,
}

impl fmt::Debug for RateLimitRedisSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RateLimitRedisSettings")
            .field("cluster", &self.cluster)
            .field("ca_file", &self.ca_file)
            .field("prefix", &self.prefix)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for PersonSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PersonSettings")
            .field("issuer", &self.issuer.issuer())
            .field("ttl_secs", &self.issuer.ttl().as_secs())
            .field("keys", self.issuer.keys())
            .field("policy", &self.policy)
            .field(
                "lease_agents",
                &self
                    .lease_keys
                    .iter()
                    .map(|(agent, _)| agent.as_str())
                    .collect::<Vec<_>>(),
            )
            .field("lease_ttl_secs", &self.lease_ttl.as_secs())
            .field("lease_renew_max_secs", &self.lease_renew_max.as_secs())
            .field("lease_rate_per_minute", &self.lease_rate_per_minute)
            .field("lease_rate_limit", &self.lease_rate_limit)
            .finish()
    }
}

impl PersonSettings {
    /// The settings of a valid file: `None` without the section.
    ///
    /// The file's rules have checked the shapes, so an error here is a key that is no Ed25519 key.
    pub(super) fn from_file(valid: &Validated) -> Result<Option<Self>, ConfigError> {
        let Some(person) = &valid.config.person else {
            return Ok(None);
        };
        let document = |line: String| ConfigError::Document(vec![line]);
        let subject = valid
            .secrets
            .person_subject_key
            .as_ref()
            .ok_or_else(|| document("person.subjectKey: required".to_owned()))?;
        let subject = SubjectKey::new(SecretString::from(subject.expose().to_owned()))
            .map_err(|e| document(format!("person.subjectKey: {e}")))?;
        let mut current = None;
        let mut previous = Vec::new();
        for (i, key) in valid.secrets.person_signing_keys.iter().enumerate() {
            let built = SigningKey::from_pkcs8_pem(&key.id, key.key.expose())
                .map_err(|e| document(format!("person.signing.keys[{i}].key: {e}")))?;
            if key.id == person.signing.current {
                current = Some(built);
            } else {
                previous.push(built);
            }
        }
        let current = current.ok_or_else(|| {
            document(
                "person.signing.current: names no usable key of person.signing.keys".to_owned(),
            )
        })?;
        let keys = IdentityKeys::new(current, previous)
            .map_err(|e| document(format!("person.signing.keys: {e}")))?;
        let issuer = IdentityIssuer::new(
            keys,
            subject,
            &person.issuer,
            Duration::from_secs(person.assertion_ttl_secs),
        )
        .map_err(|e| document(format!("person: {e}")))?;
        let mut policy = IdentityPolicy::new();
        for (agent, allowed) in &person.agents {
            policy = policy.allow(
                AgentId::new(agent.clone()),
                allowed.claims.iter().map(|claim| match claim {
                    orch_config::PersonClaim::Github => IdentityClaim::Github,
                }),
            );
        }
        let lease_keys = valid
            .secrets
            .person_lease_keys
            .iter()
            .map(|(agent, key)| {
                (
                    AgentId::new(agent.clone()),
                    SecretString::from(key.expose().to_owned()),
                )
            })
            .collect();
        let lease_ttl = Duration::from_secs(
            valid
                .config
                .links
                .as_ref()
                .and_then(|links| links.github.as_ref())
                .map_or(orch_config::DEFAULT_GITHUB_LEASE_TTL_SECS, |github| {
                    github.lease_ttl_secs
                }),
        );
        let github = valid
            .config
            .links
            .as_ref()
            .and_then(|links| links.github.as_ref());
        let lease_renew_max = Duration::from_secs(
            github.map_or(orch_config::DEFAULT_GITHUB_LEASE_RENEW_MAX_SECS, |github| {
                github.lease_renew_max_secs
            }),
        );
        let lease_rate_per_minute = github.map_or(
            orch_config::DEFAULT_GITHUB_LEASE_RATE_PER_MINUTE,
            |github| github.lease_rate_per_minute,
        );
        let lease_rate_limit = lease_rate_limit_of(valid, github)?;
        Ok(Some(PersonSettings {
            issuer: Arc::new(issuer),
            policy,
            lease_keys,
            lease_ttl,
            lease_renew_max,
            lease_rate_per_minute,
            lease_rate_limit,
        }))
    }
}

/// `links.github.leaseRateLimit`: the store, and for a Redis its URL as the secrets pass read it. The rules checked the shapes;
/// a bad one here is a bug the document error names.
fn lease_rate_limit_of(
    valid: &orch_config::Validated,
    github: Option<&orch_config::LinksGithub>,
) -> Result<RateLimitStoreSettings, ConfigError> {
    use orch_config::LeaseRateLimitBackend;
    let Some(limit) = github.map(|github| &github.lease_rate_limit) else {
        return Ok(RateLimitStoreSettings::Memory);
    };
    let backend = match limit.backend {
        LeaseRateLimitBackend::Memory => orch_config::SharingRateLimitBackend::Memory,
        LeaseRateLimitBackend::Postgres => orch_config::SharingRateLimitBackend::Postgres,
        LeaseRateLimitBackend::Redis => orch_config::SharingRateLimitBackend::Redis,
    };
    let redis = limit
        .redis
        .as_ref()
        .map(|r| (r.cluster, r.ca_file.as_ref(), &r.prefix));
    rate_limit_store(
        backend,
        redis,
        valid.secrets.lease_rate_limit_redis_url.as_ref(),
        "links.github.leaseRateLimit",
    )
}

/// `sharing.rateLimit`: the store of the public routes' buckets, in the same shape as the lease routes'.
pub(super) fn rate_limit_store_of(
    backend: orch_config::SharingRateLimitBackend,
    redis: Option<&orch_config::SharingRateLimitRedis>,
    url: Option<&orch_config::Secret>,
    at: &str,
) -> Result<RateLimitStoreSettings, ConfigError> {
    let redis = redis.map(|r| (r.cluster, r.ca_file.as_ref(), &r.prefix));
    rate_limit_store(backend, redis, url, at)
}

/// The store a `backend` and its `redis` name, the URL being the secret the secrets pass read.
fn rate_limit_store(
    backend: orch_config::SharingRateLimitBackend,
    redis: Option<(bool, Option<&String>, &String)>,
    url: Option<&orch_config::Secret>,
    at: &str,
) -> Result<RateLimitStoreSettings, ConfigError> {
    use orch_config::SharingRateLimitBackend;
    Ok(match backend {
        SharingRateLimitBackend::Memory => RateLimitStoreSettings::Memory,
        SharingRateLimitBackend::Postgres => RateLimitStoreSettings::Postgres,
        SharingRateLimitBackend::Redis => {
            let (Some((cluster, ca_file, prefix)), Some(url)) = (redis, url) else {
                return Err(ConfigError::Document(vec![format!(
                    "{at}.redis.url: required"
                )]));
            };
            RateLimitStoreSettings::Redis(RateLimitRedisSettings {
                url: SecretString::from(url.expose().to_owned()),
                cluster,
                ca_file: ca_file.map(|p| p.trim().to_owned()),
                prefix: prefix.clone(),
            })
        }
    })
}
