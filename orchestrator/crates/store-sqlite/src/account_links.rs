//! `AccountLinks` over SQLite: who linked which external account, no secret (ADR 0064, decision 4;
//! slice 3a of #279), the SQLite form of `store-postgres/src/account_links.rs`.
//!
//! The table is `account_links` (migration `0020`), **beside the log**: no event records a link, a
//! fork does not inherit it and deleting a thread erases nothing of it. It holds no secret: the
//! tokens are sealed in the secret store and the authorization that has begun is a pending
//! authorization.
//!
//! What each call does, and why it is the Postgres adapter's semantics:
//!
//! - **[`put`](AccountLinks::put) is one `BEGIN IMMEDIATE` transaction** with one statement,
//!   `INSERT … ON CONFLICT (owner, provider) DO UPDATE`: the person's own link is replaced whatever
//!   its state or account. An account another person holds fails the unique index
//!   `UNIQUE (provider, external_id)`, the statement changes nothing, and the failure is read as
//!   [`AccountLinkError::AccountTaken`]. The index is the guard: it holds with one writer or many.
//! - **[`mark_needs_relink`](AccountLinks::mark_needs_relink) is one `UPDATE`** whose `WHERE` names the
//!   owner, the provider, the account **and** the state `linked`, so a late mark never touches a link
//!   of another account or one that already needs the person.
//! - **Every statement names the owner** (`WHERE owner = ?1`): another person's link is not there.
//!   Statements are parameterised and no text of a caller is part of one.
//! - **The id of an account is stored as the signed number with the same bits** (`u64` to `i64`): one
//!   to one, so equality and uniqueness are the port's.
//! - **Times are microseconds**, rounded as the other adapters of this crate round them, so what a
//!   `put` returns is what a `get` reads.
//! - **Nothing of an error names an owner, an id or a login**: the driver's failure is the source and
//!   SQLite's messages hold no bound parameter. A row that does not decode (a repair by hand with a
//!   check dropped) is `Unavailable` and is not copied into a message.

use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::{
    AccountLink, AccountLinkError, AccountLinks, ExternalId, ExternalLogin, LinkProvider,
    LinkState, StoreError,
};
use rusqlite::{OptionalExtension, params};

use crate::SqliteStore;
use crate::codec::{from_db, to_db, ts};
use crate::error::{store_err, unique_on};
use crate::store::write;

/// The id as the column keeps it: the same 64 bits, read as signed.
fn id_to_db(id: ExternalId) -> i64 {
    i64::from_ne_bytes(id.get().to_ne_bytes())
}

/// The id of a column: the same 64 bits, read as unsigned.
fn id_from_db(stored: i64) -> ExternalId {
    ExternalId::new(u64::from_ne_bytes(stored.to_ne_bytes()))
}

impl AccountLinks for SqliteStore {
    async fn get(
        &self,
        owner: &UserId,
        provider: LinkProvider,
    ) -> Result<Option<AccountLink>, AccountLinkError> {
        let owner = owner.clone();
        self.call(move |conn| {
            let row: Option<(i64, String, String, i64, i64)> = conn
                .query_row(
                    "SELECT external_id, login, state, linked_at, updated_at \
                     FROM account_links WHERE owner = ?1 AND provider = ?2",
                    params![owner.as_str(), provider.as_str()],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                )
                .optional()
                .map_err(store_err)?;
            row.map(|(id, login, state, linked_at, updated_at)| {
                // a value the table's checks let through is a login and a state; one that is not is
                // a row nobody can use, and is not copied into a message
                let corrupt = || StoreError::corrupt("a row of the account links does not decode");
                Ok(AccountLink::from_stored(
                    owner.clone(),
                    provider,
                    id_from_db(id),
                    ExternalLogin::new(&login).map_err(|_| corrupt())?,
                    LinkState::parse(&state).ok_or_else(corrupt)?,
                    from_db(linked_at)?,
                    from_db(updated_at)?,
                ))
            })
            .transpose()
        })
        .await
        .map_err(port_err)
    }

