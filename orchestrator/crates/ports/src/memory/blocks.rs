//! An in-memory store of blocks: the reference implementation of the conformance suite
//! (`blocks_conformance!`).

use std::sync::Arc;

use jiff::Timestamp;
use orch_cell::Cell;
use orch_core::UserId;

use crate::{Block, BlockError, BlockLift, MAX_LISTED_BLOCKS, NewBlock, PersonBlocks};

#[derive(Debug, Default)]
struct State {
    rows: Vec<Block>,
    down: bool,
}

/// The in-memory [`PersonBlocks`]. Cheap to clone: clones share the blocks.
#[derive(Debug, Clone, Default)]
pub struct MemoryPersonBlocks {
    state: Arc<Cell<State>>,
}

impl MemoryPersonBlocks {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every call fail as a store that cannot be reached would until it is set up again.
    pub fn set_down(&self, down: bool) {
        self.state.with(|state| state.down = down);
    }

    fn up(&self) -> Result<&Cell<State>, BlockError> {
        if self.state.with(|state| state.down) {
            return Err(BlockError::unavailable(
                "the in-memory store was taken down",
            ));
        }
        Ok(self.state.as_ref())
    }
}

impl PersonBlocks for MemoryPersonBlocks {
    async fn block(&self, block: &NewBlock) -> Result<bool, BlockError> {
        Ok(self.up()?.with(|state| {
            if state
                .rows
                .iter()
                .any(|b| b.person == block.person && b.lifted.is_none())
            {
                return false;
            }
            state.rows.push(Block {
                id: block.id,
                person: block.person.clone(),
                reason: block.reason.clone(),
                blocked_by: block.by.clone(),
                blocked_at: block.at,
                lifted: None,
            });
            true
        }))
    }

    async fn is_blocked(&self, person: &UserId) -> Result<bool, BlockError> {
        Ok(self.up()?.with(|state| {
            state
                .rows
                .iter()
                .any(|b| &b.person == person && b.lifted.is_none())
        }))
    }

    async fn lift(
        &self,
        person: &UserId,
        by: &UserId,
        at: Timestamp,
        reason: &str,
    ) -> Result<bool, BlockError> {
        Ok(self.up()?.with(|state| {
            let Some(row) = state
                .rows
                .iter_mut()
                .find(|b| &b.person == person && b.lifted.is_none())
            else {
                return false;
            };
            row.lifted = Some(BlockLift {
                at,
                by: by.clone(),
                reason: reason.to_owned(),
            });
            true
        }))
    }

    async fn list(&self) -> Result<Vec<Block>, BlockError> {
        Ok(self.up()?.with(|state| {
            let mut all = state.rows.clone();
            all.sort_by(|a, b| b.blocked_at.cmp(&a.blocked_at).then(b.id.cmp(&a.id)));
            all.truncate(MAX_LISTED_BLOCKS);
            all
        }))
    }

    async fn blocks_of(&self, person: &UserId) -> Result<Vec<Block>, BlockError> {
        Ok(self.up()?.with(|state| {
            let mut mine: Vec<Block> = state
                .rows
                .iter()
                .filter(|b| &b.person == person)
                .cloned()
                .collect();
            mine.sort_by(|a, b| b.blocked_at.cmp(&a.blocked_at).then(b.id.cmp(&a.id)));
            mine.truncate(MAX_LISTED_BLOCKS);
            mine
        }))
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, BlockError> {
        Ok(self.up()?.with(|state| {
            let before = state.rows.len();
            state.rows.retain(|b| &b.person != person);
            (before - state.rows.len()) as u64
        }))
    }
}
