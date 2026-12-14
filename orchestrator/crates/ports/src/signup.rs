//! The sign-up port: the invitations an operator issues and who they admitted (issue #295; `signup`
//! section of the configuration; ADR 0009).
//!
//! An operator issues an invitation for one e-mail address. The application makes the token, shows it
//! **once** in the answer of that one call, and hands this store only what cannot be turned back into it:
//! the SHA-256 digest. The person who holds the token redeems it **as the person it was issued for**: the
//! store admits them only when the invitation is for the verified identity of the caller (the owner key,
//! normally the e-mail of the token). One row is the whole record: who issued it and when, when it
//! expires, who redeemed it and when, and who revoked it and when. Nothing is deleted by a revoke.
//!
//! | Call | Does |
//! |---|---|
//! | [`insert`](SignupInvites::insert) | Keeps a new invitation, refused past the cap of open ones. |
//! | [`digest_of`](SignupInvites::digest_of) | The digest kept for an id, so that the application compares it in constant time. |
//! | [`redeem`](SignupInvites::redeem) | Admits a person with an invitation, **once**. |
//! | [`is_admitted`](SignupInvites::is_admitted) | Whether a person was admitted and not revoked since. |
//! | [`list`](SignupInvites::list) | The newest invitations, never a digest. |
//! | [`revoke`](SignupInvites::revoke) | Ends an invitation, and the admission it gave. |
//! | [`erase_person`](SignupInvites::erase_person) | Deletes what names a person (the erasure of an account, ADR 0098). |
//!
//! # What an implementation owes
//!
//! - **Single use.** Of any number of [`redeem`](SignupInvites::redeem) calls for one invitation, at most
//!   one is `true`: the check and the mark are one atomic step.
//! - **Only the right person, only while good.** `redeem` is `true` only when the invitation exists, is
//!   not redeemed, not revoked and not expired at `now`, **and** its e-mail is the caller's. Every other
//!   case is the same `false`: a caller cannot tell a wrong person from a spent token.
//! - **A revoke ends the admission** the invitation gave: [`is_admitted`](SignupInvites::is_admitted) is
//!   `false` for the person afterwards.
//! - **Nothing in an error, a log line or a `Debug` names an e-mail, a person, a digest or a token.**

use std::fmt;
use std::future::Future;

use jiff::Timestamp;
use orch_core::{BoxError, Classify, ErrorClass, UserId};
use uuid::Uuid;

use crate::KeyDigest;

/// The most characters of an e-mail address (RFC 5321: 254).
pub const MAX_INVITE_EMAIL_CHARS: usize = 254;
/// The most open invitations (not redeemed, not revoked, not expired) there may be at a time.
pub const MAX_OPEN_INVITATIONS: usize = 1000;
/// The most invitations [`SignupInvites::list`] returns.
pub const MAX_LISTED_INVITATIONS: usize = 500;

/// The id of an invitation: not secret, and what an operator revokes it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InvitationId(pub Uuid);

impl fmt::Display for InvitationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// An invitation to keep. The application made the token and shows it once; this is all the store gets
/// of it.
#[derive(Clone)]
pub struct NewInvitation {
    /// The id to give it.
    pub id: InvitationId,
    /// The address it is for: trimmed and lower-cased, 3 to [`MAX_INVITE_EMAIL_CHARS`] characters, one
    /// `@`, no space or control character. It is the owner key the redeeming person must have.
    pub email: String,
    /// The SHA-256 digest of the token.
    pub digest: KeyDigest,
    /// The operator who issued it.
    pub issued_by: UserId,
    /// When it was issued.
    pub issued_at: Timestamp,
    /// When it stops being good; after `issued_at`.
    pub expires_at: Timestamp,
}

impl fmt::Debug for NewInvitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewInvitation")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// An invitation as a read returns it: never the token and never its digest.
#[derive(Clone, PartialEq, Eq)]
pub struct Invitation {
    /// The id.
    pub id: InvitationId,
    /// The address it is for.
    pub email: String,
    /// The operator who issued it.
    pub issued_by: UserId,
    /// When it was issued.
    pub issued_at: Timestamp,
    /// When it stops being good.
    pub expires_at: Timestamp,
    /// When it was redeemed and by whom: both or neither.
    pub redeemed: Option<(Timestamp, UserId)>,
    /// When it was revoked and by whom: both or neither.
    pub revoked: Option<(Timestamp, UserId)>,
}

