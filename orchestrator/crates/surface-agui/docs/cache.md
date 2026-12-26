# The projection cache

`snapshots` holds one `Projector` per thread with the `seq` it is folded to. So a send folds only the events after it instead of the whole log.

- Read-side and per-process, never authoritative. A request uses an entry only against the record it just read. The two have the same `created_at`, `ThreadMeta` and count of erased words (`ProjectChat::erased`). The entry's `seq` is at or before `last_seq`. The events after it are always read from the log. A miss, a cold process or a second replica folds the whole log and answers the same.
- Bounded to 16 threads, least recently used first, and nothing for a log over 20 000 events.
- The connect path does not use it yet. A stream writes frames from the viewer's cursor and needs the projection at the cursor, which `Snapshots::fold_until` is for.
- `tests/snapshot_bench.rs` is the measurement (`#[ignore]`d; CI never runs it).
