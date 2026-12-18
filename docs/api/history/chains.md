# History: chains, turns and pages

Part of [Thread history pages](../history.md).

- A **chain** runs from an event that **opens a run while none is open**. It ends at the first event after which **no run is open** (the thread is *settled*). A message that arrives while an agent works closes the open run and opens its own in the same event (`RunClose::Superseded`, [ADR 0036](../../architecture/09-architecture-decisions.md)). So steered runs are one chain, and a page never cuts inside it. Events with no frame (`ui_catalog`, `thread_shared`) belong to the chain before them.
- A **turn**, for `limit`, is a chain that starts with a person's message (the first chain counts as one). Chains between turns (a title, a tool attached, a CI report that opened its own run) ride with the turn before. They cost nothing of `limit`.
- A **page** is a whole number of **settled** chains covering events `[start, end]` with nothing missing, so the pages of a thread partition its log. **The open chain is never in a page**: the stream says it, in full, from `end`. A page's first frame is a `RUN_STARTED`, its last the end of a run.
