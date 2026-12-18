# A2A extension: thread tools (v1): The child task

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## `ask_agent` (continued)

### The child task

- **Ledger.** The job keeps `asks`, one entry per ask: its number, the agent, who asked (`main` or `ask:<m>`), its depth, its
  context `<thread>-ask-<agent>`, its A2A task id once it has one, its state, and the call key. It is reset when the next job
  starts. What the asked agent said lives in events, not in the ledger.
- **Events.** `ask_started {ask, agent, by, depth, text (at most 16 KiB, untrusted), stepId: "ask-<n>", parentStepId?}`,
  attributed to the asking agent; `ask_finished {ask, state, text?, question?, artifacts?, error?}`, attributed to the
  asked agent (the system for `timed_out`, a cancel or a delivery failure). Their schemas are in
  [`chat.cstack`](../../../orchestrator/schema/chat.cstack). *As built:* **what the asked agent says and does is not copied into the thread**. Its
  messages, steps and artifacts are read by the dispatcher for its answer and nowhere else (no `AskUpdate`). What it does
  **through this endpoint** is seen, because the orchestrator sees each call. A relayed tool call of an asked agent is an `agent_step` under `ask-<n>`. Its path is `["ask-<n>"]` and its id is `tool-<callId>`. It is attributed to the asked agent, whatever `parentStepId` it names. It ends with its ask ("this task is over", no step).
