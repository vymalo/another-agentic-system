//! The token of the model relay (`model-relay/v1`, `docs/api/model-relay-v1/token.md`): the thread
//! token with another audience and the models it allows.
//!
//! It is signed with the same key as the thread tools' token and checked by the same code
//! ([`verify`](crate::verify)'s first three checks). Neither opens the other's endpoint: the
//! audience differs, and so do the members, and both refuse an unknown one.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use orch_core::{AgentId, Caller, MAX_RELAY_MODELS, ModelId, RelayGrant, ThreadId};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};

use crate::{
    Claims, ISSUER, IssuerError, MintError, ThreadToolsIssuer, ThreadToolsKeys, TokenError,
    check_life, check_origin, open, seal,
};

/// The audience (`aud`) of the relay's token.
pub const RELAY_AUDIENCE: &str = "model-relay";
/// The longest token [`verify_relay`] reads, in bytes.
pub const MAX_RELAY_TOKEN_BYTES: usize = 4096;

/// What a relay token says: who may call the models of which thread, and which models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayClaims {
    /// The thread, the job, the caller, the message and the life of the token: the claims every
    /// thread token has.
    pub base: Claims,
    /// `mdls`: the models the token allows, 1 to 16.
    pub models: Vec<ModelId>,
    /// `mdl`: the person's pick, one of `models`, only for the addressed agent.
    pub pick: Option<ModelId>,
}

impl RelayClaims {
    /// Whether the claims agree: the base ones ([`Claims::is_well_formed`]), 1 to 16 models, none
    /// twice, and a pick that is one of them and the addressed agent's.
    pub fn is_well_formed(&self) -> bool {
        let models_ok = (1..=MAX_RELAY_MODELS).contains(&self.models.len())
            && self
                .models
                .iter()
                .enumerate()
                .all(|(i, m)| !self.models[..i].contains(m));
        let pick_ok = self
            .pick
            .as_ref()
            .is_none_or(|p| self.base.caller == Caller::Main && self.models.contains(p));
        self.base.is_well_formed() && models_ok && pick_ok
    }
}

/// The claims as they are written, in the order of the contract.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    iss: String,
    aud: String,
    sub: ThreadId,
    job: u32,
    agt: String,
    caller: Caller,
    depth: u8,
    jti: String,
    iat: i64,
    exp: i64,
    mdls: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mdl: Option<String>,
}

/// Writes the relay token for `claims`, signed with the current key.
///
/// # Errors
/// [`MintError::Claims`] when the claims do not agree, or the token would be longer than
/// [`MAX_RELAY_TOKEN_BYTES`].
pub fn mint_relay(keys: &ThreadToolsKeys, claims: &RelayClaims) -> Result<SecretString, MintError> {
    use secrecy::ExposeSecret as _;
    if !claims.is_well_formed() {
        return Err(MintError::Claims);
    }
    let base = &claims.base;
    let token = seal(
        keys,
        &Wire {
            iss: ISSUER.to_owned(),
            aud: RELAY_AUDIENCE.to_owned(),
            sub: base.thread,
            job: base.job,
            agt: base.agent.as_str().to_owned(),
            caller: base.caller,
            depth: base.depth,
            jti: base.message_id.clone(),
            iat: base.issued_at.as_second(),
            exp: base.expires_at.as_second(),
            mdls: claims.models.iter().map(ToString::to_string).collect(),
            mdl: claims.pick.as_ref().map(ToString::to_string),
        },
    )?;
    if token.expose_secret().len() > MAX_RELAY_TOKEN_BYTES {
        return Err(MintError::Claims);
    }
    Ok(token)
}

