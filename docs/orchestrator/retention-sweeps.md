# Retention sweeps

Back to [the orchestrator](../orchestrator.md). The `worker` role runs the sweeps (ADR 0094); `control-plane` runs none.

- **Orphan sweep:** unnamed objects older than `retention.orphanFilesDays`.
- **File age sweep:** files of a thread idle past `retention.filesDays`, when a store is set and `retention.files` is not `bucket`. With `bucket` it needs an enabled bucket lifecycle rule, or refuses to start. It removes only files kept over an hour before it marks the thread, so a resumed thread keeps what it writes.
- **Journal sweep** (`agent-local` only): finished runs older than `retention.agentJournalDays`.
- Also: purge (files of deleted threads, ADR 0043), usage retention (`usage.retentionMonths`, ADR 0065) and inbox (`retention.inboxDays`).

## The counter

One counter on `/metrics`: `retention_removed_total{class}`. `class` is its only label, each class has a sample from the start at `0` and names no thread, person, agent or path. It resets to `0` on start. A sweep logs one count line, never a row. Keys: See the [config reference](../api/config/data/sharing.md).

| `class` | Counts | Key |
|---|---|---|
| `threads` | threads erased, with edits and children | `retention.threads.days` |
| `inbox`, `watches` | finished inbox rows; watches of idle threads | `retention.inboxDays` |
| `agent_journal` | finished local-agent runs | `retention.agentJournalDays` |
| `files_by_age` | objects of idle threads | `retention.filesDays` |
| `orphan_files` | unnamed objects | `retention.orphanFilesDays` |
| `answer_reports` | [reports on an answer](../api/answer-reports.md), after 90 days | fixed |
| `safety_stops` | records of [safety stops](../api/safety-stops.md), after 90 days | fixed |

A `forever` class stays at `0`, as does `files_by_age` in `bucket` mode.
