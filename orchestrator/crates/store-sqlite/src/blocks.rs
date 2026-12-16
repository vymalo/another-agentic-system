//! `PersonBlocks` over SQLite: the blocks of the kill switch (issue #295), the SQLite form of
//! `store-postgres/src/blocks.rs`.
//!
//! The table is `person_blocks` (migration `0026`), **beside the log**. [`block`](PersonBlocks::block) and
//! [`lift`](PersonBlocks::lift) are each one `BEGIN IMMEDIATE` transaction, and the partial unique index
//! holds "one standing block per person" in the file itself. Every statement binds every value as a
//! parameter. Nothing of an error names a person or a reason.

use orch_core::UserId;
use orch_ports::{
    Block, BlockError, BlockId, BlockLift, MAX_LISTED_BLOCKS, NewBlock, PersonBlocks, StoreError,
};
use rusqlite::params;
use uuid::Uuid;

use crate::SqliteStore;
use crate::codec::{from_db, to_db};
use crate::error::store_err;
use crate::store::write;

type Row = (
    String,
    String,
    String,
    String,
    i64,
    Option<i64>,
    Option<String>,
    Option<String>,
);

fn block_of(row: Row) -> Result<Block, StoreError> {
    let (id, owner, reason, blocked_by, blocked_at, lifted_at, lifted_by, lift_reason) = row;
    let id = Uuid::parse_str(&id)
        .map_err(|_| StoreError::corrupt("a row of the blocks does not decode"))?;
    let lifted = match (lifted_at, lifted_by, lift_reason) {
        (Some(at), Some(by), Some(reason)) => Some(BlockLift {
            at: from_db(at)?,
            by: UserId::new(&by),
            reason,
        }),
        _ => None,
    };
    Ok(Block {
        id: BlockId(id),
        person: UserId::new(&owner),
        reason,
        blocked_by: UserId::new(&blocked_by),
        blocked_at: from_db(blocked_at)?,
        lifted,
    })
}

impl PersonBlocks for SqliteStore {
    async fn block(&self, block: &NewBlock) -> Result<bool, BlockError> {
        let block = block.clone();
        self.call(move |conn| {
            write(conn, |tx| {
                let written = tx
                    .execute(
                        "INSERT INTO person_blocks (id, owner, reason, blocked_by, blocked_at) \
                         VALUES (?1, ?2, ?3, ?4, ?5) \
                         ON CONFLICT (owner) WHERE lifted_at IS NULL DO NOTHING",
                        params![
                            block.id.0.to_string(),
                            block.person.as_str(),
                            block.reason,
                            block.by.as_str(),
                            to_db(block.at)?,
                        ],
                    )
                    .map_err(store_err)?;
                Ok(written == 1)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn is_blocked(&self, person: &UserId) -> Result<bool, BlockError> {
        let person = person.as_str().to_owned();
        self.call(move |conn| {
            let found: bool = conn
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM person_blocks \
                       WHERE owner = ?1 AND lifted_at IS NULL)",
                    params![person],
                    |r| r.get(0),
                )
                .map_err(store_err)?;
            Ok(found)
        })
        .await
        .map_err(port_err)
    }

    async fn lift(
        &self,
        person: &UserId,
        by: &UserId,
        at: jiff::Timestamp,
        reason: &str,
    ) -> Result<bool, BlockError> {
        let (person, by, reason) = (
            person.as_str().to_owned(),
            by.as_str().to_owned(),
            reason.to_owned(),
        );
        self.call(move |conn| {
            write(conn, |tx| {
                let lifted = tx
                    .execute(
                        "UPDATE person_blocks SET lifted_at = ?3, lifted_by = ?2, lift_reason = ?4 \
                         WHERE owner = ?1 AND lifted_at IS NULL",
                        params![person, by, to_db(at)?, reason],
                    )
                    .map_err(store_err)?;
                Ok(lifted == 1)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn list(&self) -> Result<Vec<Block>, BlockError> {
        self.call(move |conn| {
            let mut statement = conn
                .prepare(
                    "SELECT id, owner, reason, blocked_by, blocked_at, lifted_at, lifted_by, \
                            lift_reason FROM person_blocks \
                     ORDER BY blocked_at DESC, id DESC LIMIT ?1",
                )
                .map_err(store_err)?;
            let rows = statement
                .query_map(params![MAX_LISTED_BLOCKS as i64], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, Option<i64>>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, Option<String>>(7)?,
                    ))
                })
                .map_err(store_err)?;
            let mut blocks = Vec::new();
            for row in rows {
                blocks.push(block_of(row.map_err(store_err)?)?);
            }
            Ok(blocks)
        })
        .await
        .map_err(port_err)
    }

    async fn blocks_of(&self, person: &UserId) -> Result<Vec<Block>, BlockError> {
        let person = person.as_str().to_owned();
        self.call(move |conn| {
            let mut statement = conn
                .prepare(
                    "SELECT id, owner, reason, blocked_by, blocked_at, lifted_at, lifted_by, \
                            lift_reason FROM person_blocks WHERE owner = ?1 \
                     ORDER BY blocked_at DESC, id DESC LIMIT ?2",
                )
                .map_err(store_err)?;
            let rows = statement
                .query_map(params![person, MAX_LISTED_BLOCKS as i64], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, Option<i64>>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, Option<String>>(7)?,
                    ))
                })
                .map_err(store_err)?;
            let mut blocks = Vec::new();
            for row in rows {
                blocks.push(block_of(row.map_err(store_err)?)?);
            }
            Ok(blocks)
        })
        .await
        .map_err(port_err)
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, BlockError> {
        let person = person.as_str().to_owned();
        self.call(move |conn| {
            write(conn, |tx| {
                let removed = tx
                    .execute(
                        "DELETE FROM person_blocks WHERE owner = ?1",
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
fn port_err(err: StoreError) -> BlockError {
    match err {
        StoreError::Unavailable { .. } => {
            BlockError::unavailable("the blocks are locked by another writer; try again")
                .with_source(err)
        }
        StoreError::Corrupt { .. } => {
            BlockError::unavailable("a row of the blocks does not decode").with_source(err)
        }
        _ => BlockError::unavailable("the database refused the request").with_source(err),
    }
}