/// Checks a relay token at `now`: the checks of [`verify`](crate::verify) in the same order, with
/// this endpoint's audience, size and claims.
///
/// # Errors
/// The [`TokenError`] of the first check that fails.
pub fn verify_relay(
    keys: &ThreadToolsKeys,
    token: &str,
    now: Timestamp,
) -> Result<RelayClaims, TokenError> {
    let payload = open(keys, token, MAX_RELAY_TOKEN_BYTES)?;
    let wire: Wire = serde_json::from_slice(&payload).map_err(|_| TokenError::Claims)?;
    let model = |id: &str| ModelId::parse(id).map_err(|_| TokenError::Claims);
    let claims = RelayClaims {
        base: Claims {
            thread: wire.sub,
            job: wire.job,
            agent: AgentId::new(wire.agt),
            caller: wire.caller,
            depth: wire.depth,
            message_id: wire.jti,
            issued_at: Timestamp::from_second(wire.iat).map_err(|_| TokenError::Claims)?,
            expires_at: Timestamp::from_second(wire.exp).map_err(|_| TokenError::Claims)?,
        },
        models: wire
            .mdls
            .iter()
            .map(|id| model(id))
            .collect::<Result<_, _>>()?,
        pick: wire.mdl.as_deref().map(model).transpose()?,
    };
    if !claims.is_well_formed() {
        return Err(TokenError::Claims);
    }
    check_origin(&wire.iss, &wire.aud, RELAY_AUDIENCE)?;
    check_life(wire.iat, wire.exp, now)?;
    Ok(claims)
}

/// What an agent receives of the relay under the extension's metadata key. `Debug` shows
/// `[redacted]` for the token.
#[derive(Clone)]
pub struct RelayToken {
    /// The relay of the thread: the base URL and `/model-relay/<threadId>`. An OpenAI client's base
    /// URL is this and `/v1`.
    pub url: String,
    /// The token. Not for the log, the outbox or the event log.
    pub token: SecretString,
    /// When the token expires (its `exp`).
    pub expires_at: Timestamp,
}

impl fmt::Debug for RelayToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RelayToken")
            .field("url", &self.url)
            .field("token", &"[redacted]")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// Mints the relay tokens of the A2A adapter: the keys, the base URL agents reach the relay at, and
/// the lifetime of a token. The rules of the URL and the lifetime are [`ThreadToolsIssuer`]'s.
#[derive(Debug, Clone)]
pub struct ModelRelayIssuer(ThreadToolsIssuer);

/// The relay of an orchestrator that serves the thread tools: the same keys, address and lifetime, and
/// tokens of another audience.
impl From<ThreadToolsIssuer> for ModelRelayIssuer {
    fn from(tools: ThreadToolsIssuer) -> Self {
        ModelRelayIssuer(tools)
    }
}

impl ModelRelayIssuer {
    /// An issuer over `keys`, for agents that reach the orchestrator at `base_url`.
    ///
    /// # Errors
    /// An [`IssuerError`] for an unusable URL or lifetime.
    pub fn new(keys: ThreadToolsKeys, base_url: &str, ttl: Duration) -> Result<Self, IssuerError> {
        ThreadToolsIssuer::new(keys, base_url, ttl).map(ModelRelayIssuer)
    }

    /// The keys.
    pub fn keys(&self) -> &ThreadToolsKeys {
        self.0.keys()
    }

    /// The host of the base URL as a `Host` header carries it.
    pub fn host(&self) -> &str {
        self.0.host()
    }

    /// The relay of `thread`, without the `/v1` a client adds.
    pub fn url_for(&self, thread: ThreadId) -> String {
        format!("{}/model-relay/{thread}", self.0.base_url())
    }

    /// The token for the message `message_id` of `grant`'s thread, minted at `now`.
    ///
    /// # Errors
    /// [`MintError::Claims`] for a grant whose fields do not agree
    /// ([`RelayGrant::is_consistent`]) or an empty message id.
    pub fn grant(
        &self,
        grant: &RelayGrant,
        message_id: &str,
        now: Timestamp,
    ) -> Result<RelayToken, MintError> {
        if !grant.is_consistent() {
            return Err(MintError::Claims);
        }
        let ttl = i64::try_from(self.0.ttl().as_secs()).map_err(|_| MintError::Claims)?;
        let issued_at = Timestamp::from_second(now.as_second()).map_err(|_| MintError::Claims)?;
        let expires_at = issued_at
            .checked_add(jiff::SignedDuration::from_secs(ttl))
            .map_err(|_| MintError::Claims)?;
        let claims = RelayClaims {
            base: Claims {
                thread: grant.thread,
                job: grant.job,
                agent: grant.agent.clone(),
                caller: grant.caller,
                depth: grant.depth,
                message_id: message_id.to_owned(),
                issued_at,
                expires_at,
            },
            models: grant.offer.models().iter().map(|m| m.id.clone()).collect(),
            pick: grant.pick.clone(),
        };
        Ok(RelayToken {
            url: self.url_for(grant.thread),
            token: mint_relay(self.0.keys(), &claims)?,
            expires_at,
        })
    }
}
