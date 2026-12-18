# Usage: the ledger of the people, part 2

Part 2 of [Usage: the ledger of the people](usage-ledger.md).

**Kind of work and day** (ADR 0065, amended 2026-12-11). Each row holds a UTC day and a kind from a closed set: `agent`, `sub_agent`, `asked_agent`, `title`, `description`, `embedding`, `memory_refinement`, `speech`.

- A task is `asked_agent` when its events' `path` starts with `ask-`.
- A `model_usage_total` that names a small job's `kind` has that kind. Every other task is `agent`.
- `sub_agent`, `embedding`, `memory_refinement` and `speech` are reserved, and no row has one yet. A task's total covers its sub-agents.

Small jobs count as rows of their own ([small jobs](7-small-jobs.md)). The store reads a month cut by day, kind, conversation or agent (`UsageLedger::breakdown`), and each cut adds up to the month. A task counts whole on the day of its latest event, so one that runs past midnight UTC moves to the later day.
