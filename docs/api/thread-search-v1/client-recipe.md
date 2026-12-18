# Thread search: client recipe

Part of [searching a person's own threads (v1)](../thread-search-v1.md).

The recipe is also in the description of [`searchThreads`](../../../orchestrator/schema/chat.cstack).

1. If `GET /api/config` has no `search`, offer no box.
2. Debounce about 250 ms. Cancel the request in flight when the text changes, and drop an answer that is not for the latest text.
3. Send `{"q": text}`. The server trims, folds and bounds it, so do not.
4. Draw each result with `thread.title`. Draw each hit's `snippet.text` split at `matches` into plain and marked runs, with "…" where `cutStart` or `cutEnd`. Say `messageHits` beyond the hits shown.
5. A message hit opens the thread at `seq` (`getThreadHistory?since=<seq>`, as for `#m-<seq>`). A title or description hit opens it as usual.
6. For more, send the same request with `cursor` set to `next`, until `next` is absent.
7. On 429 wait `Retry-After`. On 503 say the search is unavailable and offer to try again.

**API gap.** A message hit's `seq` closes part of the first gap of [ADR 0067](../../architecture/09-architecture-decisions.md). It is still not a field of the other messages of the API. Where a client that anchors only person messages goes for an agent hit: [what `seq` names](seq.md).
