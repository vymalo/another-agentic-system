# Store and artifacts

**`ThreadStore`**

- `user_messages(thread, after, limit)` returns the `user_message` events after `after`, oldest first (`App::person_said`). Provided (pages `list_events`); stores override it on the `(thread_id, kind, seq)` index.
- Inbox sweep (ADR 0094), **required**: `delete_finished_inbox(before, limit)` deletes `applied`, `expired` or `dead` rows last changed before the cut. `delete_idle_watches(before, limit)` deletes watches of a thread with no live job that was idle before it. Both return a count and are safe to repeat and to run on several replicas. `InboxItem` has a new field `updated_at`.
- `enqueue_outbox` writes rows without touching the thread.
- `redact_events(thread, …)` (ADR 0139), **required**: replaces events in place, for the words of an erased person in a project's chat. It also deletes the thread's finished outbox rows.
- `unsettled_project_threads(after, limit)` (ADR 0139), **required**: the chats of projects that work, are blocked or have messages that wait, by id. `App::settle_projects` reads them.

Models: [`ChatModel`](model.md).

**Artifacts.** `ArtifactStore::has_lifecycle_rule` (ADR 0094, `retention.files: bucket`) says whether the bucket has an enabled lifecycle rule. Default `Unsupported`; `NoArtifacts` answers `NotConfigured`; `MemoryArtifacts::with_lifecycle_rule` plays a bucket. The orchestrator refuses to start in bucket mode on anything but `Ok(true)`.

**`Principal.edge_client`** (ADR 0119) is the client the edge stamped; only `orch-auth-edge` sets it. `Principal { .. }` literals need `edge_client: None`.
