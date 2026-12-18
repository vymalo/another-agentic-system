# Metrics: load

Part of [Metrics](../metrics.md), which defines store and process scope. Durations and drops are in [Metrics: time and drops](time.md).

| Metric | Type, scope | Labels | What it counts |
|---|---|---|---|
| `orch_outbox_rows` | gauge, store | `state`: `due`, `waiting`, `leased` | Open outbox rows. Scale a worker pool on `due` |
| `orch_outbox_oldest_due_age_seconds` | gauge, store | - | Age of the oldest due row, 0 when none |
| `dispatcher_slots_in_use` | gauge, process | - | Slots busy with an outbox row |
| `dispatcher_slots_configured` | gauge, process | - | Slots configured, 0 where no dispatcher runs |
| `sse_subscribers_open` | gauge, process | - | Server-sent-event streams open now |
| `orch_agent_streams_open` | gauge, process | - | Agent streams in flight |
| `db_pool_connections` | gauge, process | `pool`, `state`: `in_use`, `idle` | Pool connections |
| `db_pool_max_connections` | gauge, process | `pool` | Most connections the pool holds |
| `db_pool_waiting` | gauge, process | `pool` | Callers waiting for a connection |

The `db_pool_*` series are absent when no pool is registered. `pool` is a name the binary chooses.
