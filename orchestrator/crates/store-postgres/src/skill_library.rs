//! `SkillLibrary` over Postgres: people's own skills (ADR 0140, migration `0104`).
//!
//! - **The room is kept under a lock of the owner**: an insert and a change take
//!   `pg_advisory_xact_lock(SKILL_OWNER_LOCK_CLASS, hashtext(owner))` before they count, so two writers racing for the
//!   last place take turns.
//! - **A revision is a number of one sequence**, drawn by the statement that writes the row.
//! - **Every value is a bound parameter**, and no error keeps a row: the source is the driver's message and SQLSTATE.

use std::collections::BTreeMap;
use std::time::Duration;

use jiff::Timestamp;
use orch_core::skill_library::{SavedSkill, SkillDraft, SkillId, SkillRevision, SkillSource};
use orch_core::{CloudAgentSkill, UserId};
use orch_ports::{
    LibraryPage, LibraryQuery, LibraryRoom, MAX_LIBRARY_PAGE, SavedSkillSummary, SkillLibrary,
    SkillLibraryError,
};
use serde_json::Value;

use crate::codec::{to_db, ts};
use crate::error::{DbFailure, SqlError, is_unique_violation};
use crate::sql::{PgPool, Tx, query, query_as, query_scalar};

/// How long a write waits for a lock before it gives up as [`SkillLibraryError::Unavailable`].
const LOCK_TIMEOUT: Duration = Duration::from_secs(2);
/// The class of the owner's advisory lock: `pskl`, a key space of its own.
const SKILL_OWNER_LOCK_CLASS: i32 = 0x7073_6b6c;
const PRIMARY_KEY: &str = "person_skills_pk";
const NAME_PER_OWNER: &str = "person_skills_name_per_owner";

/// title, name, description, text, files, source, revision, updated_at
type Row = (String, String, String, String, Value, Value, i64, Timestamp);
/// id, title, name, description, bytes, number of files, source, revision, updated_at
type SummaryRow = (
    String,
    String,
    String,
    String,
    i64,
    i64,
    Value,
    i64,
    Timestamp,
);

/// [`SkillLibrary`] in the orchestrator's own Postgres: `person_skills`, created by
/// [`PgStore::migrate`](crate::PgStore::migrate) (migration `0104`). Cheap to clone: clones share the pool.
#[derive(Clone, Debug)]
pub struct PgSkillLibrary {
    pool: PgPool,
}

impl PgSkillLibrary {
    /// The library over `pool`. This does not migrate.
    pub fn from_pool(pool: PgPool) -> Self {
        PgSkillLibrary { pool }
    }

    /// Begins a write that holds the owner's lock until it ends.
    async fn begin_locked(&self, owner: &UserId) -> Result<Tx, SkillLibraryError> {
        let mut tx = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
            .await
            .map_err(db_err)?;
        let locked = async {
            query(format!(
                "SET LOCAL lock_timeout = '{}ms'",
                LOCK_TIMEOUT.as_millis()
            ))
            .execute(&mut *tx)
            .await?;
            query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
                .bind(SKILL_OWNER_LOCK_CLASS)
                .bind(owner.as_str())
                .execute(&mut *tx)
                .await
        }
        .await;
        match locked {
            Ok(_) => Ok(tx),
            Err(err) => Err(abandon(tx, db_err(err)).await),
        }
    }
}

/// How many skills the owner has and what they weigh.
const HELD: &str =
    "SELECT count(*), coalesce(sum(bytes), 0)::bigint FROM person_skills WHERE owner = $1";

