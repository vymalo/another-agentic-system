//! The sign-up gate: who may use the product at all (issue #295; the `signup` section of the
//! configuration). **Off unless the section is written**: without it nothing here runs, no store is read,
//! and every request is answered as it was before the gate existed.
//!
//! Sign-up itself is the identity provider's. This gate sits after it: a person who signed in and is not
//! admitted is refused 403 `signup_closed` **before any thread or run is made** (the same places that check
//! the token allowance, [`check_allowance`](App)), whatever header or body they send, because the check reads
//! the person's key from the authenticated credential and nothing the request says.
//!
//! | Call | Needs | Where the deployment has no gate |
//! |---|---|---|
//! | [`create_invitation`](App::create_invitation) | `admin` | 404 `signup_disabled` |
//! | [`list_invitations`](App::list_invitations) | `admin` | 404 `signup_disabled` |
//! | [`revoke_invitation`](App::revoke_invitation) | `admin` | 404 `signup_disabled` |
//! | [`redeem_invitation`](App::redeem_invitation) | a signed-in person | 404 `signup_disabled` |
//!
//! # An invitation
//!
//! An operator names one e-mail address. The orchestrator makes a token, `inv_`, the invitation's id as
//! 32 hexadecimal characters, `.` and 256 random bits as base64url (80 characters), and shows it **once**, in
//! the answer that issued it. It keeps only the SHA-256 digest. The operator hands the token to the invitee
//! out of band (the orchestrator sends no mail).
//!
//! To use it the invitee signs in as that address and redeems the token. **Both must hold**: the token, and
//! the signed-in person's key is the address the invitation names (the owner key, which is the e-mail the
//! token carries under the default `auth.jwt.userClaim`). A leaked token is useless to anyone else, and an
//! address with no token gets nothing. The token is single use, expires (`signup.inviteDays`), and is compared
//! in constant time. Every way a redemption can fail is the same answer, 403 `invitation_invalid`, so a caller
//! cannot tell a wrong token from a spent one or another person's.
//!
//! # Who passes the gate
//!
//! A person who redeemed an invitation that has not been revoked since, and **any person whose roles hold
//! `admin`**, so an operator cannot lock themselves out. A store that cannot answer refuses (503, fail
//! closed): the gate never lets a person through because it could not look.
//!
//! # The verification hook
//!
//! With `signup.hook` the orchestrator asks the operator's HTTPS hook (signed, see `orch-signup-hook`) when
//! a person redeems an invitation, after the token is checked and before it is spent. `allow` admits;
//! `deny` is 403 `signup_denied` with a fixed sentence and leaves the invitation open; a hook that fails,
//! times out or answers badly is 503 `signup_hook_unavailable`. An operator passes the
//! gate without an invitation, so is never asked.
//!
//! This is `signup.mode: invite_only`. The other mode, `verify`, has no invitation and leaves sign-up open: see
//! `proof.rs`.
//!
//! Revoking an invitation takes the admission it gave away. Nothing is deleted: the row records who issued
//! it, who revoked it and when.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::{SignedDuration, Timestamp};
use orch_core::{Classify, ErrorClass, UserId};
use orch_ports::{
    Clock as _, IdGen, Invitation, InvitationId, KeyDigest, MAX_INVITE_EMAIL_CHARS,
    MAX_OPEN_INVITATIONS, NewInvitation, Ports, SignupError, SignupInvites,
};
use orch_signup_hook::{Person, SignupHook, Verdict};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use super::App;
use crate::{Access, AppError, Permission, Requester};

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The days an invitation lasts when the configuration names none.
pub const DEFAULT_INVITE_DAYS: u32 = 14;
/// The most days an invitation may last.
pub const MAX_INVITE_DAYS: u32 = 90;
/// The prefix of a token, so that a leaked one can be recognised by a scanner.
pub const INVITE_TOKEN_PREFIX: &str = "inv_";
/// The length of a token: the prefix, 32 hexadecimal characters, `.` and 43 base64url characters.
const TOKEN_CHARS: usize = 4 + 32 + 1 + 43;

