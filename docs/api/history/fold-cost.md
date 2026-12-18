# Thread history: the cost of a page

Part of [thread history pages](../history.md).

A page costs a connect's read and fold on the orchestrator every time. A page of older turns folds the whole prefix again, up to the chain that holds `before` and not beyond. Reading back through a thread of *L* events in pages of *p* events costs *L²/p* ([ADR 0059](../../architecture/09-architecture-decisions.md), decision 4).

A checkpoint of the projector would save the fold. The projector holds every message id, text record and run id it has seen, which is why this design has none.

**The option built is the web's: pages that grow** (20, 40, 80, up to `maxTurns`). That makes the sum *L log L*.

Measured on a thread of 12,000 events (`tests/history_cost.rs`, release, a shared 4-core machine):

- the newest 12 turns fold in 49 ms;
- reading back to the start in pages of 20 folds 306,000 events in 1.28 s;
- reading back in growing pages folds 85,000 events in 0.41 s.

`/metrics` exposes what a read costs: `history_pages_total`, `history_events_folded_total` and `history_fold_seconds_total`. They are this process's and name no thread and no person.
