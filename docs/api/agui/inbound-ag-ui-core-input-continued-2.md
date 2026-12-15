# AG-UI binding: Inbound: AG-UI → core input (continued)

This page is part of [AG-UI binding](../agui.md).

## Inbound: AG-UI → core input (continued)

| `RunAgentInput` / request | Core effect |
|---|---|
| `a2uiAction` together with a new message, a `resume` or a cancel | 422 before the stream (one thing at a time) |
| `a2uiAction` that is not an action, or names neither a surface the thread has (never had, or deleted) nor a trusted card it asked for, or is sent for a new thread | 422 before the stream; nothing is written or sent |
| `a2uiAction` with a `name`, `surfaceId` or `sourceComponentId` over 256 bytes, or a `context` over 16 KiB | 413 before the stream |
| `resume` on a thread that is not blocked, or naming an unknown id | Entries ignored with a warning |
| Nothing new, no resume, `runId` already recorded | Attach: stream that run from its start (an idempotent retry) |
| Nothing new, no resume, a resent message the log holds with the same words, `runId` not recorded | Attach to **the run that message opened**, whatever `runId` the request carries (ADR 0082, decision 5): five sends of one message are one message, one run and one charge, and the person is shown the answer rather than a refusal. The run is the log's (`user_message.run_id`), not the request's. A resend with other words is the 422 above, not an attach |
| Nothing new, no resume, neither a recorded `runId` nor a message whose run the log knows | 422 (nothing to run) |
| A new message or answer under a `runId` the thread already used | 422: a run id is never reused |
| A run already open on the thread | 409 before the stream, **unless** the run carries one new user message and `forwardedProps["vymalo.send"]` (next row) |
| `forwardedProps["vymalo.send"]` (ADR 0036) on a run | How a message sent **while a run is open** is delivered: `"steer"` (Send) is `Input::UserMessage`, which the core logs `delivery: steer`; `"interrupt"` (Stop & send) is `Input::StopAndSend`. Served only for one new user message: an A2UI action, nothing new, a second new message or a reused `runId` are refused as always. Read on every run, so any other value (`"stop"`, a boolean, an object) is **400** whatever the thread is doing; `null` is no member. With no run open the member changes nothing, except that `"interrupt"` is `Input::StopAndSend` for a thread that exists (the core treats it as a plain message when nothing runs, ADR 0036 row 4). The response is a run of its own, [see below](#sending-while-an-agent-works) |
| Thread terminal (`idle`, `done`, `failed`, `cancelled`), one new user message | Served: `Input::UserMessage` starts the thread's next job ([ADR 0020](../../architecture/09-architecture-decisions.md)): `user_message`, `job_started`, a delegation. The run is an ordinary run from `RUN_STARTED` on |
| Thread terminal, an A2UI action | 409, "this card belongs to a finished request" |
| `protocolVersion` of another major | 400 before the stream; a newer 1.x is served with a warning |
| `tools`, `context` | Ignored with a warning (open question 18) |
| `state` | Ignored (producer-owned) |
| `parentRunId` | Recorded in metadata, no effect |
| Non-text content parts | Skipped with a warning; the run does not fail |
| Idempotency | The event the input writes carries the key `agui:<threadId>:msg:<messageId>` (`agui:<threadId>:run:<runId>` for an answer with no message id of its own); a retried POST, even a concurrent one, attaches instead of duplicating. There is no inbox table yet: the key is the log's per-thread `idempotency_key`. The key is the **message id**, so a retry that names a fresh `runId` is the same input (ADR 0082) — provided it repeats the same words, which the id is bound to: the log's `user_message` records the run it opened and the text it carried, and the retry attaches to that run. Other words under a known id are 422 `message_id_reused` |
| Cancel | `POST /api/threads/{id}/cancel`; the outcome arrives as `RUN_FINISHED{outcome:{type:"cancelled"}}` |

## Sending while an agent works

*Built 2026-10-02 (plan 11, PR-12, [ADR 0036](../../architecture/09-architecture-decisions.md)).* A person can write
while the agent works. The consumer posts the message as a run like any other and says how it is delivered in
`forwardedProps["vymalo.send"]`: `"steer"` (Send) or `"interrupt"` (Stop & send). The core logs the message at once with
`delivery: steer` or `delivery: interrupt` (it decides; the consumer only asks), and the projection treats **every**
`user_message` that arrives inside an open run alike (the MCP surface's too): the open run ends and the message opens its own.

```mermaid
sequenceDiagram
  accTitle: Interaction: sending while an agent works
  autonumber
  participant P as Person (web)
  participant S as Run route
  participant L as Event log
  participant V as Projection
  Note over P,V: run-1 is open: the agent works
  P->>S: POST run-2, one new message, vymalo.send = steer | interrupt
  S->>L: user_message with runId run-2 and its delivery, and for interrupt a cancel request
  L-->>V: the event
  V-->>P: response of run-1 ends: SUBAGENT_FINISHED suspended, STATE_SNAPSHOT, RUN_FINISHED success
  V-->>P: response of run-2 starts: RUN_STARTED run-2, STATE_SNAPSHOT, no echo of the message
  Note over P,V: the agent goes on and its next event re-opens the same invocation in run-2
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: sending while an agent works
  [*] --> RunOpen: RUN_STARTED run-1
  RunOpen --> RunOpen: agent events
  RunOpen --> NextRun: a user_message arrives, run-1 is finished and the invocation suspended
  NextRun --> RunOpen: RUN_STARTED with the runId of the message, the next agent event re-opens the invocation
  RunOpen --> [*]: thread_state done or failed or cancelled or blocked
  note right of NextRun
    The thread's state does not move:
    still working (or queued, for a message
    that abandons a verification)
  end note
```

What each side reads:

- **The response to the POST that carried the message** is the run the message opened: it starts at `RUN_STARTED` under the
  request's `runId` (it never contains the run that ended, which would end it at once), does not repeat the message the
  consumer holds, and ends with the job that run was opened in. **The response of the run that was open** ends at the message:
  `SUBAGENT_FINISHED` (suspended, no ids) → `STATE_SNAPSHOT` → `RUN_FINISHED{outcome:{type:"success"}}`. `success` says the
  *run* is over, not the thread: the snapshot before it says `working` (or `queued`). A client that reads `thread.state`, as the
  web does, is not misled.
- **`steer`**: what the message does depends on the agent ([ADR 0036](../../architecture/09-architecture-decisions.md), [`steer-v1.md`](../steer-v1.md)).
  An agent whose card lists `steer/v1` (`custom` of the capabilities document says so) has the message **read by its running task**:
  the job is one job, the task says what it read as an agent message of the same invocation, and the second run ends with that job
  (`thread_state{done}`), once. Golden: `steer`. Any other agent gets it **after the turn**: the second run ends with the first job,
  and the message starts job 2 in a producer-initiated run (`run-<seq>` of its `job_started`, as for any redelivered message, ADR 0020);
  so does a message the agent refused (a task that ended as it was sent). The log's order is the truth, and the projection is the same
  either way: it shows what the log holds.
- **`interrupt`**: the running task is cancelled and the message starts job 2 once it has ended, **in the run of the message**:
  the cancelled task's invocation re-opens, says `canceled` (`SUBAGENT_FINISHED{result:{status:"canceled"}}`), the `vymalo.job`
  activity and a `STATE_SNAPSHOT{queued, jobNumber: 2}` mark the boundary, and the next job's invocation follows. The abandoned
  job is never judged: no `thread_state`, no verification (the projection does not start one at its `completed`), so a viewer
  never reads `done` or `cancelled` for it. A task that asks while it is being stopped is logged and nobody waits for the
  answer: no interrupt, and its invocation is closed by the task's end or by the job boundary. A stop the agent refused for good
  goes back to being judged (the core logs an `error` of the orchestrator's, which ends the projection's "stopping"). Golden:
  `stop-and-send`.
- **A signed message and a stop** ([ADR 0087](../../architecture/09-architecture-decisions.md),
  amended 2026-11-28). A signature covers one message, so it is never joined to another. While a stop holds a message, a
  further message of either kind (`steer` or `interrupt`) is refused with **409** `code: stop_pending` before the stream,
  and nothing is written, when the held message or the new one is signed. The consumer sends it again, signed anew if it
  must be, once the held message is no longer waiting. Two unsigned messages are joined as before. A retry of the
  request that is held is not refused: it attaches, as any retry does.
- **A message while the work is verified** (`verifying`) is not a steer (nothing runs; the core logs no `delivery`): it still ends
  the run and opens its own, and abandons the verification as before.
- **Message metadata.** `TEXT_MESSAGE_START.metadata["vymalo.delivery"]` is `"steer"` or `"interrupt"` on a user message the core
  logged with that `delivery`; absent otherwise and in every log written before the field. A message that also mentions agents
  ([ADR 0026](../../architecture/09-architecture-decisions.md): `vymalo.mentions` and `vymalo.send` ride the same run)
  has both members beside `vymalo.actor`, each only when the log has it.
- **Reconnecting.** Nothing is new for a connect stream: it is a fold of the log. A cursor at the message gets a preamble for the
  run the message opened (no suspended invocation to name, so `RUN_STARTED` and `STATE_SNAPSHOT`), a cursor before it the old run's
  preamble, then the old run's end and the new run, exactly the frames an uninterrupted stream wrote. A retried POST of the message
  (same message id) attaches to the run it opened.
- **Server support.** There is no capability to read: the member is part of this surface from the build that has this section on,
  and an older orchestrator answers the 409 it always did.

Goldens: [`steer`, `stop-and-send`](../examples/README.md) (the viewer's stream) and `run-steer`, `run-stop-and-send` (the two
responses, in order).

## An agent that is asleep

An agent whose deployment scales to zero while it is idle is **woken** by the platform (a held request or a `503` with
`Retry-After`, the platform's plan for sleep when idle, [plat#83](https://github.com/vymalo/another-agentic-platform/pull/83);
[ADR 0096](../../architecture/09-architecture-decisions.md)). The
**stream is unaffected**: it is a projection of the log, so a client's connection stays open and simply has no new events
while the agent is at zero. What a client sees is what a **dispatch** is doing.

- **The state.** While a send is being retried against a sleeping agent the thread reads **`waking`** — a `RunAgentState` a
  client already renders, so nothing new is required of it.
- **The event.** One custom event, `vymalo.waking`, with `{ thread, since, attempt, wakeTimeoutSecs }`, so a client can say
  *why* it is waiting rather than showing a generic spinner.
- **The bound.** `agents.sleep.wakeTimeoutSecs` in `GET /api/config` ([config.md](../config.md)); absent means this deployment
  does not wake agents and a client renders the ordinary `queued` state. Nothing here is required for a client to work.
- **The failure.** Past the bound the thread goes **`failed`** with a message a person can read — *"the agent did not wake
  within N seconds"* — never a silent hang and never a raw `503`. A **suspended** agent is refused by name, because a
  person suspended it and a retry will not help ([ADR 0096](../../architecture/09-architecture-decisions.md), decision 6).
