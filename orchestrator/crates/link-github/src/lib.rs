//! Links a person's GitHub account (ADR 0064, decision 4), written once over three ports: the
//! [`SecretStore`] that seals the tokens, the [`PendingAuthorizations`] that keep the `state` of a flow
//! that has begun, and the [`AccountLinks`] that keep the non-secret facts. Which adapter stands behind
//! each is the composition root's choice (ADR 0009).
//!
//! # The flow (the web application flow of a GitHub App, with PKCE)
//!
//! | Call | Does |
//! |---|---|
//! | [`begin`](GithubLinks::begin) | Checks the `redirect_uri` against the deployment's list, seals a PKCE verifier, keeps a `state` of 128 random bits (as a digest) for 10 minutes, and answers the URL to send the person to. |
//! | [`complete`](GithubLinks::complete) | Takes the `state` once, only if it is the caller's. Redeems the code, reads the account (`GET /user`), writes the link and seals the tokens. |
//! | [`unlink`](GithubLinks::unlink) | Revokes the grant at GitHub, then removes the link and the sealed tokens. |
//! | [`lease`](GithubLinks::lease) | Hands out the access token for a short time, refreshed first when it would end within the lease. The caller was checked by the application. |
//!
//! # What it owes
//!
//! - **A state is the person's who began.** A `state` that is unknown, used, ended or another person's is
//!   the same [`LinkError::UnknownFlow`]. A foreign `state` is **burned** (it was taken), so a person
//!   who was lured to complete a stranger's flow neither completes it nor learns whose it was, and the
//!   stranger's flow is over. The caller's own flow is not touched.
//! - **Expiring tokens only.** An answer with no `expires_in` or no `refresh_token` is refused
//!   ([`LinkError::NoRefreshToken`]) and the token is revoked at GitHub: the orchestrator never keeps
//!   a token that does not run out.
//! - **One GitHub account, one person.** A second person who authorizes an account is
//!   [`LinkError::AccountTaken`], and the token just made is revoked (the one token, not the grant,
//!   which would end the first person's link too).
//! - **The id is the key**: the login is for display and is not compared.
//! - **No secret escapes.** The tokens, the verifier, the client secret and the `code` are in no error, log
//!   line, `Debug` or table of non-secret facts. A type that holds one prints `[redacted]` and wipes its
//!   text on drop. What the wipe does not cover: the buffers an HTTP library and a JSON parser make.
//! - **Unlink is revoke, then delete.** If GitHub cannot be reached the link stays
//!   ([`LinkError::ProviderUnavailable`]), unless the caller forces it.
//!
//! The calls take `now`, so that a test and the application agree on the time.

mod github;
mod keyed;
mod tokens;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::{SignedDuration, Timestamp};
use orch_core::UserId;
use orch_ports::{
    AccountLink, AccountLinkError, AccountLinks, ExternalId, ExternalLogin, LinkFlow, LinkProvider,
    LinkRemoved, LinkStart, LinkState, OAuthState, PendingAuthorizationError,
    PendingAuthorizations, PendingTarget, RedirectUri, SecretError, SecretServer, SecretStore,
    SecretVersion, StateDigest, TokenLease, ToolSecret,
};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

pub use orch_ports::{LinkFlowError as LinkError, LinkRemoved as Unlinked, LinkStart as Started};

use crate::github::{Github, GithubError};
use crate::keyed::KeyedLocks;
use crate::tokens::{PendingFlow, Tokens};

/// How long a flow that has begun lasts.
pub const PENDING_TTL: SignedDuration = SignedDuration::from_mins(10);
/// A token that ends within this long is refreshed before it is used.
pub const REFRESH_MARGIN: SignedDuration = SignedDuration::from_secs(120);

/// What `links.github` says, in the terms of this crate. `Debug` shows no secret.
#[derive(Debug, Clone)]
pub struct GithubSettings {
    /// The GitHub App's client id.
    pub client_id: String,
    /// The App's client secret.
    pub client_secret: ToolSecret,
    /// GitHub's web address, with no trailing slash.
    pub web_url: String,
    /// GitHub's API address, with no trailing slash.
    pub api_url: String,
    /// The pages the browser may come back to. A request names one of them.
    pub redirect_uris: Vec<RedirectUri>,
}

/// `now` and `by` after it; a sum that does not fit is the end of time.
fn plus(now: Timestamp, by: SignedDuration) -> Timestamp {
    now.checked_add(by).unwrap_or(Timestamp::MAX)
}

