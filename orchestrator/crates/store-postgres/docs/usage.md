# Usage migrations

- **`0054_usage_day_and_kind`** adds `usage_tasks.day` (`YYYY-MM-DD`, UTC, inside `month`) and `kind` (`orch_core::UsageKind`) for `UsageLedger::breakdown`, backfilled from the log event the row's `seq` names. An erased thread's row goes to the month's first day as kind `agent`; so does a row an older build wrote without a day. Month totals do not move (`migration_0054_...` in `tests/usage_ledger.rs`).
- **`0058_usage_kept`** adds `usage_tasks.keep_until` and a partial index (ADR 0098). `pseudonymise_erased` re-keys an erased person's thread-less rows and sets the time; `sweep_kept` deletes due rows in batches, `SKIP LOCKED`.
