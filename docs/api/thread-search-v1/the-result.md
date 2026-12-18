# Thread search: the result

Part of [searching a person's own threads (v1)](../thread-search-v1.md).

[Vectors: `queries/`](../examples/thread-search/queries/)

| Member | Rule |
|---|---|
| `rank` | **2** when the title matches, else **1** when the description matches, else **0** (only messages) |
| order | `rank` descending, then the thread `id` descending, compared as lower-case hyphenated UUID strings. They are UUIDv7, so the newest created is first. A later page may differ only if a thread was renamed, deleted or written to. |
| `next` | The `cursor` of the next page, present only if at least one more thread follows. A page of exactly the results left has none, so there is no empty last page. |
| `hits` | The title hit, if it matches. The description hit, if it matches. Then at most `MAX_MESSAGE_HITS` message hits, newest first (by `seq` descending). |
| `messageHits` | The exact number of matching messages ("and 2 more messages"). `0` for a thread found by title or description alone, which is not an error. |
| `query.terms` | The terms used. |

A message hit has the message's `seq`, its `role` (`person` or `agent`) and its `at`. Every hit has a [`snippet`](the-snippet.md).

**Archived threads** are included unless `archived` says otherwise: `include` (default), `exclude` or `only`. A hit does not say whether its thread is archived, but the `thread` does (`archived: true`). The `archived` and `branches` filters combine: `archived: only` with `branches: include` gives archived threads, branches included.

See [what `seq` names](seq.md).