/// A lifetime GitHub gave, in seconds, as a duration of at most a year (it is 8 hours).
fn seconds(ttl: u64) -> SignedDuration {
    SignedDuration::from_secs(i64::try_from(ttl.min(365 * 24 * 3600)).unwrap_or(0))
}

fn links_down(error: AccountLinkError) -> LinkError {
    match error {
        AccountLinkError::AccountTaken => LinkError::AccountTaken,
        _ => LinkError::Unavailable {
            detail: "the store of account links is unavailable",
        },
    }
}

fn secrets_down(_: SecretError) -> LinkError {
    LinkError::Unavailable {
        detail: "the secret store is unavailable",
    }
}

fn pending_down(_: PendingAuthorizationError) -> LinkError {
    LinkError::Unavailable {
        detail: "the store of pending authorizations is unavailable",
    }
}

fn random_text(bytes: usize) -> Result<String, LinkError> {
    let mut buffer = Zeroizing::new(vec![0_u8; bytes]);
    getrandom::fill(&mut buffer).map_err(|_| LinkError::Unavailable {
        detail: "the operating system's random source failed",
    })?;
    Ok(URL_SAFE_NO_PAD.encode(&*buffer))
}

/// Links GitHub accounts. See the crate's docs.
#[derive(Debug)]
pub struct GithubLinks<L, S, P> {
    links: L,
    secrets: S,
    pending: P,
    github: Github,
    redirect_uris: Vec<RedirectUri>,
    refreshing: KeyedLocks,
}

