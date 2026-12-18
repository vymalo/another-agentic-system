# Thread history pages

- **Status:** **built** (2026-10-09, [ADR 0059](../architecture/09-architecture-decisions.md) option C, after the full replay seeded off screen missed its gate). The three operations are in [`chat.cstack`](../../orchestrator/schema/chat.cstack)
  (`getThreadHistory`, `getSharedThreadHistory`, `getPublicSharedThreadHistory`) with the schemas the orchestrator's contract tests and the web's generated types follow. This page keeps the **rules**.
  The `carry` is served too (rule 9). It holds the readouts that cover the whole thread: token totals, kept files, the number of the turns before the page.
- **Defined by:** the orchestrator (`orchestrator/crates/agui-projection/src/history.rs` is the fold, `orchestrator/crates/surface-agui/src/history.rs` the routes). **Used by:** the web (the browser, the desktop and mobile apps).
- **Not an A2A extension.** It is a second, finite read of the AG-UI projection that [`agui.md`](agui/connect-binding/connect-binding.md#connect-binding) describes, for a client that
  wants the end of a long thread first, or the settled runs after a point it holds.

## Purpose

`connectThread` replays a thread from its first event. A history page is the same frames for **a few chains of settled runs**, in one JSON document,
with the small facts about everything before it that the screen needs at once. The stream stays the way to follow a thread.

## Routes

| Operation | Route | Who | Projection |
|---|---|---|---|
| `getThreadHistory` | `GET /agui/threads/{threadId}/history` | the owner (`thread.read`) | the viewer's, as `connectThread` |
| `getSharedThreadHistory` | `GET /agui/shared/{token}/history` | a signed-in reader of an `internal` or `public` link | the reader's, as `connectSharedThread` |
| `getPublicSharedThreadHistory` | `GET /agui/public/shared/{token}/history` | anybody, outside the identity layer, for a `public` link | the public one, as `connectPublicSharedThread` |

Authorisation and the 404 that is one answer for every way a thread or a link does not work are those of the connect routes
([`agui.md`](agui/connect-binding/connect-binding.md#connect-binding), [Reading a shared thread](agui/reading-a-shared-thread/reading-a-shared-thread.md#reading-a-shared-thread)).

The `href` of a kept file in a page, and in its `carry.files`, is the reference its reader reads the file by. The path is not served: a file is read with `readArtifact` or one of its two siblings ([ADR 0133](../architecture/09-architecture-decisions.md)). On `getThreadHistory` the reference is the owner's `/api/threads/{id}/artifacts/{sha256}`.
On the two shared routes it is the link's own (`/api/shared/{token}/artifacts/{sha256}`, `/api/public/shared/{token}/artifacts/{sha256}`), as on the connect streams. Nothing else of a frame depends on it.

## Chains, turns and what a page holds

- A **chain** is the events from one that **opens a run while none is open** to the first event after which **no run is open** (the thread is
  *settled*). A person's message that arrives while an agent works closes the open run and opens its own in the same event
  (`Projector`, `RunClose::Superseded`, [ADR 0036](../architecture/09-architecture-decisions.md)), so a chain of steered runs is one chain: no
  settled point lies between them, and a page never cuts inside it. Events that have no frame (`ui_catalog`, `thread_shared`) never open a run and
  belong to the chain before them.
- A **turn**, for `limit`, is a chain that starts with a person's message (the first chain counts as one whatever starts it). Chains between two turns
  (a title, a tool attached, a CI report that opened a run of its own) ride along with the turn before them and cost nothing of `limit`.
- A **page** is a whole number of **settled** chains, covering the events `[start, end]` with nothing missing: the events of a chain run to the event
  before the next chain's first, so the pages of a thread partition its log. **The chain that is still open is never in a page**; the stream says it,
  in full, from `end`. A page's first frame is a `RUN_STARTED`, and its last is the end of a run.

## Request

| Query | Meaning |
|---|---|
| `before` | An integer `seq`, normally the `start` of the page the caller holds: the answer is the turns that precede the chain that holds that event. Absent: the newest turns. A value beyond the log counts as absent; `0` or less is a 400. |
| `limit` | How many turns, `1` to `server.history.maxTurns` (100), default `ui.history.pageTurns` (20). The web grows it with each older page it asks for (20, 40, 80, up to `maxTurns`). |
| `since` | Instead of `limit`: go back at least to the chain that holds this `seq`, never beyond `maxTurns` or `maxPageBytes`. |
| `after` | A catch-up read: the settled chains from the one after the chain that holds this `seq`, to the newest settled point (at most `maxTurns` turns, `maxPageBytes`, counted from the first chain after it). With `after` the response carries `anchor` and no `carry`. `start` is `after + 1` when `after` was a settled point (a previous `end`), and larger when it was inside a chain: the gap is how a client sees that its copy is not what the log says. A value beyond the log counts as its end; nothing newer is an empty page. |

`limit`, `since` and `after` are exclusive (400 together); `before` goes with `limit` and `since` only. `Accept: application/json`. No cursor header: the
position is the query.

## Response

`200 application/json`, `Cache-Control: no-store` (and `X-Robots-Tag: noindex, nofollow` on the shared routes). The schema is `HistoryPage` in
[`chat.cstack`](../../orchestrator/schema/chat.cstack):

| Member | Meaning |
|---|---|
| `threadId` | the thread (not a capability on the shared routes) |
| `start` | the first event the page accounts for: a chain's first event (`end + 1` for an empty page) |
| `end` | the last event it accounts for, and a **settled point**: no run is open after it. Send it as `Last-Event-ID` to `connectThread` and nothing is missed or said twice |
| `head` | the thread's last `seq` when this was read; more than `end` while a chain is open or a message has just arrived |
| `earlier` | events exist before `start` |
| `projection` | the version of the projection that wrote these frames (see Versions) |
| `frames` | `[{id?, event}]`: the frames, with the same `id`s a connect stream writes (absent where the stream has none) |
| `anchor` | a catch-up only: `{seq, runId}` of the last run that had ended by event `after` (absent when none had) |
| `carry` | what the log before `start` contributes to the readouts that cover the whole thread: `turns`, `usage`, `files` (rule 9); present when `earlier` and the read is not a catch-up |

`frames` are the frames the projector writes for those events, with the same `id`s a connect stream writes. They are **not** the frames of every connect
stream (rule 2). Live text is never in a page: it is relayed, not stored ([ADR 0027](../architecture/09-architecture-decisions.md)).

## More of this page

These sections are on pages of their own:

- [Rules](history/rules.md)
- [The cost of a page](history/fold-cost.md)
- [Cut](history/rules-cut.md)
- [Self-containment and the cursor](history/rules-self-contained.md)
- [Versions and the anchor](history/rules-versions.md)
- [The carry](history/carry.md)
- [What counts as the agent's turn](history/carry-turns.md)
- [Using the carry](history/carry-use.md)
- [Errors](history/errors.md)
- [Configuration](history/configuration.md)
- [Capability and the public route](history/capability.md)
- [Tests the contract has](history/tests-the-contract-has.md)
- [Tests of the HTTP route and the web](history/tests-http-and-web.md)
