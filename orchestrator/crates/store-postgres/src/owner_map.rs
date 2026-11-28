//! The dry run of the owner-key migration (ANR-1523, migration `0041`): for every relation of the
//! schema with an `owner` column, how many of its rows `owner_sub_map` holds, and every owner the map
//! does not hold. Read-only: it moves nothing and writes nothing, so it is safe on a live database.
//!
//! The list of relations is read from `information_schema` by the SQL function, so a table that
//! gains an `owner` column cannot be missed. The command `orchestrator owners report` prints it.

use orch_ports::StoreError;

use crate::error::store_err;
use crate::sql::query;
use crate::store::PgStore;

/// One relation with an `owner` column, and how many of its rows the map holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerRelation {
    /// The relation's name, in this schema.
    pub relation: String,
    /// Its rows.
    pub total: i64,
    /// Its rows whose owner the map holds.
    pub mapped: i64,
    /// Its rows whose owner the map does not hold (a null owner included).
    pub unmapped: i64,
}

/// One owner the map does not hold, and how many rows of a relation name them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerUnmapped {
    /// The owner, as the row holds it.
    pub owner: String,
    /// The relation it names.
    pub relation: String,
    /// How many of that relation's rows.
    pub rows: i64,
}

/// What the dry run found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnerReport {
    /// One entry per relation with an `owner` column, sorted by name.
    pub relations: Vec<OwnerRelation>,
    /// One entry per owner the map does not hold, sorted by owner then relation.
    pub unmapped: Vec<OwnerUnmapped>,
}

impl OwnerReport {
    /// Whether the map holds every owner: the migration can move every row.
    pub fn is_complete(&self) -> bool {
        self.unmapped.is_empty()
    }
}

/// One relation the move (or its revert) went through, and how many of its rows it moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerMove {
    /// The relation's name, in this schema.
    pub relation: String,
    /// How many rows it moved (0 for a second run).
    pub moved: i64,
}

impl PgStore {
    /// Moves every mapped owner to its `sub` (`orch_owner_move()`, migration `0042`), in one
    /// statement: a failure moves nothing. A row whose owner the map does not hold is left as it is.
    ///
    /// # Errors
    /// [`StoreError::Unavailable`] when the database cannot be written, [`StoreError::Internal`] when
    /// the functions are not there (the migrations have not run).
    pub async fn owner_move(&self) -> Result<Vec<OwnerMove>, StoreError> {
        let rows = query("SELECT relation, moved FROM orch_owner_move() ORDER BY relation")
            .fetch_all(self.pool())
            .await
            .map_err(store_err)?;
        Ok(rows
            .iter()
            .map(|row| OwnerMove {
                relation: row.get(0),
                moved: row.get(1),
            })
            .collect())
    }

    /// Moves every `sub` back to its e-mail (`orch_owner_revert()`, migration `0042`). Refused when
    /// one `sub` has more than one e-mail in the map: the revert cannot say which row was whose.
    ///
    /// # Errors
    /// As [`owner_move`](Self::owner_move), and [`StoreError::Internal`] for the ambiguous map.
    pub async fn owner_revert(&self) -> Result<Vec<OwnerMove>, StoreError> {
        let rows = query("SELECT relation, moved FROM orch_owner_revert() ORDER BY relation")
            .fetch_all(self.pool())
            .await
            .map_err(store_err)?;
        Ok(rows
            .iter()
            .map(|row| OwnerMove {
                relation: row.get(0),
                moved: row.get(1),
            })
            .collect())
    }

    /// Reads the dry run: `orch_owner_report()` and `orch_owner_unmapped()` (migration `0041`).
    ///
    /// # Errors
    /// [`StoreError::Unavailable`] when the database cannot be read, [`StoreError::Internal`] when
    /// the functions are not there (the migrations have not run).
    pub async fn owner_report(&self) -> Result<OwnerReport, StoreError> {
        let rows = query(
            "SELECT relation, total, mapped, unmapped FROM orch_owner_report() ORDER BY relation",
        )
        .fetch_all(self.pool())
        .await
        .map_err(store_err)?;
        let relations = rows
            .iter()
            .map(|row| OwnerRelation {
                relation: row.get(0),
                total: row.get(1),
                mapped: row.get(2),
                unmapped: row.get(3),
            })
            .collect();
        let rows = query(
            "SELECT owner, relation, rows FROM orch_owner_unmapped() ORDER BY owner, relation",
        )
        .fetch_all(self.pool())
        .await
        .map_err(store_err)?;
        let unmapped = rows
            .iter()
            .map(|row| OwnerUnmapped {
                owner: row.get(0),
                relation: row.get(1),
                rows: row.get(2),
            })
            .collect();
        Ok(OwnerReport {
            relations,
            unmapped,
        })
    }
}
