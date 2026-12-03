# AG-UI binding: Connect binding

This page is part of [AG-UI binding](../agui.md).

## Connect binding

Our extension, a custom transport in the sense of the
[transports page](https://docs.ag-ui.com/spec/1.0/basic/transports/index.md): it keeps the event
model, the patterns and the processing rules, and frames JSON exactly as the SSE binding does. The
sequence and state diagrams are in [ADR 0012](../../architecture/09-architecture-decisions.md).

**Request.** `GET /agui/threads/{threadId}/connect`, `Accept: text/event-stream` (or none, `*/*`,
`text/*`).

| Input | Meaning |
|---|---|
| `Last-Event-ID` header | Resume after this seq: the `id:` of the last frame the client holds. Absent or empty: replay the whole thread. |
| `?mode=run` | Close after the active run's terminal event, or right after the replay when no run is open. Default: follow across runs until the deployment's lifetime ends the stream (ADR 0082). Any other value of `mode` is a 400. |

**Errors before the stream.** Each is an RFC 9457 problem and nothing was streamed.

| Status | When |
|---|---|
| 400 | `Last-Event-ID` is not a non-negative integer; `mode` is not `run` |
| 401 | No edge identity |
| 403 | The caller's roles lack `thread.read` (`code: forbidden`), or grant nothing (`code: no_access`) |
| 404 | The thread does not exist for the caller: it is missing, its id is not a UUID, or it is someone else's (whatever the caller's roles, [ADR 0039](../../architecture/09-architecture-decisions.md)). One answer for all three; nothing in it names the thread or its owner. |
| 406 | `Accept` excludes `text/event-stream` |
| 503 | The store is unavailable (`Retry-After`) |

A cursor beyond the thread's last seq (stale or forged) counts as the last seq: the client waits
for new events.

**Response.** `200 text/event-stream`:

