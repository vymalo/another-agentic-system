# Usage and limits

## `UsageLedger` (ADR 0065, 0098), new required methods

- `breakdown(owner, month, by, limit)` returns the month cut by day, kind, conversation or agent (`orch_core::UsageBreakdown`). A cut's groups add up to `month`. The tasks of erased threads are the one conversation group naming no thread.
- `pseudonymise_erased(owner, pseudonym, keep_until)` puts the owner's rows that name no thread under `pseudonym` and marks them to go at `keep_until`. A second call changes nothing.
- `sweep_kept(now, limit)` removes rows whose time has come; the months sweep removes them once their month is old.
- `MemoryStore` clears the thread of an erased thread's rows, as the SQL stores do.
- Conformance cases hold every store to the breakdown, its limit and the split by client kind.

## Limits

- `limits.rs`: `LimitRule { resource, window, max, applies_to, on_exceed }` and `LimitTable`. `LimitTable::effective` picks the most specific rule: person over group over role over default. An assigned profile counts at the person's level. An administrator is exempt unless a rule names them.
- `meter.rs`: the `Meter` trait with `RunsMeter`, `MessagesMeter`, `TokensMeter`, `ThreadsMeter`, `FileStorageMeter`, and `Usage`. The sandbox resources have no meter: their cap is checked against what the agent declares (`orch_core::sandbox_fits`).
- `profiles.rs`: `ProfileAssignments` keeps the profile an operator gave a person; `MemoryProfileAssignments`.
- Testkits: `profiles_conformance!`, `meters_conformance!` (run in memory by `tests/profiles_conformance.rs`, `tests/meters_conformance.rs`).

**`RateLimiter::charge` (sys#1084, breaking for implementers).** `charge(key, BucketSpec, Charge, now)` takes several tokens, owes a debt bounded by minus the capacity, or refunds. `take` calls it. See `src/rate_limit.rs`.
