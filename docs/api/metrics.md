# Metrics

`GET /metrics` answers every metric the orchestrator exports, as Prometheus text (version 0.0.4). Every role serves it, the `worker` role too, so a scrape works on each process. A scrape of a store that cannot answer is 503 `store unavailable`.

No label holds a person, a thread, a key, a token or a secret. A label is one of a closed set, or the id of a configured agent.

## How to read the tables

- **Scope: store** means every replica reads the number from the database, so all replicas give the same value. Aggregate it with `max`.
- **Scope: process** means the process counts it since it started. A counter restarts at 0, which Prometheus handles with `rate()`. Aggregate it with `sum`.
- A counter with a closed label lists every label value, at 0 before its first event. A histogram lists a series only after its first observation.

## The outbox

| Metric | Type | Labels | Scope | What it counts |
|---|---|---|---|---|
| `orch_outbox_rows` | gauge | `state`: `due`, `waiting`, `leased` | store | Open outbox rows by state. Scale a worker pool on `due`. |
| `orch_outbox_oldest_due_age_seconds` | gauge | none | store | Age of the oldest due row, 0 when none. |

## Load of this process

| Metric | Type | Labels | Scope | What it counts |
|---|---|---|---|---|
| `dispatcher_slots_in_use` | gauge | none | process | Dispatcher slots busy with an outbox row. |
| `dispatcher_slots_configured` | gauge | none | process | Slots this process was configured with, 0 where no dispatcher runs. |
| `sse_subscribers_open` | gauge | none | process | Server-sent-event streams open now. |
| `db_pool_connections` | gauge | `pool`, `state`: `in_use`, `idle` | process | Database pool connections. |
| `db_pool_max_connections` | gauge | `pool` | process | The most connections the pool holds. |
| `db_pool_waiting` | gauge | `pool` | process | Callers waiting for a pool connection. |

The `db_pool_*` series are absent when no pool is registered. The label `pool` is a fixed name the binary chooses.

## Time

| Metric | Type | Labels | Scope | What it measures |
|---|---|---|---|---|
| `orch_rpc_duration_seconds` | histogram | `procedure` | process | A procedure of the chat or public schema, from request in to response out (the first byte for a stream). |
| `orch_agent_call_duration_seconds` | histogram | `agent` | process | The time an agent takes: its calls and the waits for its events. Never the orchestrator's own time. |
| `orch_hop_added_seconds` | histogram | `phase`: `first_byte`, `event` | process | The orchestrator's own time: how long it holds an event of an agent's stream before it asks for the next. |
| `history_fold_seconds_total` | counter | none | process | Seconds spent reading the log and folding it for history pages. |

`rate(history_fold_seconds_total) / rate(history_pages_total)` is the mean cost of a history page.

## Agent streams

| Metric | Type | Labels | Scope | What it counts |
|---|---|---|---|---|
| `orch_agent_streams_open` | gauge | none | process | Streams from agents in flight. |
| `orch_stream_lagged_events_total` | counter | none | process | Wakeup events a stream's queue overflowed and dropped. The stream resynchronises from the store. |
| `child_sessions_dropped_total` | counter | `reason`: `rejected`, `malformed`, `ledger_full`, `child_deleted`, `refused`, `foreign_context` | process | News about child sessions that was not applied. |
| `access_tier_echoes_dropped_total` | counter | none | process | Access tier echoes that were not one of the four tiers. |

## Threads, history and clients

| Metric | Type | Labels | Scope | What it counts |
|---|---|---|---|---|
| `threads_created_total` | counter | `client`: `phone`, `desktop`, `web`, `agent`, `unknown` | process | Threads created by a person's request, forks included. |
| `user_messages_total` | counter | `client` (as above) | process | Messages of people logged. |
| `history_pages_total` | counter | none | process | Pages of thread history answered. |
| `history_events_folded_total` | counter | none | process | Log events folded for those pages. |
| `threads_deleted_total` | counter | none | process | Threads deleted, the edits of a deleted thread included. |
| `late_input_dropped_total` | counter | `source`: `dispatcher`, `inbox` | process | Results and rows held for a thread deleted meanwhile, dropped and never retried. |
| `thread_purges_pending` | gauge | none | store | Deleted threads whose files are still to be erased. Left out when the store cannot say. |
| `accounts_erased_total` | counter | none | process | Accounts erased. |
| `retention_removed_total` | counter | `class`: `threads`, `inbox`, `watches`, `agent_journal`, `files_by_age`, `orphan_files` | process | Rows, runs and objects removed by the retention sweeps. |

## Sharing and reports

| Metric | Type | Labels | Scope | What it counts |
|---|---|---|---|---|
| `share_changes_total` | counter | `action`: `share`, `widen`, `narrow`, `rotate`, `revoke` | process | Changes of a thread's share by its owner. |
| `shared_reads_total` | counter | `visibility`: `internal`, `public` | process | Times a shared thread was opened through its link. |
| `answer_reports_total` | counter | `home`: `cloud`, `device`; `kind`: `wrong`, `harmful`, `unhelpful`, `other` | process | Reports on an answer. |

## Usage

| Metric | Type | Labels | Scope | What it counts |
|---|---|---|---|---|
| `usage_reports_dropped_total` | counter | `reason`: `invalid`, `job_limit`, `sandbox_invalid` | process | Token usage reports not logged, or sandbox members left out of logged totals. |
| `usage_tasks_swept_total` | counter | none | process | Tasks of the usage ledger removed by the retention sweep. |

## API keys and schedules

| Metric | Type | Labels | Scope | What it counts |
|---|---|---|---|---|
| `api_keys_created_total` | counter | `roles_mode`: `snapshot`, `follow` | process | API keys made. |
| `api_keys_revoked_total` | counter | none | process | API keys revoked by their maker. A key that expires is not counted. |
| `api_key_auth_total` | counter | `result`: `ok`, `invalid`, `unavailable` | process | Bearers shaped like a key that were checked. `invalid` covers a revoked, expired or unknown key and a followed maker not seen in time. A rising `invalid` is worth an alert. |
| `schedules_fired_total` | counter | none | process | Firings whose message was accepted. |
| `schedules_stopped_total` | counter | `reason`: `key_gone`, `key_expired`, `permission_lost`, `person_erased`, `missed` | process | Schedules stopped: for a reason of authority, or a one-time schedule that missed its time. |
| `schedules_held_total` | counter | `reason`: `blocked`, `roles_stale`, `allowance`, `agent_unavailable`, `other` | process | Firings held or refused for a reason of the moment. The schedule stays active. |

[Stopping a schedule](schedules-v1/stopping.md) explains the reasons.

## Not exported

The orchestrator exports no metric of the edge or the database server. Scrape those from their own endpoints.