impl<L, S, P> GithubLinks<L, S, P>
where
    L: AccountLinks,
    S: SecretStore,
    P: PendingAuthorizations,
{
    /// The flow over the three stores.
    ///
    /// # Errors
    /// The HTTP client could not be built.
    pub fn new(
        settings: GithubSettings,
        links: L,
        secrets: S,
        pending: P,
    ) -> Result<Self, BuildError> {
        let github = Github::new(&settings).map_err(|_| BuildError)?;
        Ok(GithubLinks {
            links,
            secrets,
            pending,
            github,
            redirect_uris: settings.redirect_uris,
            refreshing: KeyedLocks::default(),
        })
    }

    /// The person's link, or `None` when they have none.
    ///
    /// # Errors
    /// [`LinkError::Unavailable`] when the store fails.
    pub async fn status(&self, owner: &UserId) -> Result<Option<AccountLink>, LinkError> {
        self.links
            .get(owner, LinkProvider::GitHub)
            .await
            .map_err(links_down)
    }

    /// Begins a link for `owner`: `redirect_uri` is where the browser comes back to.
    ///
    /// # Errors
    /// [`LinkError::RedirectNotListed`]; [`LinkError::Unavailable`] when a store fails.
    pub async fn begin(
        &self,
        owner: &UserId,
        redirect_uri: &str,
        now: Timestamp,
    ) -> Result<LinkStart, LinkError> {
        let redirect =
            RedirectUri::parse(redirect_uri).map_err(|_| LinkError::RedirectNotListed)?;
        if !self.redirect_uris.contains(&redirect) {
            return Err(LinkError::RedirectNotListed);
        }
        // 128 random bits of state, and a verifier of 256
        let state_text = random_text(16)?;
        let state = OAuthState::new(&state_text).map_err(|_| LinkError::Unavailable {
            detail: "the state made is not one",
        })?;
        let verifier = Zeroizing::new(random_text(32)?);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let expires_at = plus(now, PENDING_TTL);
        let flow = PendingFlow::new(
            verifier.to_string(),
            redirect.as_str().to_owned(),
            &StateDigest::of(&state),
        );
        let material = flow.seal().ok_or(LinkError::Unavailable {
            detail: "the flow could not be sealed",
        })?;
        // the verifier first: a state with no verifier behind it is a dead flow, and the reverse is
        // one nothing can find
        self.secrets
            .put(
                owner,
                &SecretServer::link_pending_flow(LinkProvider::GitHub),
                &material,
            )
            .await
            .map_err(secrets_down)?;
        self.pending
            .put(&state, owner, LinkProvider::GitHub, expires_at, now)
            .await
            .map_err(pending_down)?;
        Ok(LinkStart {
            authorize_url: self
                .github
                .authorize_url(redirect.as_str(), state.as_str(), &challenge),
            expires_at,
        })
    }

    /// Completes the flow `state` began, with the `code` GitHub gave back.
    ///
    /// # Errors
    /// See [`LinkError`]. Whatever the error after the code was redeemed, no token is kept and the token
    /// made is revoked at GitHub as far as GitHub can be reached.
    pub async fn complete(
        &self,
        owner: &UserId,
        code: &str,
        state: &str,
        now: Timestamp,
    ) -> Result<AccountLink, LinkError> {
        let state = OAuthState::new(state).map_err(|_| LinkError::UnknownFlow)?;
        let taken = self
            .pending
            .take(&state, now)
            .await
            .map_err(pending_down)?
            .ok_or(LinkError::UnknownFlow)?;
        let (begun_by, target) = taken.into_parts();
        let pending_key = SecretServer::link_pending_flow(LinkProvider::GitHub);
        if &begun_by != owner || target != PendingTarget::Link(LinkProvider::GitHub) {
            // another person's state: burned, and said the same way as an unknown one
            let _ = self.secrets.delete(&begun_by, &pending_key).await;
            return Err(LinkError::UnknownFlow);
        }
        let held = self
            .secrets
            .get(owner, &pending_key)
            .await
            .map_err(secrets_down)?;
        // the flow is used up whatever comes next
        self.secrets
            .delete(owner, &pending_key)
            .await
            .map_err(secrets_down)?;
        let flow = held
            .and_then(|(_, material)| PendingFlow::open(&material))
            .filter(|flow| flow.belongs_to(&StateDigest::of(&state)))
            .ok_or(LinkError::UnknownFlow)?;

        let answer = self
            .github
            .exchange_code(code, flow.redirect_uri(), flow.verifier())
            .await
            .map_err(|e| match e {
                GithubError::Refused(_) => LinkError::AuthorizationRefused,
                GithubError::Unreachable | GithubError::Status(_) => LinkError::ProviderUnavailable,
            })?;
        let mut answer = answer;
        let (access, refresh, ttl) = (
            answer.access_token.take(),
            answer.refresh_token.take(),
            answer.expires_in,
        );
        let Some(access) = access else {
            return Err(LinkError::AuthorizationRefused);
        };
        let tokens = match (refresh, ttl) {
            (Some(refresh), Some(ttl)) if ttl > 0 => {
                Tokens::new(access, refresh, plus(now, seconds(ttl)))
            }
            _ => {
                self.revoke_quietly(&access).await;
                return Err(LinkError::NoRefreshToken);
            }
        };
        let account = match self.github.user(tokens.access()).await {
            Ok(account) => account,
            Err(_) => {
                self.revoke_quietly(tokens.access()).await;
                return Err(LinkError::ProviderUnavailable);
            }
        };
        let Ok(login) = ExternalLogin::new(&account.login) else {
            self.revoke_quietly(tokens.access()).await;
            return Err(LinkError::ProviderUnavailable);
        };
        let link = match self
            .links
            .put(
                owner,
                LinkProvider::GitHub,
                ExternalId::new(account.id),
                &login,
                now,
            )
            .await
        {
            Ok(link) => link,
            Err(error) => {
                self.revoke_quietly(tokens.access()).await;
                return Err(links_down(error));
            }
        };
        let sealed = match tokens.seal() {
            Some(material) => self
                .secrets
                .put(owner, &SecretServer::link(LinkProvider::GitHub), &material)
                .await
                .map_err(secrets_down),
            None => Err(LinkError::Unavailable {
                detail: "the tokens could not be sealed",
            }),
        };
        if let Err(error) = sealed {
            // a link with no tokens is not a link
            let _ = self.links.remove(owner, LinkProvider::GitHub).await;
            self.revoke_quietly(tokens.access()).await;
            return Err(error);
        }
        tracing::info!(provider = "github", "an account was linked");
        Ok(link)
    }

    /// Leases `owner`'s access token for `ttl` (ADR 0064, the last slice): the token is refreshed when it
    /// would end within `ttl` or within [`REFRESH_MARGIN`], so the lease, which ends at `now + ttl`, is
    /// never longer than the token. The caller was checked by the application.
    ///
    /// # Errors
    /// [`LinkError::NotLinked`] for a person with no link; [`LinkError::NeedsRelink`] for a link that needs
    /// them again, and for a refresh GitHub refused (the link is then marked); [`LinkError::ProviderUnavailable`]
    /// when GitHub could not be reached to refresh; [`LinkError::Unavailable`] when a store fails.
    pub async fn lease(
        &self,
        owner: &UserId,
        ttl: SignedDuration,
        now: Timestamp,
    ) -> Result<TokenLease, LinkError> {
        let link = self.status(owner).await?.ok_or(LinkError::NotLinked)?;
        if link.state() != LinkState::Linked {
            return Err(LinkError::NeedsRelink);
        }
        let margin = ttl.max(REFRESH_MARGIN);
        let tokens = self
            .fresh_tokens(owner, &link, now, margin)
            .await?
            .ok_or(LinkError::NeedsRelink)?;
        Ok(TokenLease::new(
            ToolSecret::new(tokens.access().to_owned()),
            plus(now, ttl),
        ))
    }

    /// Unlinks `owner`'s GitHub account: revokes the grant at GitHub, then removes the link and the
    /// sealed tokens. Removing what is not there succeeds.
    ///
    /// With `force`, a GitHub that cannot be reached does not keep the link: it is removed here and
    /// [`Unlinked::revoked_at_provider`] is `false`.
    ///
    /// # Errors
    /// [`LinkError::ProviderUnavailable`] without `force`, when the grant could not be revoked;
    /// [`LinkError::Unavailable`] when a store fails.
    pub async fn unlink(
        &self,
        owner: &UserId,
        force: bool,
        now: Timestamp,
    ) -> Result<LinkRemoved, LinkError> {
        let link = self.status(owner).await?;
        let mut revoked = false;
        if let Some(link) = link.filter(|link| link.state() == LinkState::Linked) {
            match self.revoke_grant(owner, &link, now).await {
                Ok(done) => revoked = done,
                Err(error @ LinkError::ProviderUnavailable) if force => {
                    tracing::warn!(
                        provider = "github",
                        "the grant could not be revoked at GitHub; the link is removed here"
                    );
                    let _ = error;
                }
                Err(error) => return Err(error),
            }
        }
        self.links
            .remove(owner, LinkProvider::GitHub)
            .await
            .map_err(links_down)?;
        self.secrets
            .delete(owner, &SecretServer::link(LinkProvider::GitHub))
            .await
            .map_err(secrets_down)?;
        self.secrets
            .delete(
                owner,
                &SecretServer::link_pending_flow(LinkProvider::GitHub),
            )
            .await
            .map_err(secrets_down)?;
        tracing::info!(provider = "github", revoked, "an account was unlinked");
        Ok(LinkRemoved {
            revoked_at_provider: revoked,
        })
    }

    /// Revokes the grant with the person's token, refreshing it first if it is about to end. `false`
    /// when there is no token that can still be used (the person revoked it at GitHub, or it was never
    /// sealed): nothing is left to revoke.
    async fn revoke_grant(
        &self,
        owner: &UserId,
        link: &AccountLink,
        now: Timestamp,
    ) -> Result<bool, LinkError> {
        let Some(tokens) = self.fresh_tokens(owner, link, now, REFRESH_MARGIN).await? else {
            return Ok(false);
        };
        match self.github.revoke_grant(tokens.access()).await {
            Ok(()) => Ok(true),
            Err(_) => Err(LinkError::ProviderUnavailable),
        }
    }

    /// The person's tokens, refreshed when fewer than `margin` are left. One refresh at a time
    /// of a person in this process, and a compare-and-swap in the store across processes: a refresh token
    /// is used once. `None` when the refresh was refused (the link is then marked as needing the person)
    /// or when nothing is sealed.
    async fn fresh_tokens(
        &self,
        owner: &UserId,
        link: &AccountLink,
        now: Timestamp,
        margin: SignedDuration,
    ) -> Result<Option<Tokens>, LinkError> {
        let key = SecretServer::link(LinkProvider::GitHub);
        let _one_at_a_time = self.refreshing.lock(owner).await;
        let Some((version, tokens)) = self.read_tokens(owner, &key).await? else {
            return Ok(None);
        };
        if plus(now, margin) < tokens.access_expires_at() {
            return Ok(Some(tokens));
        }
        match self.github.refresh(tokens.refresh()).await {
            Ok(mut answer) => {
                let (access, refresh, ttl) = (
                    answer.access_token.take(),
                    answer.refresh_token.take(),
                    answer.expires_in,
                );
                let (Some(access), Some(refresh), Some(ttl)) = (access, refresh, ttl) else {
                    // an answer that is not an expiring token; the old tokens are dead
                    self.mark_needs_relink(owner, link, now).await;
                    return Ok(None);
                };
                let renewed = Tokens::new(access, refresh, plus(now, seconds(ttl)));
                let material = renewed.seal().ok_or(LinkError::Unavailable {
                    detail: "the tokens could not be sealed",
                })?;
                match self.secrets.rotate(owner, &key, version, &material).await {
                    Ok(_) => Ok(Some(renewed)),
                    Err(SecretError::Conflict) => {
                        // another replica, an unlink or a new link changed it first: what is there
                        // now is the truth
                        Ok(self.read_tokens(owner, &key).await?.map(|(_, t)| t))
                    }
                    Err(error) => Err(secrets_down(error)),
                }
            }
            Err(GithubError::Refused(_)) => {
                // another replica may have refreshed with this refresh token a moment ago
                if let Some((newer, tokens)) = self.read_tokens(owner, &key).await?
                    && newer != version
                {
                    return Ok(Some(tokens));
                }
                self.mark_needs_relink(owner, link, now).await;
                Ok(None)
            }
            Err(_) => Err(LinkError::ProviderUnavailable),
        }
    }

    async fn read_tokens(
        &self,
        owner: &UserId,
        key: &SecretServer,
    ) -> Result<Option<(SecretVersion, Tokens)>, LinkError> {
        match self.secrets.get(owner, key).await.map_err(secrets_down)? {
            None => Ok(None),
            Some((version, material)) => match Tokens::open(&material) {
                Some(tokens) => Ok(Some((version, tokens))),
                None => Err(LinkError::Unavailable {
                    detail: "the sealed tokens of a link are not readable",
                }),
            },
        }
    }

    async fn mark_needs_relink(&self, owner: &UserId, link: &AccountLink, now: Timestamp) {
        if let Err(error) = self
            .links
            .mark_needs_relink(owner, LinkProvider::GitHub, link.id(), now)
            .await
        {
            tracing::warn!(%error, "a link that needs the person again could not be marked");
        }
    }

    /// Ends one token at GitHub, and says nothing if it cannot (the token ends in hours by itself).
    async fn revoke_quietly(&self, access_token: &str) {
        if self.github.revoke_token(access_token).await.is_err() {
            tracing::warn!(
                provider = "github",
                "a token that was not kept could not be revoked at GitHub; it ends by itself"
            );
        }
    }
}

