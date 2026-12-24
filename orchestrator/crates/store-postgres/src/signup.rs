//! `SignupInvites` over Postgres: the invitations of the sign-up gate, kept as digests (issue #295).

use crate::codec::{to_db, ts};
use crate::error::{DbFailure, SqlError};
use crate::sql::{PgPool, query, query_as};
use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::{
    Invitation, InvitationId, KeyDigest, MAX_LISTED_INVITATIONS, NewInvitation, SignupError,
    SignupInvites,
};
use uuid::Uuid;

/// An invitation as a read returns it.
type Row = (
    Uuid,
    String,
    String,
    Timestamp,
    Timestamp,
    Option<Timestamp>,
    Option<String>,
    Option<Timestamp>,
    Option<String>,
);

/// [`SignupInvites`] in the orchestrator's own Postgres: one row per invitation in `signup_invitations`,
/// created by [`PgStore::migrate`](crate::PgStore::migrate) (migration `0062`).
///
/// Cheap to clone: clones share the pool. It holds **no token**: only the SHA-256 digest of each.
///
/// - **[`redeem`](SignupInvites::redeem) is one statement**: a conditional `UPDATE` (not redeemed, not
///   revoked, not expired, for this person's key) feeds the `INSERT` of the admission, so of any number of
///   callers at once at most one wins.
/// - **The cap of open invitations is one statement** (`INSERT ... SELECT ... WHERE count < max`). It is
///   not serialised across writers, so writers at the same instant may overshoot it by their number; an
///   operator is the only writer and the cap is a bound on storage, not a security check.
/// - **Every value is a bound parameter.** A driver's error that carries a row is not kept as the source:
///   the source is its message and SQLSTATE only.
#[derive(Clone, Debug)]
pub struct PgSignupInvites {
    pool: PgPool,
}

impl PgSignupInvites {
    /// The store over `pool`. The table is created by [`PgStore::migrate`](crate::PgStore::migrate); this
    /// does not migrate.
    pub fn from_pool(pool: PgPool) -> Self {
        PgSignupInvites { pool }
    }
}

fn invitation_of(row: Row) -> Invitation {
    let (
        id,
        email,
        issued_by,
        issued_at,
        expires_at,
        redeemed_at,
        redeemed_by,
        revoked_at,
        revoked_by,
    ) = row;
    Invitation {
        id: InvitationId(id),
        email,
        issued_by: UserId::new(&issued_by),
        issued_at,
        expires_at,
        redeemed: redeemed_at
            .zip(redeemed_by)
            .map(|(at, by)| (at, UserId::new(&by))),
        revoked: revoked_at
            .zip(revoked_by)
            .map(|(at, by)| (at, UserId::new(&by))),
    }
}

impl SignupInvites for PgSignupInvites {
    async fn insert(
        &self,
        invitation: &NewInvitation,
        max_open: usize,
    ) -> Result<Invitation, SignupError> {
        let issued = to_db(invitation.issued_at);
        let limit = i64::try_from(max_open).unwrap_or(i64::MAX);
        let done = query(
            "INSERT INTO signup_invitations (id, email, digest, issued_by, issued_at, expires_at) \
             SELECT $1, $2, $3, $4, $5, $6 \
             WHERE (SELECT count(*) FROM signup_invitations \
                    WHERE redeemed_at IS NULL AND revoked_at IS NULL AND expires_at > $5) < $7",
        )
        .bind(invitation.id.0)
        .bind(invitation.email.as_str())
        .bind(invitation.digest.as_str())
        .bind(invitation.issued_by.as_str())
        .bind(issued)
        .bind(to_db(invitation.expires_at))
        .bind(limit)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        if done.rows_affected() == 0 {
            return Err(SignupError::TooMany { limit: max_open });
        }
        Ok(Invitation {
            id: invitation.id,
            email: invitation.email.clone(),
            issued_by: invitation.issued_by.clone(),
            issued_at: ts(invitation.issued_at),
            expires_at: ts(invitation.expires_at),
            redeemed: None,
            revoked: None,
        })
    }

