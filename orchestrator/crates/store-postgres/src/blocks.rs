//! `PersonBlocks` over Postgres: the blocks of the kill switch (issue #295).

use crate::codec::to_db;
use crate::error::{DbFailure, SqlError};
use crate::sql::{PgPool, query, query_as};
use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::{
    Block, BlockError, BlockId, BlockLift, MAX_LISTED_BLOCKS, NewBlock, PersonBlocks,
};
use uuid::Uuid;

/// A block as a read returns it.
type Row = (
    Uuid,
    String,
    String,
    String,
    Timestamp,
    Option<Timestamp>,
    Option<String>,
    Option<String>,
);

/// [`PersonBlocks`] in the orchestrator's own Postgres: one row per block in `person_blocks`, created by
/// [`PgStore::migrate`](crate::PgStore::migrate) (migration `0064`).
///
/// Cheap to clone: clones share the pool.
///
/// - **[`block`](PersonBlocks::block) is one statement.** The partial unique index
///   `person_blocks_standing_idx` holds "one standing block per person", and `ON CONFLICT DO NOTHING`
///   turns the second writer's insert into `false`, so of any number of callers at once exactly one wins.
/// - **[`lift`](PersonBlocks::lift) is one conditional `UPDATE`** of the standing row.
/// - **Every value is a bound parameter.** A driver's error that carries a row is not kept as the source:
///   the source is its message and SQLSTATE only.
#[derive(Clone, Debug)]
pub struct PgPersonBlocks {
    pool: PgPool,
}

impl PgPersonBlocks {
    /// The store over `pool`. The table is created by [`PgStore::migrate`](crate::PgStore::migrate); this
    /// does not migrate.
    pub fn from_pool(pool: PgPool) -> Self {
        PgPersonBlocks { pool }
    }
}

fn block_of(row: Row) -> Block {
    let (id, owner, reason, blocked_by, blocked_at, lifted_at, lifted_by, lift_reason) = row;
    Block {
        id: BlockId(id),
        person: UserId::new(&owner),
        reason,
        blocked_by: UserId::new(&blocked_by),
        blocked_at,
        lifted: match (lifted_at, lifted_by, lift_reason) {
            (Some(at), Some(by), Some(reason)) => Some(BlockLift {
                at,
                by: UserId::new(&by),
                reason,
            }),
            _ => None,
        },
    }
}

impl PersonBlocks for PgPersonBlocks {
    async fn block(&self, block: &NewBlock) -> Result<bool, BlockError> {
        let done = query(
            "INSERT INTO person_blocks (id, owner, reason, blocked_by, blocked_at) \
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT (owner) WHERE lifted_at IS NULL DO NOTHING",
        )
        .bind(block.id.0)
        .bind(block.person.as_str())
        .bind(block.reason.as_str())
        .bind(block.by.as_str())
        .bind(to_db(block.at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(done.rows_affected() == 1)
    }

    async fn is_blocked(&self, person: &UserId) -> Result<bool, BlockError> {
        let (found,): (bool,) = query_as(
            "SELECT EXISTS (SELECT 1 FROM person_blocks WHERE owner = $1 AND lifted_at IS NULL)",
        )
        .bind(person.as_str())
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(found)
    }

    async fn lift(
        &self,
        person: &UserId,
        by: &UserId,
        at: Timestamp,
        reason: &str,
    ) -> Result<bool, BlockError> {
        let done = query(
            "UPDATE person_blocks SET lifted_at = $3, lifted_by = $2, lift_reason = $4 \
             WHERE owner = $1 AND lifted_at IS NULL",
        )
        .bind(person.as_str())
        .bind(by.as_str())
        .bind(to_db(at))
        .bind(reason)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(done.rows_affected() == 1)
    }

    async fn list(&self) -> Result<Vec<Block>, BlockError> {
        let rows: Vec<Row> = query_as(
            "SELECT id, owner, reason, blocked_by, blocked_at, lifted_at, lifted_by, lift_reason \
             FROM person_blocks ORDER BY blocked_at DESC, id DESC LIMIT $1",
        )
        .bind(i64::try_from(MAX_LISTED_BLOCKS).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(block_of).collect())
    }

    async fn blocks_of(&self, person: &UserId) -> Result<Vec<Block>, BlockError> {
        let rows: Vec<Row> = query_as(
            "SELECT id, owner, reason, blocked_by, blocked_at, lifted_at, lifted_by, lift_reason \
             FROM person_blocks WHERE owner = $1 ORDER BY blocked_at DESC, id DESC LIMIT $2",
        )
        .bind(person.as_str())
        .bind(i64::try_from(MAX_LISTED_BLOCKS).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(block_of).collect())
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, BlockError> {
        let done = query("DELETE FROM person_blocks WHERE owner = $1")
            .bind(person.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(done.rows_affected())
    }
}

/// A driver's error as the port says it: `Unavailable`, with a sentence that names nothing.
fn db_err(err: SqlError) -> BlockError {
    let failure = DbFailure::of(&err);
    let detail = match failure.code() {
        Some(_) => "the database refused the request",
        None => "the database cannot be reached",
    };
    BlockError::unavailable(detail).with_source(failure)
}