/// The store of invitations, object safe, so that the application does not carry the adapter's type.
/// Every [`SignupInvites`] is one.
pub trait SignupStore: Send + Sync + 'static {
    /// See [`SignupInvites::insert`].
    fn insert<'a>(
        &'a self,
        invitation: &'a NewInvitation,
        max_open: usize,
    ) -> Boxed<'a, Result<Invitation, SignupError>>;
    /// See [`SignupInvites::digest_of`].
    fn digest_of(&self, id: InvitationId) -> Boxed<'_, Result<Option<KeyDigest>, SignupError>>;
    /// See [`SignupInvites::redeemable`].
    fn redeemable<'a>(
        &'a self,
        id: InvitationId,
        person: &'a UserId,
        now: Timestamp,
    ) -> Boxed<'a, Result<bool, SignupError>>;
    /// See [`SignupInvites::redeem`].
    fn redeem<'a>(
        &'a self,
        id: InvitationId,
        person: &'a UserId,
        now: Timestamp,
    ) -> Boxed<'a, Result<bool, SignupError>>;
    /// See [`SignupInvites::is_admitted`].
    fn is_admitted<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<bool, SignupError>>;
    /// See [`SignupInvites::list`].
    fn list(&self) -> Boxed<'_, Result<Vec<Invitation>, SignupError>>;
    /// See [`SignupInvites::revoke`].
    fn revoke<'a>(
        &'a self,
        id: InvitationId,
        by: &'a UserId,
        now: Timestamp,
    ) -> Boxed<'a, Result<bool, SignupError>>;
    /// See [`SignupInvites::erase_person`].
    fn erase_person<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<u64, SignupError>>;
}

impl<S: SignupInvites> SignupStore for S {
    fn insert<'a>(
        &'a self,
        invitation: &'a NewInvitation,
        max_open: usize,
    ) -> Boxed<'a, Result<Invitation, SignupError>> {
        Box::pin(SignupInvites::insert(self, invitation, max_open))
    }
    fn digest_of(&self, id: InvitationId) -> Boxed<'_, Result<Option<KeyDigest>, SignupError>> {
        Box::pin(SignupInvites::digest_of(self, id))
    }
    fn redeemable<'a>(
        &'a self,
        id: InvitationId,
        person: &'a UserId,
        now: Timestamp,
    ) -> Boxed<'a, Result<bool, SignupError>> {
        Box::pin(SignupInvites::redeemable(self, id, person, now))
    }
    fn redeem<'a>(
        &'a self,
        id: InvitationId,
        person: &'a UserId,
        now: Timestamp,
    ) -> Boxed<'a, Result<bool, SignupError>> {
        Box::pin(SignupInvites::redeem(self, id, person, now))
    }
    fn is_admitted<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<bool, SignupError>> {
        Box::pin(SignupInvites::is_admitted(self, person))
    }
    fn list(&self) -> Boxed<'_, Result<Vec<Invitation>, SignupError>> {
        Box::pin(SignupInvites::list(self))
    }
    fn revoke<'a>(
        &'a self,
        id: InvitationId,
        by: &'a UserId,
        now: Timestamp,
    ) -> Boxed<'a, Result<bool, SignupError>> {
        Box::pin(SignupInvites::revoke(self, id, by, now))
    }
    fn erase_person<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<u64, SignupError>> {
        Box::pin(SignupInvites::erase_person(self, person))
    }
}

/// The sign-up gate of the application: where the invitations are kept and how long one lasts. `None` in
/// [`AppConfig`](crate::AppConfig) (the default): there is no gate.
#[derive(Clone)]
pub struct SignupSettings {
    store: Arc<dyn SignupStore>,
    invite_days: u32,
    hook: Option<Arc<dyn SignupHook>>,
}

impl SignupSettings {
    /// A gate over `store`, whose invitations last `invite_days` days: 1 to [`MAX_INVITE_DAYS`] (a value
    /// outside is clamped into it).
    pub fn new(store: impl SignupInvites, invite_days: u32) -> Self {
        Self::shared(Arc::new(store), invite_days)
    }

    /// A gate over `store`, which is already shared.
    pub fn shared(store: Arc<dyn SignupStore>, invite_days: u32) -> Self {
        SignupSettings {
            store,
            invite_days: invite_days.clamp(1, MAX_INVITE_DAYS),
            hook: None,
        }
    }