impl fmt::Debug for Invitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Invitation")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Why a call of the store failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SignupError {
    /// There are already the most open invitations there may be; nothing was written.
    #[error("there are at most {limit} open invitations")]
    TooMany {
        /// The limit the call was given.
        limit: usize,
    },
    /// The store could not be reached or failed. Nothing was changed.
    #[error("the store of invitations is unavailable: {detail}")]
    Unavailable {
        /// What was attempted, without e-mails, people, digests or tokens.
        detail: String,
        /// The lower error.
        #[source]
        source: Option<BoxError>,
    },
}

impl SignupError {
    /// The store failed or could not be reached.
    pub fn unavailable(detail: impl Into<String>) -> Self {
        SignupError::Unavailable {
            detail: detail.into(),
            source: None,
        }
    }

    /// Keeps `source` as the cause of an `Unavailable` error; `TooMany` is returned unchanged.
    #[must_use]
    pub fn with_source(self, source: impl Into<BoxError>) -> Self {
        match self {
            SignupError::Unavailable { detail, .. } => SignupError::Unavailable {
                detail,
                source: Some(source.into()),
            },
            other @ SignupError::TooMany { .. } => other,
        }
    }
}

impl Classify for SignupError {
    fn class(&self) -> ErrorClass {
        match self {
            SignupError::TooMany { .. } => ErrorClass::Rejected,
            SignupError::Unavailable { .. } => ErrorClass::Transient,
        }
    }
}

/// The invitations of the sign-up gate. See the module's docs for what an implementation owes.
pub trait SignupInvites: Send + Sync + 'static {
    /// Keeps `invitation`, when fewer than `max_open` invitations are open at its `issued_at`.
    ///
    /// # Errors
    /// [`SignupError::TooMany`] (nothing is written); [`SignupError::Unavailable`].
    fn insert(
        &self,
        invitation: &NewInvitation,
        max_open: usize,
    ) -> impl Future<Output = Result<Invitation, SignupError>> + Send;

    /// The digest kept for `id`, or `None` for an id that is not there. It is read to be compared in
    /// constant time by the caller and goes nowhere else.
    ///
    /// # Errors
    /// [`SignupError::Unavailable`].
    fn digest_of(
        &self,
        id: InvitationId,
    ) -> impl Future<Output = Result<Option<KeyDigest>, SignupError>> + Send;

    /// Whether [`redeem`](SignupInvites::redeem) would admit `person` with `id` at `now`: the invitation
    /// exists, is for `person`'s key, and is not redeemed, revoked or expired. Changes nothing. It lets the
    /// caller do a step between the check and the spend (the operator's hook) only for a redemption that can
    /// succeed; the spend itself stays the one atomic [`redeem`](SignupInvites::redeem).
    ///
    /// # Errors
    /// [`SignupError::Unavailable`].
    fn redeemable(
        &self,
        id: InvitationId,
        person: &UserId,
        now: Timestamp,
    ) -> impl Future<Output = Result<bool, SignupError>> + Send;

    /// Admits `person` with the invitation `id`, once: `true` when the invitation exists, is for
    /// `person`'s key, and is not redeemed, revoked or expired at `now`; it is then marked redeemed.
    /// Every other case is `false`.
    ///
    /// # Errors
    /// [`SignupError::Unavailable`].
    fn redeem(
        &self,
        id: InvitationId,
        person: &UserId,
        now: Timestamp,
    ) -> impl Future<Output = Result<bool, SignupError>> + Send;

    /// Whether `person` redeemed an invitation that has not been revoked since.
    ///
    /// # Errors
    /// [`SignupError::Unavailable`].
    fn is_admitted(
        &self,
        person: &UserId,
    ) -> impl Future<Output = Result<bool, SignupError>> + Send;

    /// The newest invitations, at most [`MAX_LISTED_INVITATIONS`].
    ///
    /// # Errors
    /// [`SignupError::Unavailable`].
    fn list(&self) -> impl Future<Output = Result<Vec<Invitation>, SignupError>> + Send;

    /// Revokes the invitation `id` as `by` at `now`: the row stays, marked. `true` when there was one
    /// that was not revoked yet, `false` for an id that is not there or was revoked already.
    ///
    /// # Errors
    /// [`SignupError::Unavailable`].
    fn revoke(
        &self,
        id: InvitationId,
        by: &UserId,
        now: Timestamp,
    ) -> impl Future<Output = Result<bool, SignupError>> + Send;

    /// Deletes the invitations that name `person` as their address or as who redeemed them; how many.
    /// Idempotent. An invitation `person` issued stays: it names an operator's act, not their data.
    ///
    /// # Errors
    /// [`SignupError::Unavailable`].
    fn erase_person(
        &self,
        person: &UserId,
    ) -> impl Future<Output = Result<u64, SignupError>> + Send;
}
