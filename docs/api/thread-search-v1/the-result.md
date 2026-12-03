# Searching a person's own threads (v1): The result

This page is part of [Searching a person's own threads (v1)](../thread-search-v1.md).

## The result

[Vectors: `queries/`](../examples/thread-search/queries/)

| Member | |
|---|---|
| `rank` | **2** when the title matches, else **1** when the description matches, else **0** (only messages) |
| order | `rank` descending, then the thread's `id` descending, ids compared as **lower-case hyphenated UUID strings** (they are UUIDv7, so the newest created first). A page that is read later may differ from an earlier one only because a thread was renamed, deleted or written to in between |
| `next` | the `cursor` of the next page, **present only if at least one more thread follows the last of this page**: a page of exactly the results left has none (no empty last page) |
| `hits` | the **title** hit, if it matches; the **description** hit, if it matches; then **at most `MAX_MESSAGE_HITS`** message hits, **newest first** (by `seq`, descending) |
| `messageHits` | the **exact** number of matching messages, so a client can say "and 2 more messages". It is `0` for a thread found by its title or its description alone: a thread is a hit when any of the three matches, and a result with `messageHits: 0` is not an error |
| `query.terms` | the terms used, so a client can say what was searched for |

A **message hit** has the message's `seq` (the number to open the thread at: `getThreadHistory?since=<seq>` as for a `#m-<seq>` link), its
`role` (`person` or `agent`) and its `at`. Every hit has a `snippet`.

**What `seq` names, and where a client goes.** The `seq` of a message hit is the log position of **that message**: the person's own `user_message`
when `role` is `person`, the agent's final `agent_message` when `role` is `agent`. A title or a description hit has no `seq` and opens the thread
as usual. A client that can anchor any message by `seq` goes there. A client that can anchor only the person's messages (the web draws an
element with the id `m-<seq>` for those alone) goes, for an agent's answer, to **the last person's message whose `seq` is at or before the
hit's `seq`**: the message that started the turn the answer belongs to. It SHOULD wait for the transcript to be drawn before it decides that
no message has the exact `seq`.

**Archived threads** are included unless `archived` says otherwise: `include` (the default), `exclude` (not archived) or `only` (archived
only). A hit does not say whether its thread is archived: the `thread` does (`archived: true`). `archived` and `branches` are two filters
that combine: with `archived: only` and `branches: include`, the archived threads, branches included, and a branch that is not archived is not one.

## The snippet

[Vectors: `snippet.json`](../examples/thread-search/snippet.json)

The snippet of a document's text for the terms is made like this. **No markup is ever written**: a client draws the plain runs and the marked
ones itself and MUST NOT interpret anything of the text as markup.

1. **Flatten.** Replace every run of U+0020, U+0009, U+000A and U+000D by one space, and trim the ends (the whitespace of
   [`thread-markdown-v1.md`](../thread-markdown-v1.md)). Everything below is on this text; offsets are UTF-16 code units into it.
2. **The first match** is the first word whose key starts with at least one term. None: no snippet (the document does not match).
3. **Start.** Look at the up to `CONTEXT_WORDS` words in front of the first match; of those that start no further than `CONTEXT_UNITS` before
   the first match starts, take the **earliest**. Its start is the window's start; with none, the match's own.
4. **End.** The window ends at the end of the **last word that ends no later than the start plus `WINDOW_UNITS`**, and never before the end of
   the first match.
5. **Edges.** If the window's first word is the text's first word and starts within `EDGE_UNITS`, the start becomes 0. If its last word is the text's last
   word (there is no later word, not even beyond `MAX_WORDS`) and the text ends within `EDGE_UNITS` after it, the end becomes the length of the text. So `"login" is bad`
   keeps its quotes and `Fix login.` its full stop.
6. **The result:** `text` is the text between start and end, `cutStart` is `start > 0`, `cutEnd` is `end < length`, and `matches` are the words
   inside the window whose key starts with a term, as `{start, end}` **relative to `text`**, in order. A window never starts or ends inside a
   surrogate pair: its edges are word edges, 0 or the length.

Every comparison above is **inclusive**: a context word that starts exactly `CONTEXT_UNITS` before the first match is in, a word that ends
exactly `WINDOW_UNITS` after the start is in, and text left over exactly `EDGE_UNITS` long is kept (the vectors have the boundary on both
sides of each: 100 and 101, 200 and 201, 20 and 21). Only U+0020, U+0009, U+000A and U+000D are whitespace to the snippet: a no-break space
(U+00A0) or a line separator (U+2028) is a character of the text and stays. The `MAX_WORDS`-th word can end a window, and the text's end is kept
after it only when no word follows, not even one beyond `MAX_WORDS`.

A client writes "…" in front when `cutStart` and after when `cutEnd`; it MAY use its own length for what it shows, the offsets always stay
in UTF-16 units of `text`.

## The vectors of the corpus

`corpus.json` holds a person's threads and `queries/*.json` what each request answers: the `terms`, the ordered `results` (`id`, `rank`,
`messageHits`, `hits`) and whether there is a next page, or the `code` of the 400. A request that has `"cursor": "$previous"` sends the `next`
of the answer before it. Each file is one rule at a time: a rank order, the three-hit limit, a replaced message, a fork, an archived thread, a
branch, accents, Cyrillic, CJK, digits, hostile text, no terms, paging and the refusals.

## Limits and errors

