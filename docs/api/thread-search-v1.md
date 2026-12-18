# Searching a person's own threads (v1)

- **Status:** contract written 2026-11-15 for the owner's "LibreChat-grade, client-agnostic" plan
  ([ADR 0067](../architecture/09-architecture-decisions.md), wave 1, slice 7), decided by
  [ADR 0068](../architecture/09-architecture-decisions.md). It describes what the orchestrator does and what the web's mock
  server does, and the web's search box (slice 7b, 2026-11-15) draws it from this page and the mock. It is *unverified* against a real
  orchestrator and by a client other than the web.
- **What it covers:** the one route, [`searchThreads`](../../orchestrator/schema/chat.cstack) (`POST /api/search/threads`), and the rules a server follows so that
  **every server and every client agree on the same threads, the same snippets, the same offsets and the same order**: what a word is,
  how a word is folded, how a query is read, when a document matches, how the snippet is cut and how the hits are ranked. Nothing here
  depends on a database's text search or a ranking function: [`orch_core::search`](../../orchestrator/crates/core/src/search.rs) (Rust) and
  [`web/mock/search.ts`](../../web/mock/search.ts) (TypeScript) are two implementations of this page, and a third reads it the same way.
- **Conformance vectors:** [`examples/thread-search/`](examples/thread-search/): `fold.json` (text to words and keys), `query.json` (a
  query to its terms, or its error), `snippet.json` (a text and terms to the snippet), `corpus.json` with `queries/*.json` (a person's
  threads, and what each request of them answers), and `requests.json` (raw bodies and headers, and the status and `code` each is
  answered with: the media type, the shape of the body, and which error wins). The Rust core reads the first three, the Rust API
  reads the last three, and the mock's tests read all of them; a test of each holds this page's numbers to the code.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

A person searches **their own threads and nobody else's** ([ADR 0039](../architecture/09-architecture-decisions.md)): the
route needs `thread.read`, which every role has for its own threads, and no role reads more. What it finds is always a subset of what
[`listThreads`](../../orchestrator/schema/chat.cstack) lists for the same `archived` and `branches`. The server enforces this; a client only offers the box.

## Constants

| Name | Value | Meaning |
|---|---|---|
| `MAX_QUERY_LENGTH` | 200 | the longest query, in Unicode scalar values, after it is trimmed |
| `MAX_TERMS` | 8 | the most terms of a query that are used |
| `MIN_TERM` | 2 | a term of fewer code points is dropped |
| `MAX_KEY` | 64 | the longest key in code points: a longer word is not indexed, a longer term is cut |
| `MAX_WORDS` | 3000 | the most words of one document that are searched |
| `MAX_MESSAGE_HITS` | 3 | the most message hits one thread shows |
| `CONTEXT_WORDS` | 6 | the words in front of the first match that a snippet starts with, at most |
| `CONTEXT_UNITS` | 100 | a snippet does not reach further back than this before the first match, in UTF-16 units |
| `WINDOW_UNITS` | 200 | a snippet is about this long, in UTF-16 units |
| `EDGE_UNITS` | 20 | text left over at the very start or end of a document is kept up to this much, in UTF-16 units |

## Words and keys

[Vectors: `fold.json`](examples/thread-search/fold.json)

A **word** is a maximal run of code points of the Unicode general categories L (letter), M (mark) and N (number): `[\p{L}\p{M}\p{N}]+`.
Everything else (space, punctuation, symbols, emoji, `@`, `'`, `-`, `_`, `.`) separates words and is in none. A text has **at most
`MAX_WORDS` words**: the 3,001st and every later one is not a word, so it is searched and marked by nobody. The cap is the same for a
title, a description and a message. A word has a start and an end,
**UTF-16 code unit offsets** into the text it is in (`end` is the offset after its last unit), so an emoji or a letter outside the Basic
Multilingual Plane counts two.

The **key** of a word is what it is searched by:

1. Normalise it to **NFKD**.
2. Remove every code point of category M.
3. Convert it to lower case (the full Unicode mapping: `toLowerCase` in JavaScript, `to_lowercase` in Rust).
4. Replace `œ` by `oe`, `æ` by `ae`, `ß` by `ss`, and the final sigma `ς` by `σ` (NFKD leaves the first three whole, and French and
   German need them; the sigma has two lower-case forms for one letter).
5. Remove every code point that is not a letter (L) or a number (N): NFKD can leave a symbol behind (the fraction slash of `½`).

A word with **no key** (nothing is left, or the key is longer than `MAX_KEY` code points) is a word, and is never matched. There is **no
stemming, no language and no word segmentation**: a run of Chinese or Japanese letters with no space is one word, so only its start can
match (see the vectors), and the term `walked` does not find the word `walk`; a term is a *prefix* of a key, which covers plurals and typing
as you go.

A **document** is a thread's title, a thread's description, or one message. Its **keys** are those of its words. The 64-code-point limit is
on the key and not the word because NFKD can make a letter into many (`ﷺ` is eighteen).

## What is searched

[Vectors: `queries/`](examples/thread-search/queries/)

| Document | Searched | Never searched |
|---|---|---|
| the title | always | |
| the description | when the thread has one | |
| a person's message | the `text` of every `user_message` | the files they attached |
| an agent's message | the `text` of an `agent_message` that is **final** (`final: true`) and whose `purpose` is not `working` | partial messages (`final: false`), working text, reasoning, steps (their input and output), tool results, surfaces and plans, a form's answers, file names, usage, checks, shares |

A final `agent_message` **replaces** the earlier ones of the same thread with the same `messageId`: only the last is searched (and not at all
when the last is working text). It is the rule that [`thread-markdown-v1.md`](thread-markdown-v1.md) uses to find an agent's answer. A
person's message is never replaced: two `user_message`s are two messages. **A message with `final: false` is ignored: it is not searched
and it replaces nothing**, whatever its `messageId` and `purpose` (a later partial never takes away an earlier final answer). An **empty
description is no description**: it matches nothing and has no hit.

**Forks.** A fork's log starts with its parent's events up to the cut ([ADR 0029](../architecture/09-architecture-decisions.md)).
**While the parent exists** (the thread's `forkedFrom.threadId` is set) the copied events give **no message hit**: the parent shows them. Once the
parent is deleted the fork stands alone, and its copied events are its own words. A fork's own title, description and events always count.
The events a fork **copied** are those with `seq` up to its cut (`copiedThrough`), and the rest are its own. **A replacement across the cut
is the fork's own**: when a fork's own final message has the `messageId` of a copied one, it replaces it as in any log, so the copied message
is searched by nobody (not in the fork, whether the parent exists or not, and not as a message of the parent, which keeps it), and the
replacement is a message of the fork like any other.
A thread made by an edit of a message is a **branch**, searched only when the request says `branches: include`, as in `listThreads`.

## The query

[Vectors: `query.json`](examples/thread-search/query.json)

`q` is read like this, in this order:

1. **Trim** the code points U+0020, U+0009, U+000A and U+000D from both ends, and only those (a no-break space is not blank). Nothing left: **400
   `query_empty`**.
2. More than `MAX_QUERY_LENGTH` Unicode scalar values (code points: an emoji is one): **400 `query_too_long`**.
3. Read the words of `q` and take the key of each (no limit on the number of words; there are at most 200 characters).
4. Cut every key to its first `MAX_KEY` code points, drop the keys of fewer than `MIN_TERM` code points, drop a key that an earlier one
   equals, and keep the first `MAX_TERMS`. These are the **terms**.

A query with a **lone surrogate** (`"\ud800"` in the JSON) is not text: the body is a 400 `bad_request`, as for any string. A vulgar
fraction is folded like any letter: `½` is the term `12`, so `1/2` (two words of one digit each, both dropped) does not find it.

A query with **no term** (`a`, `!!`) is not an error: **200 with `terms: []` and no result**. Quotes, `OR`, `-`, `*`, `:`, `|`, `&`, `!`,
parentheses and SQL are punctuation or words like any others: **there is no query syntax**. A server MUST NOT put `q` or any text of it into
a SQL string, a query language of a database or a log line; only the terms, which are letters and digits, may reach an index.

## When a document matches

A document **matches** when **every term is a prefix of the key of at least one word of the document** (two terms may be prefixes of the
same word). Terms are never split between documents: `tomatoes basil` finds a message that has both, and not a thread whose one message has
`tomatoes` and whose other has `basil`. A thread is a **hit** when its title, its description or at least one of its messages matches.

## More of this page

These sections are on pages of their own:

- [The result](thread-search-v1/the-result.md)
- [What `seq` names](thread-search-v1/seq.md)
- [The snippet](thread-search-v1/the-snippet.md)
- [Snippet boundaries and vectors](thread-search-v1/snippet-boundaries.md)
- [Limits and errors](thread-search-v1/limits-and-errors.md)
- [Error statuses](thread-search-v1/error-statuses.md)
- [Which error wins](thread-search-v1/error-order.md)
- [Limitations](thread-search-v1/limitations.md)
- [Operating a server](thread-search-v1/operating-a-server-the-orchestrator.md)
- [Folding changes, old logs and cost](thread-search-v1/operating-fold-and-cost.md)
- [Client recipe](thread-search-v1/client-recipe.md)