    async fn digest_of(&self, id: InvitationId) -> Result<Option<KeyDigest>, SignupError> {
        let row: Option<(String,)> =
            query_as("SELECT digest FROM signup_invitations WHERE id = $1")
                .bind(id.0)
                .fetch_optional(&self.pool)
                .await
                .map_err(db_err)?;
        row.map(|(hex,)| {
            KeyDigest::from_hex(&hex)
                .map_err(|_| SignupError::unavailable("a kept digest is not a digest"))
        })
        .transpose()
    }

    async fn redeemable(
        &self,
        id: InvitationId,
        person: &UserId,
        now: Timestamp,
    ) -> Result<bool, SignupError> {
        let (found,): (bool,) = query_as(
            "SELECT EXISTS (SELECT 1 FROM signup_invitations \
               WHERE id = $1 AND email = $2 AND redeemed_at IS NULL AND revoked_at IS NULL \
                 AND expires_at > $3)",
        )
        .bind(id.0)
        .bind(person.as_str())
        .bind(to_db(now))
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(found)
    }

    async fn redeem(
        &self,
        id: InvitationId,
        person: &UserId,
        now: Timestamp,
    ) -> Result<bool, SignupError> {
        let done = query(
            "WITH won AS ( \
                UPDATE signup_invitations SET redeemed_at = $3 \
                WHERE id = $1 AND email = $2 AND redeemed_at IS NULL AND revoked_at IS NULL \
                  AND expires_at > $3 \
                RETURNING id) \
             INSERT INTO signup_admissions (invitation_id, owner, admitted_at) \
             SELECT id, $2, $3 FROM won",
        )
        .bind(id.0)
        .bind(person.as_str())
        .bind(to_db(now))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(done.rows_affected() == 1)
    }

    async fn is_admitted(&self, person: &UserId) -> Result<bool, SignupError> {
        let (found,): (bool,) = query_as(
            "SELECT EXISTS (SELECT 1 FROM signup_admissions a \
               JOIN signup_invitations i ON i.id = a.invitation_id \
               WHERE a.owner = $1 AND i.revoked_at IS NULL)",
        )
        .bind(person.as_str())
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(found)
    }

    async fn list(&self) -> Result<Vec<Invitation>, SignupError> {
        let rows: Vec<Row> = query_as(
            "SELECT i.id, i.email, i.issued_by, i.issued_at, i.expires_at, i.redeemed_at, a.owner, \
                    i.revoked_at, i.revoked_by \
             FROM signup_invitations i LEFT JOIN signup_admissions a ON a.invitation_id = i.id \
             ORDER BY i.issued_at DESC, i.id DESC LIMIT $1",
        )
        .bind(i64::try_from(MAX_LISTED_INVITATIONS).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(invitation_of).collect())
    }

    async fn revoke(
        &self,
        id: InvitationId,
        by: &UserId,
        now: Timestamp,
    ) -> Result<bool, SignupError> {
        let done = query(
            "UPDATE signup_invitations SET revoked_at = $3, revoked_by = $2 \
             WHERE id = $1 AND revoked_at IS NULL",
        )
        .bind(id.0)
        .bind(by.as_str())
        .bind(to_db(now))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(done.rows_affected() == 1)
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, SignupError> {
        // the admissions go with their invitation (ON DELETE CASCADE)
        let done = query(
            "DELETE FROM signup_invitations WHERE email = $1 \
             OR id IN (SELECT invitation_id FROM signup_admissions WHERE owner = $1)",
        )
        .bind(person.as_str())
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(done.rows_affected())
    }
}

/// A driver's error as the port says it: `Unavailable`, with a sentence that names nothing.
pub(crate) fn db_err(err: SqlError) -> SignupError {
    let failure = DbFailure::of(&err);
    let detail = match failure.code() {
        Some(_) => "the database refused the request",
        None => "the database cannot be reached",
    };
    SignupError::unavailable(detail).with_source(failure)
}