| | |
|---|---|
| the body | **one JSON object**, with only `q` (a string, required), `limit`, `cursor`, `archived` and `branches`: any other member (**there is no `owner`**: a person's threads are the only ones there are to search), a member twice, a body that is not an object, or a lone surrogate in any string is 400 `bad_request`. **`null` is a value like any other and not an absent member**: `"limit": null` is the wrong type, 400 `bad_request`, for every member |
| `limit` | threads per page, **a JSON integer literal** from 1 to 50, **default 20**: `20.0` and `2e1` are not integers and are 400 `bad_request`, and so is a number out of range |
| `cursor` | **a position, not a capability**: the `next` of the page before, a rank and a thread id, checked against the **terms** and the `archived` and `branches` of the request (not the text of `q`: `zebra` and `ZEBRA!!` have the same terms, so a cursor of one is the cursor of the other). It carries no authority: the owner filter applies to whoever sends it, so another person's cursor gives them only their own threads. **A cursor that does not decode to a valid position, or whose terms and filters are not the request's, is 400 `bad_cursor`**, even when the query keeps no term. What is in a cursor is each server's own, and a server SHOULD refuse a rank outside 0 to 2 and an id that is not a lower-case hyphenated UUID |
| `archived`, `branches` | `exclude`, `only`, `include` and `include`; anything else is 400 `bad_request`. `branches` is absent or `include` |
| 401, 403 | no sign-in; no `thread.read` |
| 415 | the media type is not **exactly `application/json`**: parameters such as `charset=utf-8` are allowed and the case is ignored, but `application/problem+json`, `application/json-seq` and a missing `Content-Type` are 415 |
| 429 `rate_limited` | a person searches in bursts and then a few times a second; `Retry-After` says, **in seconds**, how long to wait |
| 503 `search_unavailable` | the store is down, the whole search took more than 2 seconds (one budget for all its statements), or this process already runs as many searches as it runs at once (8, for everybody: it answers at once and does not queue); `Retry-After` says, **in seconds**, when to try again |

**When two errors apply, the first of these wins:** 401, then 429, then 403, then 415, then the shape of the body (400 `bad_request`: not an
object, a member that is not allowed or twice, a wrong type, `null`, a lone surrogate, a `limit` that is not an integer literal), then `q`
(400 `query_empty`, then `query_too_long`), then the range of `limit`, then `archived`, then `branches` (400 `bad_request`), then the
cursor (400 `bad_cursor`), and last the store (503). So `{"q": "", "limit": "x"}` is `bad_request` (the shape is read first), `{"q": " ",
"limit": 0}` is `query_empty`, and `{"q": "a", "cursor": "x"}` is `bad_cursor` (a query that keeps no term is checked against the cursor
too). `requests.json` holds every one of these.

The query is **never in a URL** (the route is a `POST`, a safe read: it writes nothing) and a server's log lines hold the number of terms and
nothing of the words.

## Limitations (what this is not)

- **No stemming, no synonyms, no typo tolerance, no phrase or boolean query.** Whole words, by their start.
- **No segmentation of Chinese, Japanese or Thai**: a run of letters with no space is one word.
- **Only the first `MAX_WORDS` words** of a title, a description or a message are searched.
- **The result is the person's own threads**, not shared links ([ADR 0040](../../architecture/09-architecture-decisions.md)): there is no search
  under `/api/shared` or `/api/public`.
- **File names, step input and output and reasoning are not searched** on purpose (the words of the agent are its final answers).
- **Unicode.** The vectors use only characters of Unicode 13 and earlier; whether another runtime's tables agree beyond that is *unverified*.
- **A fraction is its digits.** `½` is `12`; `1/2` is two one-digit words and finds nothing (see "The query").

## Operating a server (the orchestrator)

What a person can find is what the index holds, and the index is a function of the log that a server writes with every event. Three
situations leave a thread unindexed, and each is told and cured:

- **Threads from before the index existed** (migration `0025`), and threads a build without the index wrote to, are **not found** until a
  new message, or `orchestrator search backfill`, indexes them. At startup the orchestrator logs **one WARN line** when any thread is
  unindexed: the count (capped at 100,000) and the command to run. The count is one `SELECT count(*) ... LIMIT`: it stops at the cap, but
  reads the whole `threads` table once when almost every thread is indexed, once per process start and never on a request. `search
  backfill` goes through the threads in pages, one transaction each, and prints in its one-line JSON report how many `remaining`.
- **A change to the folding rules** (a change to the fold, or a bump of a dependency whose Unicode tables it reads) raises
  `orch_core::search::FOLD_VERSION`. A thread stored under another version is **unindexed**: it is **not found at all** (never found by
  keys made by the old rules for a query made by the new ones), its next commit or `search backfill` indexes it again from the start,
  replacing its rows, and `search backfill --rebuild` does it for every thread. A failing `fold.json` vector after a dependency bump means:
  raise the version.
- **A long old log.** A commit to a thread the index is behind catches up **at most 500 older events** besides its own, and moves the
  watermark only as far as it got (never past a gap); the rest is for the next commits and the backfill. **Until it is caught up, a thread
  is found only for what is indexed**: its title, its description, the messages of the part caught up and the messages of the commits since;
  an older message of the part not yet reached is not a hit, and it is never a wrong one (a message that a later final message replaces is
  not indexed).

Cost: each search is one transaction with **one 2-second budget for all its statements** (each gets what the ones before left), and a
process runs at most 8 searches at once, for everybody (a ninth is a 503 at once). What is **not** bounded is the cost of a prefix term over
a very large shared index (one index spans every person; a person's threads are found by the owner filter, not by a smaller index): see
[ADR 0068](../../architecture/09-architecture-decisions.md) for what follows if that is ever too slow.
