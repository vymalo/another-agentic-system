//! The issuer: what the A2A adapter holds to mint an assertion for a message.

use std::time::Duration;

use jiff::Timestamp;
use orch_core::{IdentityGrant, LinkClaim};
use url::Url;

use crate::assertion::{Assertion, Claims, GithubLink, Links, MintError, mint};
use crate::keys::{IdentityKeys, SubjectKey};

/// The path the public keys are served at, under `person.issuer`.
pub const JWKS_PATH: &str = "/identity/v1/jwks.json";
/// The shortest lifetime of an assertion, in whole seconds.
pub const MIN_TTL_SECS: u64 = 60;
/// The longest lifetime of an assertion, in whole seconds.
pub const MAX_TTL_SECS: u64 = 3600;
/// The lifetime when none is set: five minutes.
pub const DEFAULT_TTL_SECS: u64 = 300;

/// Why an issuer cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum IssuerError {
    /// The issuer is not an `http` or `https` URL with a host, no credentials, query or fragment,
    /// and no trailing slash.
    #[error(
        "the issuer must be an http or https URL with a host, no credentials, query, fragment or trailing slash"
    )]
    Issuer,
    /// The lifetime is not a whole number of seconds from [`MIN_TTL_SECS`] to [`MAX_TTL_SECS`].
    #[error("the lifetime must be a whole number of seconds from {MIN_TTL_SECS} to {MAX_TTL_SECS}")]
    Ttl,
}

/// Mints the assertion of a message: the keys, the pseudonym key, the issuer URL and the lifetime.
/// `Debug` shows key ids and nothing secret.
#[derive(Debug)]
pub struct IdentityIssuer {
    keys: IdentityKeys,
    subject: SubjectKey,
    issuer: String,
    ttl: Duration,
}

impl IdentityIssuer {
    /// The issuer. `issuer` is `iss`: the address agents reach the orchestrator at.
    ///
    /// # Errors
    /// [`IssuerError`].
    pub fn new(
        keys: IdentityKeys,
        subject: SubjectKey,
        issuer: &str,
        ttl: Duration,
    ) -> Result<Self, IssuerError> {
        let url = Url::parse(issuer).map_err(|_| IssuerError::Issuer)?;
        let ok = matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && !issuer.ends_with('/');
        if !ok {
            return Err(IssuerError::Issuer);
        }
        let secs = ttl.as_secs();
        if ttl.subsec_nanos() != 0 || !(MIN_TTL_SECS..=MAX_TTL_SECS).contains(&secs) {
            return Err(IssuerError::Ttl);
        }
        Ok(IdentityIssuer {
            keys,
            subject,
            issuer: issuer.to_owned(),
            ttl,
        })
    }

    /// `iss`.
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// The lifetime of an assertion.
    pub fn ttl(&self) -> Duration {
        self.ttl
    }

    /// The keys.
    pub fn keys(&self) -> &IdentityKeys {
        &self.keys
    }

    /// The JWKS document served at `{iss}`[`JWKS_PATH`].
    pub fn jwks_json(&self) -> String {
        self.keys.jwks_json()
    }

    /// The assertion of `grant` for the agent at `audience` (its card URL), one per `message_id`.
    /// `links` is written only when `with_links` is true (the card asks and the deployment names
    /// the agent: the caller decided) **and** the grant carries a link.
    ///
    /// # Errors
    /// [`MintError`]: a grant whose fields disagree is never minted.
    pub fn assertion(
        &self,
        grant: &IdentityGrant,
        audience: &str,
        message_id: &str,
        with_links: bool,
        now: Timestamp,
    ) -> Result<Assertion, MintError> {
        if !grant.is_consistent() {
            return Err(MintError::NotWellFormed);
        }
        let iat = now.as_second();
        let exp = iat + i64::try_from(self.ttl.as_secs()).unwrap_or(0);
        let links = grant
            .github
            .as_ref()
            .filter(|_| with_links)
            .map(|link| Links {
                github: match link {
                    LinkClaim::Linked { id, login } => GithubLink::Linked {
                        id: *id,
                        login: login.clone(),
                    },
                    LinkClaim::NeedsRelink => GithubLink::NeedsRelink,
                },
            });
        let claims = Claims {
            iss: self.issuer.clone(),
            aud: audience.to_owned(),
            sub: self.subject.subject(&grant.agent, &grant.owner),
            thr: grant.thread.to_string(),
            job: grant.job,
            caller: grant.caller,
            depth: grant.depth,
            jti: message_id.to_owned(),
            iat,
            exp,
            links,
        };
        let token = mint(self.keys.current(), &claims)?;
        let expires_at = Timestamp::from_second(exp).map_err(|_| MintError::NotWellFormed)?;
        Ok(Assertion { token, expires_at })
    }
}
