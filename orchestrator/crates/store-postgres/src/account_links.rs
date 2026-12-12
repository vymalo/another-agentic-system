//! `AccountLinks` over Postgres: who linked which external account, no secret (ADR 0064, decision 4;
//! slice 3a of #279).

use std::time::Duration;

use crate::codec::{to_db, ts};
use crate::error::{DbFailure, SqlError, is_unique_violation};
use crate::sql::{PgPool, Tx, query, query_as};
use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::{
    AccountLink, AccountLinkError, AccountLinks, ExternalId, ExternalLogin, LinkProvider, LinkState,
};

/// How long a statement waits for a lock before it gives up as [`AccountLinkError::Unavailable`]:
/// two seconds, as the other per-person tables' writes. A lock on these rows is held for
/// milliseconds, so a wait that long is somebody's hand-made transaction.
pub const ACCOUNT_LINKS_LOCK_TIMEOUT: Duration = Duration::from_secs(2);

/// SQLSTATE `55P03`, `lock_not_available`: what a statement fails with when `lock_timeout` ends its
/// wait for a lock.
const LOCK_NOT_AVAILABLE: &str = "55P03";

/// The constraint of the migration that says one account links to one person.
const ACCOUNT_KEY: &str = "account_links_account_key";

/// A link as a read returns it: the id's bits, the login, the state and the two times.
type LinkRow = (i64, String, String, Timestamp, Timestamp);

/// [`AccountLinks`] in the orchestrator's own Postgres: one row per person and provider in
/// `account_links`, created by [`PgStore::migrate`](crate::PgStore::migrate) (migration `0057`, one
/// history for the whole schema).
///
/// Cheap to clone: clones share the pool. It holds **no secret**: the tokens are sealed in the secret
/// store and the authorization that has begun is a pending authorization.
///
/// - **[`put`](AccountLinks::put) is one statement**, `INSERT … ON CONFLICT (owner, provider) DO UPDATE`:
///   the person's own link is replaced whatever its state or account. An account another person holds
///   fails the unique constraint `(provider, external_id)`; the statement changes nothing and the
///   failure is read as [`AccountLinkError::AccountTaken`]. Of any number of people who link one
///   account at the same time the index lets exactly one through, in this process or another.
/// - **[`mark_needs_relink`](AccountLinks::mark_needs_relink) is one `UPDATE`** whose `WHERE` names the
///   owner, the provider, the account **and** the state `linked`.
/// - **Every statement names the owner** and binds every value as a parameter: another person's link
///   is not there, and no text of a caller is part of a statement.
/// - **The id of an account is stored as the signed number with the same bits**: one to one, so
///   equality and uniqueness are the port's.
/// - **Every write is its own `READ COMMITTED` transaction** with [`ACCOUNT_LINKS_LOCK_TIMEOUT`].
/// - **A driver's error that carries a row is not kept as the source**: Postgres puts the failing row
///   in the `DETAIL` of a constraint violation, so for an error the server answered the source is its
///   message and its SQLSTATE, which hold no value.
#[derive(Clone, Debug)]
pub struct PgAccountLinks {
    pool: PgPool,
}

impl PgAccountLinks {
    /// The store over `pool` (the orchestrator's own, shared with the thread store, or one that pins a
    /// `search_path` in a test). The table is created by [`PgStore::migrate`](crate::PgStore::migrate);
    /// this does not migrate.
    pub fn from_pool(pool: PgPool) -> Self {
        PgAccountLinks { pool }
    }

    /// The underlying pool.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Begins a write's transaction: `READ COMMITTED`, with the wait for a lock bounded.
    async fn begin(&self) -> Result<Tx, AccountLinkError> {
        let mut tx = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
            .await
            .map_err(db_err)?;
        let bounded = query(format!(
            "SET LOCAL lock_timeout = '{}ms'",
            ACCOUNT_LINKS_LOCK_TIMEOUT.as_millis()
        ))
        .execute(&mut *tx)
        .await;
        if let Err(err) = bounded {
            // do not leave the connection to the pool's drop path with an aborted transaction
            let _ = tx.rollback().await;
            return Err(db_err(err));
        }
        Ok(tx)
    }
}

/// The id as the column keeps it: the same 64 bits, read as signed.
fn id_to_db(id: ExternalId) -> i64 {
    i64::from_ne_bytes(id.get().to_ne_bytes())
}

/// The id of a column: the same 64 bits, read as unsigned.
fn id_from_db(stored: i64) -> ExternalId {
    ExternalId::new(u64::from_ne_bytes(stored.to_ne_bytes()))
}