- **The asked agent's token** has `caller = ask:<n>` and a `depth`. It gets the attached servers allowed for **it**, and
  `ask_agent` only while its depth is below the limit; it gets **no** `get_ui_catalog`, no `turn_output` (only the addressed
  agent announces the turn's answer) and no mentions metadata. It is never left out: an ask to an agent whose card lists
  `thread-tools/v1` is sent with its token or not at all (no issuer, or a token that cannot be minted: the ask fails with
  `state: failed` and the reason as `error`, `NotSent`, no task; [The message](the-message.md#the-message), *2026-10-17*). Its message also
  carries [`person`](the-message.md#the-person-member), what the person said in the thread, oldest first and bounded (*2026-10-17*).
- **Continuation.** Asking again is a new ask (a new number). An ask to an agent whose last ask in this job ended `input_required` or `auth_required` continues that
  task, **unless that ask ended with `form`**: a form is the person's to answer, so the task is not continued and the agent is
  not asked again in this job (the ledger's `form` on the ask, `ask_finished.form`, the refusal above). The other asks of that agent that still run when the form ends end `canceled` with it (and the asks they asked), with an
  `error` that says why; the dispatcher cancels their tasks and the task the form parked, once the ask is recorded. A question in words, with no interface, is the asking agent's to answer as
  before. **The ask is sent a forms catalog derived from the job's** (*2026-10-17, third note of ADR 0026*: the `Choices` of
  the thread's current catalog alone, under `<catalog id>/forms`, with the thread's version and a digest of its own,
  [`ui-catalog-v1.md`](../ui-catalog-v1/4-in-the-log/the-forms-catalog-of-an-ask.md#the-forms-catalog-of-an-ask); derived at every send, never recorded; only to an agent
  whose card lists `ui-catalog/v1`, and inline only to one that accepts inline catalogs, any other getting a reference it cannot
  resolve; none when the thread has no catalog or its catalog has no `Choices`), so an asked agent that asks the person
  something **with choices** (adam-coder's consent is one) draws a form and the ask ends with `form`, and can draw nothing
  else. *The cost, accepted by the owner:* every question
  with choices ends the ask, even one the asking model could have answered; the model tells the person to talk to that agent
  directly. A claim that **re-attaches** to the task after a crash or a broken stream cannot know what it drew before, so it takes
  any `input_required` or `auth_required` end for a form (it reads no history), a question in words included, and the agent is
  refused for the rest of the job. **Known gap, narrowed,
  not fixed here:** a question in words (no `choices`), an asked agent that ignores the catalog or does not accept inline catalogs, and a thread with no catalog
  or whose catalog has no `Choices` still end `input_required` with no interface and can have their question, a consent included, answered by the asking model.
  Such an agent's consent is protected only once the agent refuses to park on it in a run another agent started (adam-coder does
  since adam-rs #115, `8847c28`, in the pin since 2026-10-17: its consent tools ask nobody there and no words are a consent; defence in
  depth), which needs the token: since 2026-10-17 an ask to a card that lists `thread-tools/v1` never goes out without it (above). *Decided 2026-10-17 on the owner's choices "end the ask" and "send asks the catalog"; the
  alternative, showing the form to the person, is not built
  ([ADR 0026](../../architecture/09-architecture-decisions.md)).*
  The orchestrator does not read the words of a message for an agent's convention of what a form answer looks like: that an
  agent takes no such answer from a text part is that agent's duty. Otherwise it is a new task in the same context with `referenceTaskIds` naming the earlier ask tasks to that agent in
  this job ([ADR 0021](../../architecture/09-architecture-decisions.md)).
- **The gate never sees an asked agent.** Its `branch`, `checks` and pushed commits do not reach the job's gate
  ([ADR 0018](../../architecture/09-architecture-decisions.md)): the addressed agent's work is what is verified. An
  asked agent's surface is read and dropped, never applied or drawn (the person does not see it): that it drew one is what ends
  the ask as a form when its task then waits.
- **Nesting.** The ask is a **subagent** step `ask-<n>` under the step of the agent that asked (`parentStepId` when given,
  prefixed with the task id as the agent's step ids are; the `ask-<m>` of the asker, for an asked agent), and its own steps
  nest under it ([ADR 0025](../../architecture/09-architecture-decisions.md)). In AG-UI it is a
  `SUBAGENT_STARTED` named after the asked agent, `sub-ask-<n>`, whose `parentSubagentRunId` is the asker's invocation (the
  sub-agent step the call named while it is open, or `sub-ask-<m>`), with a `vymalo.ask` activity: the rows are in
  [`agui.md`](../agui/asked-agents-as-subagents/asked-agents-as-subagents.md#asked-agents-as-subagents).
- **Waiting.** After the ask is recorded (or found, for a duplicate), the call follows the thread's events until
  `ask_finished` for this ask. With a `progressToken` it sends a progress notification for each step of the ask, and a
  heartbeat every 30 seconds in any case; the HTTP wait is bounded by the ask's deadline plus 30 seconds. *As built:* a
  notification says `<agent>: <step label>` for a step under the ask and `asking <agent>` for an ask the asked agent made,
  and the heartbeat `waiting for <agent>` (the interval is the provider's `with_heartbeat`, 30 s in the binary); a call that
  outlives the bound, because the timer that ends the ask is the inbox worker's and it is not running, says "ask <n> is
  still running after <s> s; call again with the same callId to wait for it" (an `isError` text, the ask goes on); one
  that finds the orchestrator shutting down says to call again. A repeat of a call starts reading the log from its start
  (the ask may have ended long ago); a new ask, from just before its own event.
- **Ending.** At the deadline a running ask ends `timed_out` and the asked agent's task is cancelled. **The person's Cancel and
  a Stop & send** ([ADR 0036](../../architecture/09-architecture-decisions.md)) cancel every running ask, which ends
  `canceled` ("the person stopped the job"); the addressed agent's task reaching a terminal state does the same ("the asking
  task ended"). An update from an asked agent after its `ask_finished` is dropped like any late input.

```mermaid
sequenceDiagram
  accTitle: Interaction: the child task
  accDescr: A sequence diagram, between Addressed agent, Thread tools endpoint (asks provider), Core and event log, Dispatcher (ask row), Asked agent.
  autonumber
  participant A as Addressed agent
  participant E as Thread tools endpoint (asks provider)
  participant C as Core and event log
  participant D as Dispatcher (ask row)
  participant B as Asked agent

  A->>E: tools/call ask_agent {agent, message}, _meta {callId, parentStepId}
  E->>E: checks: mentioned, depth, limits, may invoke, call key
  E->>C: Input::Ask: ask_started {ask 1, by main, depth 1}, an outbox row of kind ask
  Note over E,A: the call waits and sends progress and a heartbeat
  D->>B: new task in context <thread>-ask-<agent>, token caller ask:1
  B->>E: tools/call of a relayed tool (token ask:1): a step under ask-1
  E->>C: agent_step events (path ask-1)
  B-->>D: completed, "Pictures: ..."
  D->>C: ask_finished {ask 1, completed, text}
  E-->>A: result {ask 1, state completed, text, artifacts}
  A->>E: the same callId again (a retry)
  E-->>A: the recorded result at once, no second ask
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: the child task
  [*] --> Running: ask_started (the checks passed)
  Running --> Running: the asked agent works: its tool calls are steps under ask-n, progress to the call
  Running --> Finished: the asked agent's task completed, failed, was rejected or asked
  Running --> Finished: the deadline passed: timed_out, the task is cancelled
  Running --> Finished: the person stopped the job, or the asking task ended: canceled
  Running --> Finished: the delegation could not be delivered: failed
  Finished --> [*]: ask_finished, written once
```

## Security notes

- A token is a **capability for one thread** until it expires: whoever holds it can call that thread's tools. With the
  relay and `ask_agent` that is more than reading a catalog (a relayed call uses the server's credentials; an ask runs
  another agent), which is why the token is scoped to one thread and one caller, and why it never leaves the A2A
  message, the agent and the calls it makes.
- The key is deployment configuration, like the webhook secrets: anyone with it can mint a token for any thread. Keep
  it out of images, logs and `Debug` output; rotate it as above.
- What a tool returns goes back into an agent's model: a relayed result or an asked agent's answer is untrusted text
  there, as any tool result is (prompt injection). The orchestrator does not interpret it.
- **The relay is an outbound surface.** The servers come only from the deployment's configuration, never from a person or
  an agent; a response is cut at 256 KiB; a credential is never logged or stored (the relay's tests search every table of the database, the event log, the export and
  the frames for the bearer); a server's result and an asked agent's answer are untrusted text in the agent's model.
- **An ask runs another agent** on the person's behalf, so each ask is checked against what the person may invoke
  (`agent.invoke`) when it is made, not only when the agent was mentioned, and an asked agent never reaches the gate.
- The endpoint has no browser use, so it needs no cookie and no CORS; it must not be routed from the public edge.

## Verified and unverified (2026-10-01)

*Verified 2026-10-01:*

- HS256 needs a key "of the same size as the hash output (for instance, 256 bits for HS256) or larger", hence 32 bytes
  (RFC 7518 section 3.2, <https://www.rfc-editor.org/rfc/rfc7518.html#section-3.2>).
- A bearer token that is "expired, revoked, malformed, or invalid for other reasons" is answered with 401 and the
  error `invalid_token`, and a request that "lacks any authentication information" gets no error code (RFC 6750
  section 3.1, <https://www.rfc-editor.org/rfc/rfc6750.html#section-3.1>).
- `jti` "provides a unique identifier for the JWT" (RFC 7519 section 4.1.7); a message id, one token per message, serves.
- MCP streamable HTTP: a server "MAY assign a session ID", so a stateless server is allowed; servers "MUST validate
  the Origin header" on all incoming connections (MCP specification 2025-11-25, transports,
  <https://modelcontextprotocol.io/specification/2025-11-25/basic/transports>). The Host check named in
  `THREAD_TOOLS_ALLOWED_HOSTS` is the orchestrator's reading of that rule for agent-to-server calls (the library's
  own `Origin` check is on, with no origin allowed: see below).
- MCP tools: `structuredContent` should be accompanied by the same JSON as text; an unknown tool is a protocol error
  (`-32602`); a tool's own failure is a result with `isError: true` (MCP specification 2025-11-25, tools,
  <https://modelcontextprotocol.io/specification/2025-11-25/server/tools>).

*Verified 2026-10-01, by this repository's tests* (`crates/surface-thread-tools/tests/`, rmcp 3.5.0): the MCP server
library serves a stateless service on the exact parametrised path `/thread-tools/{threadId}/mcp` (it ignores the path
it is called at; the guard reads the thread from it); its Host check refuses a host that is not listed with `403`; with
the list of allowed origins empty, a request that carries an `Origin` header is refused with `403` (so the library's
check does cover `Origin`, as configured here); a request with no `Authorization` header, a bad token and a good token
for another thread are the two `401` answers above, through the library's own middleware order (the guard runs first).