    /// The operator's verification hook (`signup.hook`): asked, when a person redeems a good invitation,
    /// before the invitation is spent. Without one nobody is asked.
    #[must_use]
    pub fn with_hook(mut self, hook: Arc<dyn SignupHook>) -> Self {
        self.hook = Some(hook);
        self
    }
}

impl fmt::Debug for SignupSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignupSettings")
            .field("invite_days", &self.invite_days)
            .field("hook", &self.hook.is_some())
            .finish_non_exhaustive()
    }
}

/// Why a request about the sign-up gate is refused. None holds an address, a person, a digest or a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SignupRefusal {
    /// The deployment has no sign-up gate: 404 `signup_disabled`.
    #[error("sign-up is not gated on this deployment")]
    Disabled,
    /// The person is not admitted: 403 `signup_closed`.
    #[error("sign-up is closed: this deployment is by invitation only")]
    Closed,
    /// The invitation cannot be redeemed by this person: 403 `invitation_invalid`. One answer for a token that
    /// is wrong, spent, expired, revoked or another person's.
    #[error("this invitation cannot be used")]
    InvalidInvitation,
    /// There are the most open invitations there may be: 409 `too_many_invitations`.
    #[error("there are at most {limit} open invitations")]
    TooMany {
        /// The limit.
        limit: usize,
    },
    /// The store cannot be reached now: 503, and asking again can help.
    #[error("sign-up cannot be checked now")]
    Unavailable,
    /// The operator's verification hook said no: 403 `signup_denied`. The sentence is fixed: the hook's
    /// reason goes to the log and never to the person.
    #[error("sign-up was not allowed for this account")]
    Denied,
    /// The operator's verification hook gave no answer (a timeout, a failure, an answer that is not valid):
    /// 503 `signup_hook_unavailable`. The gate fails closed.
    #[error("sign-up cannot be checked now")]
    HookUnavailable,
    /// The operator's hook did not allow the person's first run on an agent that needs a proof (`signup.mode:
    /// verify`): 403 `verification_required`. The sentence is fixed, as for [`Denied`](Self::Denied).
    #[error("this account must be verified before it can use this agent")]
    Unproven,
}

impl Classify for SignupRefusal {
    fn class(&self) -> ErrorClass {
        match self {
            SignupRefusal::Disabled => ErrorClass::NotFound,
            SignupRefusal::Closed
            | SignupRefusal::InvalidInvitation
            | SignupRefusal::Denied
            | SignupRefusal::Unproven => ErrorClass::Forbidden,
            SignupRefusal::TooMany { .. } => ErrorClass::Rejected,
            SignupRefusal::Unavailable | SignupRefusal::HookUnavailable => ErrorClass::Transient,
        }
    }
}

/// An invitation just issued: the only value that holds the token. `Debug` shows nothing of the token.
pub struct CreatedInvitation {
    /// What the store kept: never the token.
    pub invitation: Invitation,
    secret: SecretString,
}

impl CreatedInvitation {
    /// The token, to be written into the one answer that shows it.
    pub fn secret(&self) -> &str {
        self.secret.expose_secret()
    }
}

impl fmt::Debug for CreatedInvitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CreatedInvitation")
            .field("invitation", &self.invitation)
            .finish_non_exhaustive()
    }
}

/// Where an invitation stands now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvitationState {
    /// Not used, not revoked, not expired.
    Open,
    /// Redeemed by the person it was for.
    Redeemed,
    /// Revoked by an operator (whether or not it had been redeemed).
    Revoked,
    /// Not redeemed and past its time.
    Expired,
}

impl InvitationState {
    /// The state of `invitation` at `now`: revoked first, then redeemed, then expired.
    pub fn of(invitation: &Invitation, now: Timestamp) -> Self {
        if invitation.revoked.is_some() {
            InvitationState::Revoked
        } else if invitation.redeemed.is_some() {
            InvitationState::Redeemed
        } else if invitation.expires_at <= now {
            InvitationState::Expired
        } else {
            InvitationState::Open
        }
    }

    /// The word the API writes.
    pub fn as_str(self) -> &'static str {
        match self {
            InvitationState::Open => "open",
            InvitationState::Redeemed => "redeemed",
            InvitationState::Revoked => "revoked",
            InvitationState::Expired => "expired",
        }
    }
}

