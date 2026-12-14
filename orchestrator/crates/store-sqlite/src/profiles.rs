//! `ProfileAssignments` over SQLite: the profiles an operator gave people (issue #282), the SQLite form of
//! `store-postgres/src/profiles.rs`.
//!
//! The table is `person_profiles` (migration `0027`), **beside the log**. [`assign`](ProfileAssignments::assign) is
//! one upsert in a `BEGIN IMMEDIATE` transaction; the primary key holds "one profile per person". Every statement
//! binds every value as a parameter. Nothing of an error names a person.

use orch_core::UserId;
use orch_ports::{
    Assignment, MAX_LISTED_ASSIGNMENTS, NewAssignment, ProfileAssignments, ProfileError, StoreError,
};
use rusqlite::{OptionalExtension, params};

use crate::SqliteStore;
use crate::codec::{from_db, to_db};
use crate::error::store_err;
use crate::store::write;

impl ProfileAssignments for SqliteStore {
    async fn assign(&self, assignment: &NewAssignment) -> Result<(), ProfileError> {
        let a = assignment.clone();
        self.call(move |conn| {
            write(conn, |tx| {
                tx.execute(
                    "INSERT INTO person_profiles (owner, profile, assigned_by, assigned_at) \
                     VALUES (?1, ?2, ?3, ?4) \
                     ON CONFLICT (owner) DO UPDATE SET profile = excluded.profile, \
                       assigned_by = excluded.assigned_by, assigned_at = excluded.assigned_at",
                    params![a.person.as_str(), a.profile, a.by.as_str(), to_db(a.at)?],
                )
                .map_err(store_err)?;
                Ok(())
            })
        })
        .await
        .map_err(port_err)
    }

    async fn get(&self, person: &UserId) -> Result<Option<String>, ProfileError> {
        let person = person.as_str().to_owned();
        self.call(move |conn| {
            conn.query_row(
                "SELECT profile FROM person_profiles WHERE owner = ?1",
                params![person],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(store_err)
        })
        .await
        .map_err(port_err)
    }

    async fn unassign(&self, person: &UserId) -> Result<bool, ProfileError> {
        let person = person.as_str().to_owned();
        self.call(move |conn| {
            write(conn, |tx| {
                let removed = tx
                    .execute(
                        "DELETE FROM person_profiles WHERE owner = ?1",
                        params![person],
                    )
                    .map_err(store_err)?;
                Ok(removed == 1)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn list(&self) -> Result<Vec<Assignment>, ProfileError> {
        self.call(move |conn| {
            let mut statement = conn
                .prepare(
                    "SELECT owner, profile, assigned_by, assigned_at FROM person_profiles \
                     ORDER BY assigned_at DESC, owner DESC LIMIT ?1",
                )
                .map_err(store_err)?;
            let rows = statement
                .query_map(params![MAX_LISTED_ASSIGNMENTS as i64], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                })
                .map_err(store_err)?;
            let mut out = Vec::new();
            for row in rows {
                let (owner, profile, by, at) = row.map_err(store_err)?;
                out.push(Assignment {
                    person: UserId::new(&owner),
                    profile,
                    assigned_by: UserId::new(&by),
                    assigned_at: from_db(at)?,
                });
            }
            Ok(out)
        })
        .await
        .map_err(port_err)
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, ProfileError> {
        let person = person.as_str().to_owned();
        self.call(move |conn| {
            write(conn, |tx| {
                let removed = tx
                    .execute(
                        "DELETE FROM person_profiles WHERE owner = ?1",
                        params![person],
                    )
                    .map_err(store_err)?;
                Ok(removed as u64)
            })
        })
        .await
        .map_err(port_err)
    }
}

/// A store failure as the port says it: `Unavailable`, with a sentence that names nothing.
fn port_err(err: StoreError) -> ProfileError {
    match err {
        StoreError::Unavailable { .. } => ProfileError::unavailable(
            "the profile assignments are locked by another writer; try again",
        )
        .with_source(err),
        StoreError::Corrupt { .. } => {
            ProfileError::unavailable("a row of the profile assignments does not decode")
                .with_source(err)
        }
        _ => ProfileError::unavailable("the database refused the request").with_source(err),
    }
}
