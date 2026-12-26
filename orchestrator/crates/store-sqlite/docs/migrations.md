# Migrations

Each is the SQLite form of a Postgres migration (number in brackets where named).

| File | Adds |
|---|---|
| `0002` | usage ledger and search index |
| `0003`, `0004` | `user_prompts`; `threads.pick` |
| `0005`, `0008_..._last4` | `user_tool_servers`, `last4` |
| `0006`, `0014_pending_link_target` | pending authorizations; a link target (`link:github`) (`0051`) |
| `0007` | `user_team_presets` |
| `0009_outbox_refunded` | `outbox.refunded`: claims that only waited; `wait_outbox` writes, `counted_attempts()` reads; an older build ignores it (benign in one process) |
| `0010`, `0012`, `0013`, `0016`, `0027`, `0030`, `0034` | event kinds: suggestions (`0039`), questions (`0049`), tool approvals (`0050`), ten team kinds and `team_member_bindings` (`0053`), `team_summary`, `thread_imported` (`0068`), `run_limited` (`0072`) |
| `0011_usage_client_kind` | client kind of a task's usage (`0046`); NULL in an embedding application |
| `0015`, `0022`, `0025`, `0037` | notifications; address digest, no address; `notification_presence` and `outbox` kind `notify`; the kind `idle` of a notification (`0080`) |
| `0017`, `0021` | usage day and kind (`0054`); `usage_tasks.keep_until` |
| `0018`, `0019` | inbox finished (`0055`); `thread_files_erased` (`0056`) |
| `0020` | `account_links` |
| `0023`, `0026`, `0028`, `0031` | `cloud_agents` (`0060`), `person_blocks`, `person_profiles`, `answer_reports` |
| `0043` | `safety_stops` (`0092`) |
| `0045` | `threads.changed_in`, `thread_removals`, `thread_change_clock` and three triggers (`0095`). A migration that rebuilds `threads` must make the triggers again |
| `0046` | kinds `memory_switched` and `memory_noted` (`0097`); this store keeps no person's notes |
| `0047` | kind `message_waited` (`0098`) |
| `0048` | kind `project_proposal` (`0099`) |
| `0044` | `cloud_agent_invitations` (`0093`) |
| `0024`, `0029`, `0035`, `0036` | API keys, their roles and use, `person_roles`, roles mode |

**Why rebuilds.** SQLite cannot alter a CHECK constraint, so a new event kind rebuilds `events` (and `outbox` for outbox kinds).