impl SkillLibrary for PgSkillLibrary {
    async fn insert(
        &self,
        owner: &UserId,
        id: &SkillId,
        draft: &SkillDraft,
        room: LibraryRoom,
        at: Timestamp,
    ) -> Result<SavedSkill, SkillLibraryError> {
        let mut tx = self.begin_locked(owner).await?;
        let (exists, named): (bool, bool) = query_as(
            "SELECT EXISTS (SELECT 1 FROM person_skills WHERE id = $1), \
                    EXISTS (SELECT 1 FROM person_skills WHERE owner = $2 AND name = $3)",
        )
        .bind(id.as_str())
        .bind(owner.as_str())
        .bind(draft.skill.name.as_str())
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
        if exists {
            return Err(abandon(tx, SkillLibraryError::Exists).await);
        }
        if named {
            return Err(abandon(tx, SkillLibraryError::NameTaken).await);
        }
        let (held, held_bytes): (i64, i64) = query_as(HELD)
            .bind(owner.as_str())
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
        if count(held) >= room.skills {
            return Err(abandon(tx, SkillLibraryError::TooMany).await);
        }
        let bytes = draft.skill.size_bytes();
        if count(held_bytes).saturating_add(bytes) > room.bytes {
            return Err(abandon(tx, SkillLibraryError::Full).await);
        }
        let written = ts(at);
        let inserted: Result<i64, SqlError> = query_scalar(
            "INSERT INTO person_skills \
               (id, owner, title, name, description, text, files, source, bytes, revision, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, nextval('person_skill_revisions'), $10) \
             RETURNING revision",
        )
        .bind(id.as_str())
        .bind(owner.as_str())
        .bind(draft.title.as_str())
        .bind(draft.skill.name.as_str())
        .bind(draft.skill.description.as_str())
        .bind(draft.skill.text.as_str())
        .bind(json(&draft.skill.files)?)
        .bind(json(&draft.source)?)
        .bind(big(bytes))
        .bind(to_db(written))
        .fetch_one(&mut *tx)
        .await;
        match inserted {
            Ok(revision) => {
                tx.commit().await.map_err(db_err)?;
                Ok(SavedSkill {
                    id: id.clone(),
                    draft: draft.clone(),
                    revision: revision_of(revision)?,
                    updated_at: written,
                })
            }
            // the same id drawn by another person at the same moment: their lock is another one
            Err(err) if is_unique_violation(&err, Some(PRIMARY_KEY)) => {
                Err(abandon(tx, SkillLibraryError::Exists).await)
            }
            Err(err) if is_unique_violation(&err, Some(NAME_PER_OWNER)) => {
                Err(abandon(tx, SkillLibraryError::NameTaken).await)
            }
            Err(err) => Err(db_err(err)),
        }
    }

