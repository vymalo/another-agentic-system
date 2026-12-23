# Metrics: threads, history and sharing

Part of [Metrics](../metrics.md). All are process scope, except `thread_purges_pending` (store).

| Metric | Type | Labels | What it counts |
|---|---|---|---|
| `threads_created_total` | counter | `client`: `phone`, `desktop`, `web`, `agent`, `unknown` | Threads a person created, forks included |
| `user_messages_total` | counter | `client` | Messages of people logged |
| `history_pages_total` | counter | none | History pages answered |
| `history_events_folded_total` | counter | none | Log events folded for those pages |
| `threads_deleted_total` | counter | none | Threads deleted, edits of a deleted thread included |
| `late_input_dropped_total` | counter | `source`: `dispatcher`, `inbox` | Results and rows held for a thread deleted meanwhile, dropped, never retried |
| `thread_purges_pending` | gauge | none | Deleted threads whose files are still to erase. Left out when the store cannot say |
| `accounts_erased_total` | counter | none | Accounts erased |
| `retention_removed_total` | counter | `class`: `threads`, `inbox`, `watches`, `agent_journal`, `files_by_age`, `orphan_files` | Rows, runs and objects the retention sweeps removed |
| `cloud_agents_without_row` | gauge | none | Cloud agents on the platform with no row here ([how to look](../../guides/operate/cloud-agents-without-a-row.md)). Left out when unknown |
| `share_changes_total` | counter | `action`: `share`, `widen`, `narrow`, `rotate`, `revoke` | Changes of a thread's share by its owner |
| `shared_reads_total` | counter | `visibility`: `internal`, `public` | Times a shared thread was opened by its link |