pub(super) fn store_error(error: SignupError) -> AppError {
    match error {
        SignupError::TooMany { limit } => AppError::Signup(SignupRefusal::TooMany { limit }),
        _ => AppError::Signup(SignupRefusal::Unavailable),
    }
}

/// The SHA-256 digest of a token, as the store keeps it.
pub(super) fn digest_of(token: &str) -> Result<KeyDigest, AppError> {
    let hash = Sha256::digest(token.as_bytes());
    let mut hex = String::with_capacity(64);
    for byte in hash {
        hex.push(char::from(b"0123456789abcdef"[usize::from(byte >> 4)]));
        hex.push(char::from(b"0123456789abcdef"[usize::from(byte & 0xf)]));
    }
    KeyDigest::from_hex(&hex).map_err(|_| AppError::internal("a token digest is not a digest"))
}

/// The address an operator named, as the store keeps it: trimmed and lower-cased, one `@` with text on both
/// sides, no space or control character, at most [`MAX_INVITE_EMAIL_CHARS`].
fn normalise_email(raw: &str) -> Result<String, AppError> {
    let email = UserId::new(raw).as_str().to_owned();
    let shape = email.chars().count() >= 3
        && email.chars().count() <= MAX_INVITE_EMAIL_CHARS
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && email.matches('@').count() == 1
        && !email.starts_with('@')
        && !email.ends_with('@');
    if shape {
        Ok(email)
    } else {
        Err(AppError::Invalid(
            "`email` is an e-mail address: text, one `@`, text, with no space".to_owned(),
        ))
    }
}

/// The token an operator is shown: `inv_`, the id, `.` and 256 random bits.
fn make_token(ids: &dyn IdGen, id: InvitationId) -> SecretString {
    let mut bytes = [0_u8; 32];
    bytes[..16].copy_from_slice(&ids.new_token_bytes());
    bytes[16..].copy_from_slice(&ids.new_token_bytes());
    SecretString::from(format!(
        "{INVITE_TOKEN_PREFIX}{}.{}",
        id.0.simple(),
        URL_SAFE_NO_PAD.encode(bytes)
    ))
}

/// The id a token names, when it has the shape of one: exactly [`TOKEN_CHARS`] characters, the prefix, 32
/// lowercase hexadecimal characters, `.`, then 43 base64url characters.
fn id_of_token(token: &str) -> Option<InvitationId> {
    if token.len() != TOKEN_CHARS || !token.is_ascii() {
        return None;
    }
    let rest = token.strip_prefix(INVITE_TOKEN_PREFIX)?;
    let (id, secret) = (rest.get(..32)?, rest.get(33..)?);
    let ok = rest.as_bytes().get(32) == Some(&b'.')
        && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        && secret
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !ok {
        return None;
    }
    uuid::Uuid::parse_str(id).ok().map(InvitationId)
}

impl<P: Ports> App<P> {
    fn signup_settings(&self) -> Result<&SignupSettings, AppError> {
        self.cfg
            .signup
            .as_ref()
            .ok_or(AppError::Signup(SignupRefusal::Disabled))
    }

    /// Whether this deployment gates sign-up: what the web is told, so that it offers the redeem step.
    pub fn signup_gated(&self) -> bool {
        self.cfg.signup.is_some()
    }

    /// The gate, asked before anything is written for a person who starts or continues a run. Without a
    /// `signup` section it is `Ok` and reads nothing. A person whose roles hold `admin`, or who redeemed an
    /// invitation that stands, passes.
    ///
    /// # Errors
    /// [`AppError::Signup`] with [`SignupRefusal::Closed`], or [`SignupRefusal::Unavailable`] when the store
    /// cannot answer (the gate fails closed).
    pub(super) async fn check_signup(
        &self,
        access: &Access<'_>,
        who: &impl Requester,
    ) -> Result<(), AppError> {
        let Some(settings) = self.cfg.signup.as_ref() else {
            return Ok(());
        };
        if access.has(Permission::Admin) {
            return Ok(());
        }
        if settings
            .store
            .is_admitted(who.user())
            .await
            .map_err(store_error)?
        {
            Ok(())
        } else {
            Err(AppError::Signup(SignupRefusal::Closed))
        }
    }