    async fn put(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        id: ExternalId,
        login: &ExternalLogin,
        now: Timestamp,
    ) -> Result<AccountLink, AccountLinkError> {
        let (owner_text, login_text) = (owner.as_str().to_owned(), login.as_str().to_owned());
        let taken = self
            .call(move |conn| {
                write(conn, |tx| {
                    let now = to_db(now)?;
                    let done = tx.execute(
                        "INSERT INTO account_links \
                           (owner, provider, external_id, login, state, linked_at, updated_at) \
                         VALUES (?1, ?2, ?3, ?4, 'linked', ?5, ?5) \
                         ON CONFLICT (owner, provider) DO UPDATE SET \
                           external_id = excluded.external_id, login = excluded.login, \
                           state = 'linked', linked_at = excluded.linked_at, \
                           updated_at = excluded.updated_at",
                        params![owner_text, provider.as_str(), id_to_db(id), login_text, now],
                    );
                    match done {
                        Ok(_) => Ok(false),
                        Err(e) if unique_on(&e, "account_links.external_id") => Ok(true),
                        Err(e) => Err(store_err(e)),
                    }
                })
            })
            .await
            .map_err(port_err)?;
        if taken {
            return Err(AccountLinkError::AccountTaken);
        }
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
        let owner = owner.as_str().to_owned();
        self.call(move |conn| {
            write(conn, |tx| {
                let changed = tx
                    .execute(
                        "UPDATE account_links SET state = 'needs_relink', updated_at = ?4 \
                         WHERE owner = ?1 AND provider = ?2 AND external_id = ?3 \
                           AND state = 'linked'",
                        params![owner, provider.as_str(), id_to_db(id), to_db(now)?],
                    )
                    .map_err(store_err)?;
                Ok(changed > 0)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn remove(
        &self,
        owner: &UserId,
        provider: LinkProvider,
    ) -> Result<bool, AccountLinkError> {
        let owner = owner.as_str().to_owned();
        self.call(move |conn| {
            write(conn, |tx| {
                let removed = tx
                    .execute(
                        "DELETE FROM account_links WHERE owner = ?1 AND provider = ?2",
                        params![owner, provider.as_str()],
                    )
                    .map_err(store_err)?;
                Ok(removed > 0)
            })
        })
        .await
        .map_err(port_err)
    }
}

/// A store failure as the port says it. Everything is `Unavailable`, with a sentence that names
/// nothing. The source is the failure as this crate keeps it; it holds no parameter of the
/// statement, so no owner, no id and no login.
fn port_err(err: StoreError) -> AccountLinkError {
    match err {
        StoreError::Unavailable { .. } => AccountLinkError::unavailable(
            "the account links are locked by another writer; try again",
        )
        .with_source(err),
        StoreError::Corrupt { .. } => {
            AccountLinkError::unavailable("a row of the account links does not decode")
                .with_source(err)
        }
        _ => AccountLinkError::unavailable("the database refused the request").with_source(err),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// A migrated store on a file of its own under the temporary directory.
    async fn fresh(name: &str) -> (SqliteStore, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "orch-store-sqlite-links-{name}-{}-{}",
            std::process::id(),
            jiff::Timestamp::now().as_nanosecond()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let store = SqliteStore::open(dir.join("orch.sqlite")).unwrap();
        store.migrate().await.unwrap();
        (store, dir)
    }

    /// Whether the table takes one row with these columns.
    async fn takes(
        store: &SqliteStore,
        owner: &'static str,
        provider: &'static str,
        id: i64,
        login: String,
        state: &'static str,
    ) -> bool {
        store
            .call(move |conn| {
                Ok(conn
                    .execute(
                        "INSERT INTO account_links \
                           (owner, provider, external_id, login, state, linked_at, updated_at) \
                         VALUES (?1, ?2, ?3, ?4, ?5, 0, 0)",
                        params![owner, provider, id, login, state],
                    )
                    .is_ok())
            })
            .await
            .unwrap()
    }

    /// The table refuses by itself an empty owner, a provider and a state it does not know, and a
    /// login that is empty, too long or has a control character (C0, DELETE or C1).
    #[tokio::test]
    async fn the_table_refuses_what_is_not_a_link() {
        let (store, dir) = fresh("checks").await;
        let ok = |s: &str| s.to_owned();
        assert!(
            takes(
                &store,
                "a@example.test",
                "github",
                1,
                ok("octocat"),
                "linked"
            )
            .await
        );
        assert!(
            !takes(&store, "", "github", 2, ok("x"), "linked").await,
            "no owner"
        );
        assert!(!takes(&store, "b@example.test", "gitlab", 3, ok("x"), "linked").await);
        assert!(!takes(&store, "c@example.test", "github", 4, ok("x"), "unlinked").await);
        assert!(!takes(&store, "d@example.test", "github", 5, ok(""), "linked").await);
        assert!(
            !takes(
                &store,
                "e@example.test",
                "github",
                6,
                "a".repeat(101),
                "linked"
            )
            .await
        );
        assert!(
            takes(
                &store,
                "f@example.test",
                "github",
                7,
                "a".repeat(100),
                "linked"
            )
            .await
        );
        for control in [
            "a\nb", "a\u{1}b", "a\u{1f}b", "a\u{7f}b", "a\u{80}b", "a\u{85}b", "a\u{9f}b",
        ] {
            assert!(
                !takes(&store, "g@example.test", "github", 8, ok(control), "linked").await,
                "{control:?}"
            );
        }
        assert!(
            takes(
                &store,
                "h@example.test",
                "github",
                9,
                ok("é-ü-日本"),
                "linked"
            )
            .await
        );
        assert!(
            takes(
                &store,
                "i@example.test",
                "github",
                10,
                ok("\u{a0}\u{a1}\u{ff}"),
                "linked"
            )
            .await,
            "the characters next to the C1 range are fine"
        );
        drop(store);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// One account, one person, and one link per person and provider, by the table's keys alone.
    #[tokio::test]
    async fn the_keys_are_the_ports_rules() {
        let (store, dir) = fresh("keys").await;
        let ok = |s: &str| s.to_owned();
        assert!(takes(&store, "a@example.test", "github", 1, ok("a"), "linked").await);
        assert!(!takes(&store, "b@example.test", "github", 1, ok("a"), "linked").await);
        assert!(!takes(&store, "a@example.test", "github", 2, ok("a"), "linked").await);
        assert!(takes(&store, "b@example.test", "github", 2, ok("b"), "linked").await);
        drop(store);
        let _ = std::fs::remove_dir_all(dir);
    }
}
