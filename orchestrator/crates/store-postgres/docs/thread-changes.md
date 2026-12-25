# Thread changes

`ThreadStore::thread_changes` answers which of a person's threads changed or were erased since a cursor. The contract is [thread changes (v1)](../../../../docs/api/thread-changes-v1.md).

| Part (`0095_thread_changes`) | What it does |
|---|---|
| `threads.changed_in` | The id of the transaction that last changed what the list shows. 0 for a row that has not changed since the migration. |
| `thread_removals` | One row per erased thread. A delete removes rows older than 91 days, 1,000 at most. `forget_purge_owner` removes a person's. |
| Triggers `orch_thread_made`, `orch_thread_changed`, `orch_thread_removed` | Write both. An older replica and `ON DELETE SET NULL` leave marks too. |

**Why a transaction id.** A transaction can take a number first and commit last. A reader in between would pass over it for good. The store first reads `pg_snapshot_xmin(pg_current_snapshot())`: every transaction below it is over. That is where the next walk starts. A change can be told twice, and none is missed. A long transaction anywhere on the server only makes answers repeat until it ends.

**Which history.** The cursor names the cluster (`pg_control_system()`) and its timeline (`pg_control_checkpoint()`). After a restore or a failover the store answers `reset`.

**Cost.** `changed_in` has no index, because every commit writes it. A catch-up reads the owner's rows through `threads_owner_id`.

Tests: the `thread_changes_*` cases of the conformance testkit, and `tests/thread_changes.rs`.