    pub(super) fn require_admin(&self, who: &impl Requester) -> Result<(), AppError> {
        if self.access(who).has(Permission::Admin) {
            Ok(())
        } else {
            Err(AppError::missing_permission(Permission::Admin))
        }
    }

    /// Issues an invitation for `email` and returns its token **once**. Needs `admin`.
    ///
    /// # Errors
    /// [`AppError::Signup`] for a deployment with no gate, the cap, or a store that fails;
    /// [`AppError::Forbidden`] without `admin`; [`AppError::Invalid`] for an address of the wrong shape.
    pub async fn create_invitation(
        &self,
        who: &impl Requester,
        email: &str,
    ) -> Result<CreatedInvitation, AppError> {
        let settings = self.signup_settings()?;
        self.require_admin(who)?;
        let email = normalise_email(email)?;
        let now = self.ports().clock().now();
        let expires_at = now
            .checked_add(SignedDuration::from_hours(
                i64::from(settings.invite_days) * 24,
            ))
            .map_err(|_| AppError::internal("the expiry of an invitation is out of range"))?;
        let id = InvitationId(self.ports().ids().new_id());
        let secret = make_token(self.ports().ids(), id);
        let new = NewInvitation {
            id,
            email,
            digest: digest_of(secret.expose_secret())?,
            issued_by: who.user().clone(),
            issued_at: now,
            expires_at,
        };
        let invitation = settings
            .store
            .insert(&new, MAX_OPEN_INVITATIONS)
            .await
            .map_err(store_error)?;
        Ok(CreatedInvitation { invitation, secret })
    }

    /// The newest invitations, with where each stands. Needs `admin`. Never a token or a digest.
    ///
    /// # Errors
    /// [`AppError::Signup`]; [`AppError::Forbidden`] without `admin`.
    pub async fn list_invitations(
        &self,
        who: &impl Requester,
    ) -> Result<Vec<(Invitation, InvitationState)>, AppError> {
        let settings = self.signup_settings()?;
        self.require_admin(who)?;
        let now = self.ports().clock().now();
        let all = settings.store.list().await.map_err(store_error)?;
        Ok(all
            .into_iter()
            .map(|invitation| {
                let state = InvitationState::of(&invitation, now);
                (invitation, state)
            })
            .collect())
    }

    /// Revokes the invitation `id` and, with it, the admission it gave. Needs `admin`. An id that is not
    /// there, or was revoked already, is [`AppError::NotFound`].
    ///
    /// # Errors
    /// [`AppError::NotFound`]; [`AppError::Signup`]; [`AppError::Forbidden`] without `admin`.
    pub async fn revoke_invitation(
        &self,
        who: &impl Requester,
        id: InvitationId,
    ) -> Result<(), AppError> {
        let settings = self.signup_settings()?;
        self.require_admin(who)?;
        let now = self.ports().clock().now();
        let done = settings
            .store
            .revoke(id, who.user(), now)
            .await
            .map_err(store_error)?;
        if done {
            Ok(())
        } else {
            Err(AppError::NotFound)
        }
    }