1. **Replay.** The viewer-audience projection of every event after the cursor, as a sequence of
   runs. With a cursor inside an open run, it starts with a **preamble**: that run's
   `RUN_STARTED` (same `runId`), `SUBAGENT_STARTED` for the open invocation (and for the open
   sub-agent steps, parents first: [Nested steps](the-agent-s-checks-artifact.md#nested-steps)) and a `STATE_SNAPSHOT`, and, for a cursor that is not a resume point, the text message that was open,
   opened again with what it had said. None of the preamble frames has an `id:`. When the thread is
   idle at the cursor there is no preamble, and the stream begins with the `RUN_STARTED` of the
   next run. Every stream thus begins with `RUN_STARTED`, as the spec requires.
2. **Tail.** New log events, projected the same way, across runs, until the stream ends (see the
   next item) or the client closes, or, with `mode=run`, the active run closes. Between runs the
   stream is idle, not closed. It also carries runs nobody asked for (an event the orchestrator
   wrote itself).
3. **Keepalive.** A comment line (`: keepalive`) at least every 15 s.
4. **Lifetime.** The stream ends after the deployment's lifetime (60 s by default, ADR 0082),
   always, whatever credential it was opened with: the budget is the shortest of the token's
   expiry plus its leeway, an hour, and the lifetime. A credential that never expires — a proxy
   header, a static token — used to leave the stream unbounded; it is bounded by the lifetime like
   any other. **Ending is not losing:** nothing leaves the log, the response simply closes, and the
   client reopens it with the last `id:` it saw (the cursor above) and is shown every later event
   once. The reopen is the ordinary path, not an error path: a proxy, a phone radio or a NAT table
   drops a quiet connection long before an hour, and the client cannot tell, so a stream that ends
   on its own terms and says where it stopped is what lets the client tell a quiet stream from a
   dead one (the keepalive does the same for a stream that is open).

`?mode=run` ends the stream at the first point at which the thread's log, as it stood when the
client connected, has been replayed and no run is open: right after the replay of an idle thread
(a thread with no events after the cursor gets an empty stream), and at the terminal event of the
open run otherwise.

**Resume points.** `id: <seq>` is written only on the last frame of a log event (or, alone, where the log ends: below) and only when no
text message of the log is open, so resuming never splits a message ([live text](the-agent-s-words.md#live-text) is not in the log
and never has an `id:`, nor holds one back). Reconnecting with that id yields exactly
the remaining frames (property tests in `orch-agui-projection`; the replica-kill test in `orch-e2e`).
A client that lost frames after its last `id:` gets them again in the replay: it dedupes by seq, or
discards what it read after its last `id:`.

**Where the log ends.** A resume point is on a frame, and some events have none (`ui_catalog`, `thread_shared`, `thread_unshared`,
and what a reader's projection makes inert), so a thread whose log ends in them has a `lastSeq` that no frame's `id:` names, and a
client that waits for its last `id:` to reach `lastSeq` would wait for ever. So once the replay has reached the head (the thread's
last event when the client connected) and the last `id:` written is below it, and after any later event that has no frame, the
stream writes **the `seq` of the last event it has read as an `id:` with no `data:`**:

```text
id: 6

```

The WHATWG parsing rules dispatch no event for a block with no data (it only sets the last event ID), and the reference client's
`parseSSEStream` reads none, so a client that does not know of it reads the stream as before; `tools/agui-conformance` feeds every golden
through the reference client with such blocks after every frame that has an `id:` and requires the same result. It is a valid `Last-Event-ID` (the same fold as at a frame's
`id:`), it is written after the frames of the event it names, **never while a text message of the log is open** (as no frame has an
`id:` then), once per head (not again to a client that holds the head, whose cursor is the head), and in a `?mode=run` stream before it
ends. It is not an AG-UI event, and is the same on the owner's stream and on the two shared ones
(`orch_agui_projection::Connect::head_marker`). On a shared stream the one that ends the replay is the `lastSeq` the reader's `GET` gave
them; the ones after it are not coalesced, so a reader sees **that** an event they have no frame for was appended, and when (its count and
timing, never its kind or content).

**How a request is served.** Nothing about a connection lives in the process. The replica reads the
thread's events from the first (`App::event_stream`: a log read, then wakeups, with a poll under
them) and folds all of them into the projector; the events up to the cursor are folded and not
written, which is what makes the preamble the same on every replica. So a client whose replica
dies reconnects to any other with its last `id:`, and a hundred viewers of one thread are a hundred
independent folds of the same log. Cost: a connect reads the thread's log from the start, even for
a cursor at its end. When the process shuts down and the stream has caught up, it ends without a
terminal event: a truncated stream, which the client resumes with its cursor. **Closing a connect
stream never cancels a run.**

> **History pages (2026-10-09, [ADR 0059](../../architecture/09-architecture-decisions.md)):** a finite `history` read of this projection over settled chains, from the newest turn back (`getThreadHistory` and its two shared variants). Its pages tile a *replay* over a fixed thread meta, not every stream: a live stream's frames are rewritten by the live overlay. The `end` of a page is a settled `Last-Event-ID`: a connect from it says the rest. Contract and rules: [`history.md`](../history.md).

```mermaid
sequenceDiagram
  accTitle: Interaction: connect binding
  participant C as Client
  participant A as Replica A
  participant B as Replica B
  participant L as Postgres event log
  C->>A: GET connect (no cursor)
  A->>L: thread (404 before any byte), events from 1
  A-->>C: replay, then live: frames, id: seq on resume points
  Note over A: replica A dies, the connection breaks
  C->>B: GET connect, Last-Event-ID: c
  B->>L: thread, events from 1: fold up to c without writing
  B-->>C: preamble (RUN_STARTED, SUBAGENT_STARTED, STATE_SNAPSHOT)
  B-->>C: frames of the events after c, live from there
  Note over B,C: the log ends in events with no frame (a share, a catalog):<br/>an id: with no data: says the last seq read
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: connect binding
  [*] --> Folding: connect (cursor c, 0 = none)
  Folding --> Writing: the event at c is folded (preamble if a run is open)
  Writing --> Writing: next event, frames with id seq
  Writing --> Writing: caught up, or a later event, with no frame: an id alone, the seq read (no text message open)
  Writing --> Over: mode=run, replay done, no run open
  Writing --> Expired: the lifetime, the token's expiry plus its leeway, or an hour (ADR 0082)
  Expired --> Folding: reopen with the last id, once and exactly
  Writing --> Truncated: the process shuts down, or the connection is lost
  Truncated --> Folding: reconnect with the last id
  Over --> [*]
```

## Compact answers

For a client that wants a smaller, faster-to-read stream, every route that streams AG-UI events also answers
`application/cbor-seq` ([ADR 0118](../../architecture/09-architecture-decisions.md)).
SSE stays the default: only a client that sends `Accept: application/cbor-seq` and ranks it above
`text/event-stream` gets it. A tie, `*/*`, `text/*` and no `Accept` give SSE. The events, their order, the
ids, the lifetime and `Last-Event-ID` are the same.

The response is `application/cbor-seq` ([RFC 8742](https://www.rfc-editor.org/rfc/rfc8742.html), no
parameter) with `Another-Stream: agui/1`. Each item is a CBOR array with definite lengths:

| Item | Shape | Same as SSE |
|---|---|---|
| frame | `[1, id, event]` | the `data:` line (the event as a map) and the `id:` line; `id` is `null` when the frame is not a resume point |
| head | `[2, seq]` | an `id:` with no `data:`: where the log ends (see [Connect binding](#connect-binding)) |
| keep-alive | `[6]` | the `: keepalive` comment |

A reader skips an array whose first member it does not know, and an event whose `type` it does not know.
`orch_agui_proto::compact` is the encoder and the incremental decoder; `docs/api/examples/agui-cbor/` holds each
golden of `docs/api/examples/agui/` in this format, generated by a test.
