# Thread search: operating a server

Part of [searching a person's own threads (v1)](../thread-search-v1.md).

What a person can find is what the index holds, and the index follows the log a server writes with every event. Three situations leave a thread unindexed.

**Threads from before the index** (migration `0025`) are not found. Nor are threads a build without the index wrote to. A new message, or `orchestrator search backfill`, indexes them.

- At startup the orchestrator logs one WARN line when any thread is unindexed: the count (capped at 100,000) and the command to run.
- The count is one `SELECT count(*) ... LIMIT`. It reads the whole `threads` table once when almost every thread is indexed, once per process start, never on a request.
- `search backfill` works through threads in pages, one transaction each, and prints a one-line JSON report with how many are `remaining`.

Other causes: [folding changes, old logs and cost](operating-fold-and-cost.md).