    /// Redeems `token` for the caller: admitted when the token is good **and** the invitation is for the
    /// caller's key. Every failure is [`SignupRefusal::InvalidInvitation`].
    ///
    /// The digest kept for the token's id is compared with the token's in constant time, and a token whose
    /// id is unknown is compared with a stand-in all the same, so the time says nothing. The single use is
    /// the store's one atomic step.
    ///
    /// # Errors
    /// [`AppError::Signup`].
    pub async fn redeem_invitation(
        &self,
        who: &impl Requester,
        token: &str,
    ) -> Result<(), AppError> {
        let settings = self.signup_settings()?;
        let presented = digest_of(token)?;
        let invalid = AppError::Signup(SignupRefusal::InvalidInvitation);
        let Some(id) = id_of_token(token) else {
            return Err(invalid);
        };
        let kept = settings.store.digest_of(id).await.map_err(store_error)?;
        let stand_in = KeyDigest::from_hex(&"0".repeat(64))
            .map_err(|_| AppError::internal("a stand-in digest is not a digest"))?;
        let known = kept.is_some();
        let kept = kept.unwrap_or(stand_in);
        let same = bool::from(
            kept.as_str()
                .as_bytes()
                .ct_eq(presented.as_str().as_bytes()),
        );
        if !(same && known) {
            return Err(invalid);
        }
        // The operator's hook, after the token is known good and before it is spent: a `deny` leaves the
        // invitation open, and a hook that fails leaves it open too.
        if let Some(hook) = settings.hook.as_ref() {
            // only for a redemption that can succeed: this person, with an invitation that is for them and
            // open. A token in the wrong hands never makes the operator's hook say anything about anybody.
            let now = self.ports().clock().now();
            if !settings
                .store
                .redeemable(id, who.user(), now)
                .await
                .map_err(store_error)?
            {
                return Err(invalid);
            }
            let person = Person {
                email: who.user().as_str().to_owned(),
                subject: who.subject().map(str::to_owned),
            };
            match hook.check(&person).await {
                Ok(Verdict::Allow) => {}
                Ok(Verdict::Deny { reason }) => {
                    tracing::info!(
                        reason = reason.as_deref().unwrap_or("none"),
                        "the sign-up hook denied a sign-up"
                    );
                    return Err(AppError::Signup(SignupRefusal::Denied));
                }
                Err(error) => {
                    tracing::warn!(kind = error.kind(), "the sign-up hook gave no verdict");
                    return Err(AppError::Signup(SignupRefusal::HookUnavailable));
                }
            }
        }
        let now = self.ports().clock().now();
        let won = settings
            .store
            .redeem(id, who.user(), now)
            .await
            .map_err(store_error)?;
        if won { Ok(()) } else { Err(invalid) }
    }

    /// Deletes what names `owner` in the invitations, for the erasure of an account. How many.
    pub(super) async fn erase_signup_of(&self, owner: &UserId) -> Result<u64, AppError> {
        let kept = self.cfg.erase_stores.as_ref().map(|s| &s.signup);
        let Some(store) = kept.or_else(|| self.cfg.signup.as_ref().map(|s| &s.store)) else {
            return Ok(0);
        };
        store.erase_person(owner).await.map_err(store_error)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_token_has_one_shape_and_names_its_id() {
        let id = InvitationId(uuid::Uuid::now_v7());
        let good = format!("inv_{}.{}", id.0.simple(), "A".repeat(43));
        assert_eq!(id_of_token(&good), Some(id));
        for bad in [
            String::new(),
            good.replace("inv_", "ak_x"),
            good.replace('.', "_"),
            good.to_uppercase(),
            format!("{good}A"),
            good[..good.len() - 1].to_owned(),
            good.replace('A', "+"),
        ] {
            assert_eq!(id_of_token(&bad), None, "{bad}");
        }
    }

    #[test]
    fn an_address_is_trimmed_lowercased_and_shaped() {
        assert_eq!(
            normalise_email("  Alice@Example.COM ").unwrap(),
            "alice@example.com"
        );
        for bad in ["", "a", "@x", "x@", "a@@b", "a b@c", "a@b@c", "a\u{7}@b"] {
            assert!(normalise_email(bad).is_err(), "{bad:?}");
        }
        assert!(normalise_email(&format!("{}@x", "a".repeat(260))).is_err());
    }

    #[test]
    fn the_state_is_revoked_then_redeemed_then_expired() {
        let t = |s| Timestamp::from_second(s).unwrap();
        let mut i = Invitation {
            id: InvitationId(uuid::Uuid::nil()),
            email: "a@b".into(),
            issued_by: UserId::new("op@x"),
            issued_at: t(0),
            expires_at: t(100),
            redeemed: None,
            revoked: None,
        };
        assert_eq!(InvitationState::of(&i, t(50)), InvitationState::Open);
        assert_eq!(InvitationState::of(&i, t(100)), InvitationState::Expired);
        i.redeemed = Some((t(10), UserId::new("a@b")));
        assert_eq!(InvitationState::of(&i, t(500)), InvitationState::Redeemed);
        i.revoked = Some((t(20), UserId::new("op@x")));
        assert_eq!(InvitationState::of(&i, t(50)), InvitationState::Revoked);
    }
}
