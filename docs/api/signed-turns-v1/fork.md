# Signed turns: a fork

Part of [signed turns (v1)](../signed-turns-v1.md).

A fork whose agent lists the URI sends one run's rows. Each task is a new run that adam signs again (adam ADR 0068, decision 5), so rows of several tasks are not one chain.

The fork sends one run's rows, cut at the fork point. They keep that run's `run`, `cnv`, first `idx` and `prv`. Proposed: a `source` member naming the source context, which adam's decision 6 requires a fork message to name.

**The cut.** The fork point is a cut of the log at the end of a turn. It maps to the row paired with that turn's final message by the comparison, and the cut is that row's `idx`, inclusive.

- With per-run storage the run is the last task at or before the point.
- In the whole-transcript case it is the latest run's rows. If that run's prefix up to the cut no longer matches the history there, the fork sends no rows and continues as text. Adam signs again after a compaction or shortening.

Adam verifies the rows under the source run, then signs them again under the new run, so every signature of a run names that run.

Rows of another person's conversation are `-32602` (`InvalidParams`) and nothing is written. If the rows are refused, or the source thread was deleted ([ADR 0043](../../architecture/09-architecture-decisions.md)) and none exist, the fork continues with the history as text. The agent reads it as a person's words. A refusal is logged. Without the extension nothing changes.
