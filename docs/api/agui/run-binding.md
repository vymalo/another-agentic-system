# AG-UI binding: Run binding

This page is part of [AG-UI binding](../agui.md).

## Run binding

`POST /agui/agents/{agentId}` with `Content-Type: application/json`, `Accept: text/event-stream`
and a `RunAgentInput`. The response is `200 text/event-stream`, one JSON event per `data:` line,
from `RUN_STARTED` of the requested run to its terminal event, then EOF, as the
[HTTP + SSE binding](https://docs.ag-ui.com/spec/1.0/basic/transports/http-sse.md) says. It is the
requester-audience projection starting at the run's first log event. Frames also carry `id: <seq>`,
which standard consumers ignore. Closing the response never cancels the run.

**Where the response starts.** At the first log event the request's input caused (a `resume`
that cancels writes none: the response then starts at the next event, the cancellation); if a run
is open by then (an event opened one between the read and the write), the run's opening frames
come first (`RUN_STARTED`, the open `SUBAGENT_STARTED`, a `STATE_SNAPSHOT`), so the response always
starts with `RUN_STARTED`. **A run that creates its thread as a fork** (`vymalo.fork`) starts at its own `RUN_STARTED` too, after the
copied events, which are folded and not written. **An attach** (nothing new, the `runId` is recorded) starts at that
run's `RUN_STARTED`, wherever it is in the log, and follows it to its terminal event, live if it
is still open; a run that is finished is replayed and the response ends. The response ends after
the first terminal event (`RUN_FINISHED` or `RUN_ERROR`), or early, without one, when the process
is shutting down: a truncated run, which the client attaches to again with the same `runId`.

**The request** is `Content-Type: application/json`. A body that needs no CORS preflight is
refused. The body is read up to 8 MiB.

`Accept` must say nothing, or admit `text/event-stream` or `application/cbor-seq` ([Compact
answers](connect-binding.md#compact-answers)). `runId` and the message ids go in the log and must be at most 256
bytes. The route drops members the schema does not declare and logs a warning. A member of the wrong
type is a 400.

**A CBOR request.** The edge unwraps a signed stream and forwards its data with the content type the
stream names. For a client of ours that is `application/cbor`, with no `Content-Length`. The route
reads that body up to the same 8 MiB. The resource API converts it to the JSON value the route
reads ([ADR 0102](../../architecture/09-architecture-decisions.md)), so the same
run in either encoding is the same run. The rest of the API reads 1 MiB.

**Refusals before the stream.** Each is an RFC 9457 `application/problem+json` response; nothing
was streamed and nothing was written.

| Status | When |
|---|---|
| 400 | The body is not JSON or not a `RunAgentInput`; a `vymalo.mentions` that is not an array of at most 16 references of the shape above (ADR 0026); `threadId` is not a UUID, or is a version 8 UUID for a thread that does not exist yet; `protocolVersion` names another major; an id is longer than 256 bytes; an unknown release, or an agent without releases asked for one (ADR 0008); a `vymalo.gate` that is malformed, removes a required source, asks for attempts outside `1..=cap`, or needs what this build does not honour yet (ADR 0018); a `vymalo.uiCatalog` that breaks a rule of [The UI catalog](locale.md#the-ui-catalog) (the reason is in `detail`); a `vymalo.tools` that is not an array of server ids, or holds an id that is not one (ADR 0024); a `vymalo.send` that is not `"steer"` or `"interrupt"` (ADR 0036); a `vymalo.fork` that is not exactly `{from: <thread UUID>, after: <integer>}`, or that comes with `vymalo.gate` or `vymalo.tools` (ADR 0042) |
| 401 | No edge identity |
| 403 | The caller's roles lack `thread.write`, or do not name the agent for `agent.invoke` (`code: forbidden`); their roles grant nothing (`code: no_access`); the caller's token was issued to one of `auth.signingClients`, or names no client at all (fail closed), and the run's new user message — for an answer, its `resume` entry — carries no `Prompt-User-Signature` header, one that is not a `COSE_Sign1` of the envelope's profile, or one whose `p` is not the hash of the request: `code: prompt_signature_invalid`, `reason: invalid`, nothing written and no agent asked (ADR 0087; the header is the only carrier). An attach, a cancel and an A2UI action are never refused for it |
| 404 | The `agentId` is not listed (not in the deployment's own list, and the agent registry answered without it); the thread belongs to someone else and the caller may not read it (indistinguishable from one that does not exist, including a `threadId` the caller minted that collides with another owner's); with `vymalo.fork`, the thread to fork (`from`) is not the caller's or does not exist |
| 406 | `Accept` admits neither `text/event-stream` nor `application/cbor-seq` (the protobuf framing is not offered) |
| 409 | `code: stop_pending`: a stop holds a message, and it or this one carries a prompt signature (ADR 0087): send it again once the held message is no longer waiting. With `vymalo.fork`: the turn to copy is still going on (`code: turn_open`), or the thread exists and is not the fork this request made. The thread targets another agent; a run is open on it and the run is not a message that says `vymalo.send` (the `detail` says what would be served); the run carries an A2UI action and the thread is finished (`done`, `failed`, `cancelled`; a **message** on a finished thread is served, it starts the next job; a stop has nothing to stop there: 422); the run continues a thread and asks for a `vymalo.gate` different from the thread's (a thread's gate is fixed when it is created; this includes the loser of a race to create it) |
| 413 | The body is larger than 8 MiB; an A2UI action is larger than the limits allow (`name`, `surfaceId`, `sourceComponentId` at most 256 bytes, `context` at most 16 KiB); a `vymalo.uiCatalog` whose `catalog` is larger than 64 KiB |
| 415 | `Content-Type` is neither `application/json` nor `application/cbor` |
| 422 | A `vymalo.fork` whose `after` is not an event of the parent; a `vymalo.mentions` reference that does not hold against the text, the registry or the caller's roles (see its row above); nothing to run (no new message, no answer, and a `runId` the thread does not hold — a resent message the log holds attaches to the run it opened, whatever `runId` it carries, ADR 0082); a message id the log holds sent with other words (`code: message_id_reused`: an id is bound to its text, so an edited message needs a new id); more than one new message; a new message that is not from the user; a message without text; a `resume` payload with no `text`; a `resume` answer together with a new message; a reused `runId`; an A2UI action that is malformed, names a surface the thread does not have, names one whose operations are not `"1.0"`, or comes with a message, an answer or a cancel; a `vymalo.tools` that names a server the deployment does not offer for the agent, or more than 16 (ADR 0024) |
| 429 | `code: over_limit`: the caller reached a `messages` rule of the `limits` section (`messages_per_minute`, `messages_per_hour`, `messages_per_day`) or another limit named in [the limits](../limits.md); `limit` names it, `inUse` and `max` give the usage and the value, and `Retry-After` says when the oldest message of the window leaves it. Nothing was written and no agent was asked ([ADR 0081](../../architecture/09-architecture-decisions.md)) |
| 502 / 503 | The agent's card cannot be read to validate a release; the store is unavailable or the thread is contended (`Retry-After`); the agent registry cannot say whether the `agentId` exists, or whether a mentioned agent does (503, "the agent registry is unreachable", `Retry-After`: never a 404 or a 422 while the registry is down, ADR 0022) |
