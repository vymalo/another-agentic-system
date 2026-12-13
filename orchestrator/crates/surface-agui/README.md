# orch-surface-agui

The AG-UI interaction surface. `POST /agui/agents/{agentId}` takes an AG-UI 1.0 `RunAgentInput` and
answers a stream of AG-UI events, projected from the event log for the requester.
`GET /agui/threads/{threadId}/connect` is the viewer's stream of a thread. It is replayed from the start
or from a `Last-Event-ID` cursor, then followed across runs. Its lifetime ends it, and the client
reopens it from its last `id:` ([ADR 0082](../../../docs/architecture/09-architecture-decisions.md)).
The stream reads the header `X-Vymalo-Device` (a device id, [`notifications-v1.md`](../../../docs/api/notifications-v1.md)) and holds the presence of that
device on the thread while it is open (`App::keep_present`). It ignores a device that is not the caller's, or a value that is no id. The procedure
`connectThread` has no argument for the header yet, so it does not reach the handler through `/rpc`.
`GET /agui/agents/{agentId}/capabilities` is
the agent's `AgentCapabilities` document. The binding, with the mapping tables and the refusals, is
[`docs/api/agui.md`](../../../docs/api/agui.md)
([ADR 0012](../../../docs/architecture/09-architecture-decisions.md)).

| The projection cache | `snapshots`: one `Projector` per thread, with the `seq` it is folded to, so a send folds only the events after it instead of the whole log (ANR-1701). Read-side and per-process, never authoritative: an entry is used only against the record read in the same request (same `created_at`, same `ThreadMeta`, cached `seq` at or before `last_seq`), the events after it are always read from the log, and a miss, a cold process or a second replica folds the whole log and answers the same. Bounded to 16 threads, least recently used first, and nothing for a log over 20 000 events. **The connect path does not use it yet**: a stream writes its frames from the viewer's cursor and needs the projection *at* the cursor, which is what `Snapshots::fold_until` is for. `tests/snapshot_bench.rs` is the measurement (`#[ignore]`d, CI never runs it) |

## Where it sits

An adapter over [`orch-app`](../app/README.md)'s `App`, like every inbound surface
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). It depends on
`App`, [`orch-core`](../core/README.md), `orch-ports` (for the `Ports` bound), the shared HTTP pieces
of [`orch-api`](../api/README.md) (problems, `SurfaceRoutes`, the SSE helpers) and the two pure AG-UI
crates: [`orch-agui-proto`](../agui-proto/README.md) (the wire types) and
[`orch-agui-projection`](../agui-projection/README.md) (`Projector`, `translate`). It decides
nothing about the frames: it reads the log, feeds the projector and writes what comes out. It is a
Cargo feature of the binary ([`orchestrator`](../../bin/orchestrator/README.md), feature
`surface-agui`, on by default) and is mounted by `ORCH_SURFACES` (name `agui`).

Intake of a signing client's run reads the `Prompt-User-Signature` header and checks it with [`orch-prompt-envelope`](../prompt-envelope/README.md): `p` recomputed from the request as it arrived (JSON or CBOR), the `iat` window, `403 prompt_signature_invalid` or `prompt_signature_expired`. The binding is recomputed for every client that sends an envelope, listed or not: an envelope that is not the request's, or whose binding cannot be computed, is refused from a listed client and dropped from any other, so the agent is never sent an envelope without its binding. A binding over 1 KiB (an unknown `resume` interrupt id can make one) is a `400` before anything is written. `tests/prompt_signature.rs` holds it.

## The parts of a message

A run may carry `forwardedProps["vymalo.parts"]`: data and the ids of files the person uploaded
([`message-parts-v1.md`](../../../docs/api/message-parts-v1.md), ADR 0128). The surface parses it
(`orch_app::parts`) and reads each file through `App::message_parts`. It gives the result to the first message of the
run: `Inbound.parts` for a new thread, `Input::UserMessage.parts` for a thread that exists. The setting is
`Intake.parts` (`chat.parts` of the file, on by default). While it is off a run that names a part is `422
parts_unavailable`; one that names none is unaffected. A run that makes a fork, or whose message stops the run before it,
is refused: those hold words only. A message to a thread whose job runs is also refused (`422`, nothing written) when the live card does not take its parts. A retry of a message the log holds attaches and reads no part. The capabilities
document lists `vymalo.inputModes` for an agent that lists `file-refs/v1`, and `vymalo.partLimits` once parts are on.
`tests/parts.rs` holds it.

## Features and environment

No Cargo features, no environment variables.

## See also

[`orch-agui-projection`](../agui-projection/README.md), [`orch-agui-proto`](../agui-proto/README.md),
[`orch-api`](../api/README.md), [`orch-app`](../app/README.md).

## Questions

A run whose `resume` answers a set is checked before anything is written (`App::check_answers`). A broken answer is 422
with the contract's code, `question` and `detail`, and the set stays open. The files the answer names go with the
message as file parts.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests
