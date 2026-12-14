# A person's memory (v1)

A person's memory is short notes about them — *"I deploy with Helm"*, *"the staging cluster is called
kestrel"* — written by the person or by an agent they enabled, and read by an agent only when it asks. It is **off
until the person turns it on**, **one switch per agent**, and a note saved while it is on is **stored at once**: there
is no approval step ([ADR 0091](../architecture/09-architecture-decisions.md), the owner's answer
to ANR-Q59, 2026-11-24).

Memory is **tools, not context**: nothing in this page is ever put into a prompt by the orchestrator. An agent reaches a
note only through the three built-in tools of [`thread-tools/v1`](thread-tools-v1.md), and every call is a step of the
thread with its input and output.

**Status:** contract accepted 2026-11-24 with the decision. **Built:** the store (2026-11-28: the port, its testkit, the in-memory and Postgres adapters). The erase with the account is built too: `AccountErase` calls `MemoryNoteStore::delete_all_for` since slice M1. So is **slice M1, the person's own notes and settings**: the routes below, behind the `memory` section, **off unless written**. **Not built:** slice **M2**, the three agent tools, the `memory_switched` event, the thread's switch and the web page. M1 has no way for an agent to reach a note, so the grants it stores change nothing yet.

## Constants


| Name | Value | Why |
|---|---|---|
| `MAX_NOTE_BYTES` | 1024 | One note is short by design; a longer text is a file ([ADR 0032](../architecture/09-architecture-decisions.md)) or a prompt ([`prompts-v1`](prompts-v1.md)) |
| `MAX_NOTES` | 200 | A person's memory is a handful of facts, not a document store. `memory_save` over it is refused, never a silent eviction |
| `MAX_READ_NOTES` | 50 | What one `memory_read` returns, newest first, whatever the person holds |
| `MAX_QUERY_BYTES` | 128 | The filter of `memory_read` is a word or a short phrase, matched case-insensitively as a substring of the note's text |

## The switch, and the grants

Two things must be true before an agent gets any memory tool, and they are different questions:

1. **The person's grant, per agent** — `GET`/`PUT /api/me/memory-settings`. Per agent id: `read` (may it read notes) and
   `write` (may it save and forget notes). **Both are `false` by default**; nothing exists for an agent the person never
   enabled. The change is the additive event `memory_switched`, so the person's own settings are as replayable as
   everything else they do.
2. **The thread's switch** — per conversation, `off` by default, set by the person. It is what makes memory a decision
   about *this* conversation rather than a global state of the account.

The tools are listed in `tools/list` **only** to a thread's **main caller**, only while the thread's switch is `on`, and
only for an agent holding the grant for that tool (`memory_read` needs `read`; `memory_save` and `memory_forget` need
`write`). A tool that is not listed is not callable: a call to it is `unknown tool`, exactly as for any other unlisted
name.

**No memory tool is listed to a child session** or to an asked agent (`ask:<n>`): a helper does not write into the
memory of the thread that spawned it ([ADR 0072](../architecture/09-architecture-decisions.md)).

## The tools

All three take a JSON object and answer a JSON object; a refusal is an error result, never an empty success.

### `memory_read`

```json
{ "query": "helm", "limit": 10 }
```

Both members are optional. `query` filters on the note's text (case-insensitive substring, at most `MAX_QUERY_BYTES`);
`limit` is clamped to `1..=MAX_READ_NOTES`. The answer is the person's notes, **newest first**:

```json
{ "notes": [ { "id": "m-7f3a1c2e9b4d", "text": "I deploy with Helm", "savedAt": "2026-11-24T09:41:02Z", "writtenBy": "coder" } ], "total": 1, "truncated": false }
```

`writtenBy` is the member name that saved it, or `person` for a note the person wrote. `truncated` is `true` when more
notes matched than were returned or when `limit` cut the answer — the agent must never infer completeness from a short
list.

### `memory_save`

```json
{ "text": "I deploy with Helm" }
```

Stores the note **at once** and answers `{ "id": "m-…", "savedAt": "…" }`. `text` is trimmed; empty, whitespace-only, or
longer than `MAX_NOTE_BYTES` is refused. Over `MAX_NOTES` the call is refused: an agent must forget something first, and
the person sees the refusal step rather than a note silently disappearing.

### `memory_forget`

```json
{ "id": "m-7f3a1c2e9b4d" }
```