impl AccountLinks for PgAccountLinks {
    async fn get(
        &self,
        owner: &UserId,
        provider: LinkProvider,
    ) -> Result<Option<AccountLink>, AccountLinkError> {
        let row: Option<LinkRow> = query_as(
            "SELECT external_id, login, state, linked_at, updated_at \
             FROM account_links WHERE owner = $1 AND provider = $2",
        )
        .bind(owner.as_str())
        .bind(provider.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        let Some((id, login, state, linked_at, updated_at)) = row else {
            return Ok(None);
        };
        // a value the table's checks let through is a login and a state; one that is not (a repair by
        // hand with a check dropped) is a row nobody can use, and is not copied into a message
        let undecodable =
            || AccountLinkError::unavailable("a row of the account links does not decode");
        Ok(Some(AccountLink::from_stored(
            owner.clone(),
            provider,
            id_from_db(id),
            ExternalLogin::new(&login).map_err(|_| undecodable())?,
            LinkState::parse(&state).ok_or_else(undecodable)?,
            linked_at,
            updated_at,
        )))
    }

    async fn put(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        id: ExternalId,
        login: &ExternalLogin,
        now: Timestamp,
    ) -> Result<AccountLink, AccountLinkError> {
        let mut tx = self.begin().await?;
        let written = query(
            "INSERT INTO account_links \
               (owner, provider, external_id, login, state, linked_at, updated_at) \
             VALUES ($1, $2, $3, $4, 'linked', $5, $5) \
             ON CONFLICT (owner, provider) DO UPDATE SET \
               external_id = EXCLUDED.external_id, login = EXCLUDED.login, state = 'linked', \
               linked_at = EXCLUDED.linked_at, updated_at = EXCLUDED.updated_at",
        )
        .bind(owner.as_str())
        .bind(provider.as_str())
        .bind(id_to_db(id))
        .bind(login.as_str())
        .bind(to_db(now))
        .execute(&mut *tx)
        .await;
        if let Err(err) = written {
            let _ = tx.rollback().await;
            if is_unique_violation(&err, Some(ACCOUNT_KEY)) {
                return Err(AccountLinkError::AccountTaken);
            }
            return Err(db_err(err));
        }
        tx.commit().await.map_err(db_err)?;
        Ok(AccountLink::from_stored(
            owner.clone(),
            provider,
            id,
            login.clone(),
            LinkState::Linked,
            ts(now),
            ts(now),
        ))
    }

    async fn mark_needs_relink(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        id: ExternalId,
        now: Timestamp,
    ) -> Result<bool, AccountLinkError> {
        let mut tx = self.begin().await?;
        let marked = query(
            "UPDATE account_links SET state = 'needs_relink', updated_at = $4 \
             WHERE owner = $1 AND provider = $2 AND external_id = $3 AND state = 'linked'",
        )
        .bind(owner.as_str())
        .bind(provider.as_str())
        .bind(id_to_db(id))
        .bind(to_db(now))
        .execute(&mut *tx)
        .await;
        let changed = match marked {
            Ok(done) => done.rows_affected() > 0,
            Err(err) => {
                let _ = tx.rollback().await;
                return Err(db_err(err));
            }
        };
        tx.commit().await.map_err(db_err)?;
        Ok(changed)
    }

    async fn remove(
        &self,
        owner: &UserId,
        provider: LinkProvider,
    ) -> Result<bool, AccountLinkError> {
        let mut tx = self.begin().await?;
        let removed = query("DELETE FROM account_links WHERE owner = $1 AND provider = $2")
            .bind(owner.as_str())
            .bind(provider.as_str())
            .execute(&mut *tx)
            .await;
        let gone = match removed {
            Ok(done) => done.rows_affected() > 0,
            Err(err) => {
                let _ = tx.rollback().await;
                return Err(db_err(err));
            }
        };
        tx.commit().await.map_err(db_err)?;
        Ok(gone)
    }
}

/// A driver error as the port says it. Everything is `Unavailable` (a store that cannot do it now,
/// and a statement it refuses, which for this table is a bug and not the caller's), with a sentence
/// that names nothing. The source is the failure as this crate keeps it: for an error the server
/// answered, its severity, message and SQLSTATE, never its `DETAIL`, which carries the failing row.
fn db_err(err: SqlError) -> AccountLinkError {
    let failure = DbFailure::of(&err);
    let detail = match failure.code() {
        Some(LOCK_NOT_AVAILABLE) => {
            "the account links are locked by another writer for longer than a statement waits; try again"
        }
        Some(_) => "the database refused the request",
        None => "the database cannot be reached",
    };
    AccountLinkError::unavailable(detail).with_source(failure)
}
