# Searching a person's own threads (v1): Client recipe

This page is part of [Searching a person's own threads (v1)](../thread-search-v1.md).

## Client recipe

The recipe is in the description of [`searchThreads`](../../../orchestrator/schema/chat.cstack) too:

1. If `GET /api/config` has no `search`, offer no box.
2. Debounce about 250 ms, cancel the request in flight when the text changes, and drop an answer that is not for the latest text.
3. Send `{"q": text}` (the server trims, folds and bounds it; do not do it yourself). Draw each result with `thread.title`, and each hit's
   `snippet.text` split at `matches` into plain and marked runs, with "…" where `cutStart` or `cutEnd`. Say `messageHits` beyond the hits shown.
4. Opening a message hit opens the thread at `seq` (`getThreadHistory?since=<seq>`, as for a `#m-<seq>` link); a title or description hit opens
   it as usual.
5. For more, send the same request with `cursor` set to `next`, until `next` is absent.
6. On 429 wait `Retry-After`; on 503 say the search is unavailable and offer to try again.

## API gaps found

None new in the API. The web's box (slice 7b) found one thing the page did not say, now said ("What `seq` names, and where a client goes"): where a
client that can anchor only a person's messages goes for a hit in an agent's answer. A message hit's `seq` closes part of the first gap of [ADR 0067](../../architecture/09-architecture-decisions.md):
a message's `seq` is now a field of a search hit; it is still not a field of the other messages of the API.
