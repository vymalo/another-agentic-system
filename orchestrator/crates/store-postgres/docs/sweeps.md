# Sweeps

## File age (`0056_thread_files_erased`, ADR 0094 R5)

Adds `thread_files_erased (thread_id, erased_at, purged_at)`, one row per thread whose files the sweep erased (`ON DELETE CASCADE`).

- `idle_threads_with_files` reads idle threads whose files are still to go.
- `mark_files_erased` sets the mark only while the thread has the `updated_at` the sweep read and no live job.
- `finish_files_erased` records the removal; `files_erased` is what the API reads to answer "erased".
- Case: `file_age_sweep_marks_idle_threads_and_only_while_they_stand`.

## Inbox (`0055_inbox_finished`, ADR 0094 R2)

Adds the partial index `inbox_finished ON inbox (updated_at) WHERE status IN ('applied','expired','dead')`.

- `delete_finished_inbox` deletes the oldest finished rows changed before a cut, a batch at a time, `FOR UPDATE SKIP LOCKED`. Replicas never delete a row twice or wait for each other.
- `delete_idle_watches` does the same for watches of a thread with no live job idle before the cut.
- `InboxItem::updated_at` reads that column. Cases are in `tests/conformance.rs`.

Usage: [`0054` and `0058`](usage.md).