impl<L, S, P> LinkFlow for GithubLinks<L, S, P>
where
    L: AccountLinks,
    S: SecretStore,
    P: PendingAuthorizations,
{
    fn providers(&self) -> Vec<LinkProvider> {
        vec![LinkProvider::GitHub]
    }

    async fn status(
        &self,
        owner: &UserId,
        provider: LinkProvider,
    ) -> Result<Option<AccountLink>, LinkError> {
        match provider {
            LinkProvider::GitHub => GithubLinks::status(self, owner).await,
            _ => Err(LinkError::NotConfigured),
        }
    }

    async fn begin(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        redirect_uri: &str,
        now: Timestamp,
    ) -> Result<Started, LinkError> {
        match provider {
            LinkProvider::GitHub => GithubLinks::begin(self, owner, redirect_uri, now).await,
            _ => Err(LinkError::NotConfigured),
        }
    }

    async fn complete(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        code: &str,
        state: &str,
        now: Timestamp,
    ) -> Result<AccountLink, LinkError> {
        match provider {
            LinkProvider::GitHub => GithubLinks::complete(self, owner, code, state, now).await,
            _ => Err(LinkError::NotConfigured),
        }
    }

    async fn unlink(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        force: bool,
        now: Timestamp,
    ) -> Result<Unlinked, LinkError> {
        match provider {
            LinkProvider::GitHub => GithubLinks::unlink(self, owner, force, now).await,
            _ => Err(LinkError::NotConfigured),
        }
    }

    async fn lease(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        ttl: SignedDuration,
        now: Timestamp,
    ) -> Result<TokenLease, LinkError> {
        match provider {
            LinkProvider::GitHub => GithubLinks::lease(self, owner, ttl, now).await,
            _ => Err(LinkError::NotConfigured),
        }
    }
}

/// The HTTP client could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the HTTP client of the GitHub link could not be built")]
pub struct BuildError;