    async fn get(
        &self,
        owner: &UserId,
        id: &SkillId,
    ) -> Result<Option<SavedSkill>, SkillLibraryError> {
        let row: Option<Row> = query_as(
            "SELECT title, name, description, text, files, source, revision, updated_at \
             FROM person_skills WHERE id = $1 AND owner = $2",
        )
        .bind(id.as_str())
        .bind(owner.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        row.map(|row| saved(id, row)).transpose()
    }

    async fn list(
        &self,
        owner: &UserId,
        page: &LibraryQuery,
    ) -> Result<LibraryPage, SkillLibraryError> {
        let needle = page.text.as_deref().unwrap_or("").trim().to_lowercase();
        // `strpos`, so that a `%` or a `_` of the person is a sign like any other
        const MATCH: &str = "owner = $1 AND ($2 = '' OR strpos(lower(title), $2) > 0 \
             OR strpos(name, $2) > 0 OR strpos(lower(description), $2) > 0)";
        let rows: Vec<SummaryRow> = query_as(format!(
            "SELECT id, title, name, description, bytes, \
                    (SELECT count(*) FROM jsonb_object_keys(files)), source, revision, updated_at \
             FROM person_skills WHERE {MATCH} ORDER BY lower(title) COLLATE \"C\", id COLLATE \"C\" \
             LIMIT $3 OFFSET $4"
        ))
        .bind(owner.as_str())
        .bind(needle.as_str())
        .bind(big(page.limit.clamp(1, MAX_LIBRARY_PAGE)))
        .bind(big(page.offset))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let (held, held_bytes): (i64, i64) = query_as(HELD)
            .bind(owner.as_str())
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?;
        let total: i64 = if needle.is_empty() {
            held
        } else {
            query_scalar(format!("SELECT count(*) FROM person_skills WHERE {MATCH}"))
                .bind(owner.as_str())
                .bind(needle.as_str())
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?
        };
        Ok(LibraryPage {
            items: rows.into_iter().map(summary).collect::<Result<_, _>>()?,
            total: count(total),
            held: count(held),
            held_bytes: count(held_bytes),
        })
    }

    async fn replace(
        &self,
        owner: &UserId,
        id: &SkillId,
        draft: &SkillDraft,
        expected: SkillRevision,
        room: LibraryRoom,
        at: Timestamp,
    ) -> Result<SavedSkill, SkillLibraryError> {
        let mut tx = self.begin_locked(owner).await?;
        let current: Option<(String, i64, i64)> = query_as(
            "SELECT name, bytes, revision FROM person_skills WHERE id = $1 AND owner = $2 FOR UPDATE",
        )
        .bind(id.as_str())
        .bind(owner.as_str())
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?;
        let Some((name, before, revision)) = current else {
            return Err(abandon(tx, SkillLibraryError::NotFound).await);
        };
        if revision_of(revision)? != expected {
            return Err(abandon(tx, SkillLibraryError::Changed).await);
        }
        let (_, held_bytes): (i64, i64) = query_as(HELD)
            .bind(owner.as_str())
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
        let (before, after) = (count(before), draft.skill.size_bytes());
        let others = count(held_bytes).saturating_sub(before);
        if after > before && others.saturating_add(after) > room.bytes {
            return Err(abandon(tx, SkillLibraryError::Full).await);
        }
        let written = ts(at);
        let revision: i64 = query_scalar(
            "UPDATE person_skills SET title = $2, description = $3, text = $4, files = $5, source = $6, \
               bytes = $7, revision = nextval('person_skill_revisions'), updated_at = $8 \
             WHERE id = $1 RETURNING revision",
        )
        .bind(id.as_str())
        .bind(draft.title.as_str())
        .bind(draft.skill.description.as_str())
        .bind(draft.skill.text.as_str())
        .bind(json(&draft.skill.files)?)
        .bind(json(&draft.source)?)
        .bind(big(after))
        .bind(to_db(written))
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        let mut draft = draft.clone();
        draft.skill.name = name;
        Ok(SavedSkill {
            id: id.clone(),
            draft,
            revision: revision_of(revision)?,
            updated_at: written,
        })
    }

    async fn delete(
        &self,
        owner: &UserId,
        id: &SkillId,
        expected: Option<SkillRevision>,
    ) -> Result<(), SkillLibraryError> {
        let expected = expected.map(|r| i64::try_from(r.0).unwrap_or(-1));
        let done = query(
            "DELETE FROM person_skills \
             WHERE id = $1 AND owner = $2 AND ($3::bigint IS NULL OR revision = $3)",
        )
        .bind(id.as_str())
        .bind(owner.as_str())
        .bind(expected)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        if done.rows_affected() == 1 {
            return Ok(());
        }
        let present: bool = query_scalar(
            "SELECT EXISTS (SELECT 1 FROM person_skills WHERE id = $1 AND owner = $2)",
        )
        .bind(id.as_str())
        .bind(owner.as_str())
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Err(if present {
            SkillLibraryError::Changed
        } else {
            SkillLibraryError::NotFound
        })
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, SkillLibraryError> {
        let done = query("DELETE FROM person_skills WHERE owner = $1")
            .bind(person.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(done.rows_affected())
    }
}

/// Ends a transaction that wrote nothing, which releases its locks at once, and answers `why`.
async fn abandon(tx: Tx, why: SkillLibraryError) -> SkillLibraryError {
    // a failed rollback is a connection that is gone, and the server has released the locks then
    let _ = tx.rollback().await;
    why
}

fn saved(id: &SkillId, row: Row) -> Result<SavedSkill, SkillLibraryError> {
    let (title, name, description, text, files, source, revision, updated_at) = row;
    let files: BTreeMap<String, String> =
        serde_json::from_value(files).map_err(|_| SkillLibraryError::Corrupt("its files"))?;
    Ok(SavedSkill {
        id: id.clone(),
        draft: SkillDraft {
            title,
            skill: CloudAgentSkill {
                name,
                description,
                text,
                files,
            },
            source: source_of(source)?,
        },
        revision: revision_of(revision)?,
        updated_at,
    })
}

fn summary(row: SummaryRow) -> Result<SavedSkillSummary, SkillLibraryError> {
    let (id, title, name, description, bytes, files, source, revision, updated_at) = row;
    Ok(SavedSkillSummary {
        id: SkillId::parse(&id).map_err(|_| SkillLibraryError::Corrupt("its id"))?,
        title,
        name,
        description,
        bytes: count(bytes),
        files: count(files),
        source: source_of(source)?,
        revision: revision_of(revision)?,
        updated_at,
    })
}

fn source_of(value: Value) -> Result<SkillSource, SkillLibraryError> {
    serde_json::from_value(value).map_err(|_| SkillLibraryError::Corrupt("its source"))
}

fn revision_of(revision: i64) -> Result<SkillRevision, SkillLibraryError> {
    u64::try_from(revision)
        .map(SkillRevision)
        .map_err(|_| SkillLibraryError::Corrupt("its revision"))
}

fn json(value: &impl serde::Serialize) -> Result<Value, SkillLibraryError> {
    serde_json::to_value(value).map_err(|_| SkillLibraryError::Corrupt("what was to be saved"))
}

fn count(n: i64) -> usize {
    usize::try_from(n).unwrap_or(0)
}

fn big(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// A driver's error as the port says it: `Unavailable`, with a sentence that names nothing.
fn db_err(err: SqlError) -> SkillLibraryError {
    let failure = DbFailure::of(&err);
    let detail = match failure.code() {
        Some(_) => "the database refused the request",
        None => "the database cannot be reached",
    };
    SkillLibraryError::unavailable(detail, Some(failure.into()))
}