Deletes the note and answers `{ "forgotten": true }`. **Idempotent**: an id that is not there (already deleted, or never
this person's) answers `{ "forgotten": false }` — a success, so a retry is safe. It never reveals whether an id belongs
to somebody else (the answer is the same `false`).

## Errors, and which wins

Checked in this order, and the first that applies is the answer:

| Code | When |
|---|---|
| `memory_off` | The thread's switch is `off`. Nothing else is read; a call never leaks whether notes exist |
| `no_grant` | The thread is `on` but this agent lacks the grant for this tool (`read`, or `write` for save and forget) |
| `not_main_caller` | The caller is not the thread's `main` (a child session or an asked agent) |
| `too_long` | `memory_save`: `text` over `MAX_NOTE_BYTES` (the error names the bound, never echoes the text) |
| `too_many` | `memory_save`: the person already holds `MAX_NOTES` |
| `invalid` | A member of the input is of the wrong type, or `query` is over `MAX_QUERY_BYTES` |

A tool that is not listed is `unknown tool`, the same as any other name that is not there: the refusal of
`not_main_caller` and `no_grant` exists for a client that called a tool from a surface where it briefly was listed, and
the two must not differ in what they reveal.

## What the server logs

- The **call and its outcome** as a step of the thread: the tool's name, its input, its output, cut and redacted as any
  step is ([ADR 0030](../architecture/09-architecture-decisions.md)).
- **Never** a note's text in any other log line: not in the route logs, not in an error, not in a metrics label. A note
  is the person's words, and the log is not the place for them.
- The **event** `memory_switched` records a change of the person's settings; the note's own record is a row, not an
  event.

## The routes, in short

The API is the procedures (ADR 0133); each stands for one route. The six below are built (slice M1).

| Procedure | Route | What |
|---|---|---|
| `listMyMemories` | `GET /api/me/memories?limit=&offset=` | The person's notes, newest first, paged |
| `createMyMemory` | `POST /api/me/memories` | Write a note of their own (`{text}`), written by `person` |
| `editMyMemory` | `PATCH /api/me/memories/{memoryId}` | Replace the words of one note (`{text}`) |
| `deleteMyMemory` | `DELETE /api/me/memories/{memoryId}` | Delete one (idempotent) |
| `getMyMemorySettings` | `GET /api/me/memory-settings` | The grants, per agent, and the default |
| `putMyMemorySettings` | `PUT /api/me/memory-settings` | Change one agent's `read`/`write` (`{agent, read, write}`) |

No permission is needed for any of them: they are the person's own data ([ADR 0039](../architecture/09-architecture-decisions.md)),
the same rule as `/api/me/prompts`. The owner is the signed-in caller, never a member of a request.

## What M1 does

**Off unless written.** Without a `memory` section in the configuration (`memory: {}` turns it on; it has no key) every
procedure answers 404 `memory_disabled` and nothing is kept. With it on, every agent still has no grant until the person
gives one, and no agent can reach a note in M1 at all.

- **A list** is the person's own notes, newest first. `limit` is 1 to 100 (default 50), `offset` from 0. The answer is
  `{notes, total, nextOffset?}`; `nextOffset` is absent on the last page.
- **A write** stores the note at once. Text that is empty after trimming, or holds a NUL character, is 400 `invalid`.
  One over `MAX_NOTE_BYTES` is 400 `too_long`. The person's 201st is 409 `too_many`, and nothing is evicted.
- **An edit** replaces the words and keeps the note's id, place and `savedAt`; `writtenBy` becomes `person`, because the words
  are theirs now. It has the same bounds as a write.
- **Another person's note** is never found. An edit answers the 404 of an id that never existed; a delete answers the success
  of one that is gone. Nothing says whose an id is.
- **A grant** names an agent id (1 to 128 bytes, no control character) and both flags. Turning a grant off is the same call.
  A person holds grants for at most 100 agents (409 `too_many_agents`). The id is not checked against the registry: an agent
  that leaves the list keeps its row, which grants it nothing.
- **A store that cannot be reached** is 503 `memory_unavailable` with `Retry-After: 5`. Every answer is `no-store`.
- **Erasing the account** removes every note and every grant of that person, and nobody else's. A person who holds nothing
  else is still erased. A deployment without the section holds none to remove.

**A note is untrusted data.** It may have been written by an agent the person enabled, or by an injection into one. The
orchestrator only trims and bounds it, answers it as text, and never writes it to a log line, an error or a metric label. A
client shows it as text, never as markup or an instruction.

### Drafted for the owner

Where the contract was silent, M1 chose the following. These are drafts, not decisions: the owner reconciles them with the ADR.

| Choice | Value |
|---|---|
| Procedures `listMyMemories`, `createMyMemory`, `editMyMemory`, `deleteMyMemory`, `getMyMemorySettings`, `putMyMemorySettings` | the table above |
| The edit, `PATCH /api/me/memories/{memoryId}` | the contract's table had no edit; the slice's brief asks for one |
| Paging by `limit` and `offset`; `nextOffset` | the contract said "paged" |
| Codes `memory_disabled`, `memory_unavailable`, `too_many_agents`; `invalid`, `too_long`, `too_many` as the tools' codes | new on the route |
| Configuration section `memory` (no key) | a deployment switch beside each person's grants |
| `MAX_MEMORY_AGENTS` 100, agent id 128 bytes | bounds a grant row |
| The settings answer has `agents` as an object by agent id | as the vectors show |

`memory_switched` is not emitted in M1: it belongs with the tools (M2), and the vectors that name it are read by the tools' cases.

## Vectors

`docs/api/examples/memory/` holds the cases the Rust core and the web's mock server both pass:

| File | What it pins |
|---|---|
| [`examples/memory/tools.json`](examples/memory/tools.json) | The switch and the grants: **on → the save is stored at once**, off → `memory_off`; a missing grant → `no_grant`; a child caller → `not_main_caller`; the bounds of a note and of a read |
| [`examples/memory/isolation.json`](examples/memory/isolation.json) | Owner isolation: person B never reads, forgets or counts person A's notes, and an unknown id answers `forgotten: false` |
| [`examples/memory/settings.json`](examples/memory/settings.json) | The default of every grant (`false`), a round trip of the settings, and that a change is the `memory_switched` event |

## Limitations (what this is not)

- **Not a knowledge base.** 200 notes of 1 KiB each is the bound; anything larger is a file or a prompt.
- **Not shared.** A note is one person's. There is no team memory and no note an agent sees across people.
- **Not a thread artifact.** Memory does not travel with a thread, a fork or an export, and it is erased with the
  account.
- **Not context.** Nothing here is ever prepended to a message; an agent that wants a note must call `memory_read`.
- **Not approval-gated.** A person who does not want an agent to write does not enable it; they are not asked per note.
  Three things protect them: the switch, the visible step of every call, and their own page. Slice M1 gives the notes and
  grants; M2 gives the web page.
