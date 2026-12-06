# orch-agui-projection

The AG-UI view of the event log, as pure functions: a fold from orchestrator events to AG-UI
frames, and the translation of a `RunAgentInput` to core inputs. No `async`, no I/O, so the
compiler enforces that the projection stays a function of the log.

The normative mapping is [`docs/api/agui.md`](../../../docs/api/agui.md)
([ADR 0012](../../../docs/architecture/09-architecture-decisions.md)): the event log is the only
source of truth ([ADR 0001](../../../docs/architecture/09-architecture-decisions.md)) and AG-UI
is a view of it. Protocols are closed enums
([ADR 0004](../../../docs/architecture/09-architecture-decisions.md)), so the frames are the
typed events of [`orch-agui-proto`](../agui-proto/README.md).

## Where it sits

Depends on [`orch-core`](../core/README.md) (the events and inputs) and
[`orch-agui-proto`](../agui-proto/README.md) (the wire types), and on nothing else of the
orchestrator: no `orch-app`, no store, no HTTP. The AG-UI surface ([`orch-surface-agui`](../surface-agui/README.md)) is the adapter that feeds it events from `App::event_stream` and writes its frames as SSE.

## Rules the fold keeps

- **A function of the events.** The state never depends on the frames emitted or on the
  audience, so every replica agrees and a reconnect can rebuild it by folding up to the cursor.
- **Runs are balanced.** A run opens at the first event of a burst of activity (a user message, or
  an event nobody asked for) and closes at the event that ends it; nothing a run opened (a text
  message, a subagent invocation) is open when it ends. Between the core's transactions a run is
  open exactly when the thread is `queued`, `working` or `verifying`. The module docs of `src/projector.rs`
  explain how a run closes, including the two cases the log cannot tell apart.
- **Ids come from the log.** `run-<seq>`, `sub-<seq>`, `int-<seq>`, `evt-<seq>`, or the ids a
  surface recorded (`user_message.data.messageId` / `runId`).
- **Resume points** are the sequence numbers of whole log events, and never fall inside a text
  message of the log. A live message is not in the log: it holds no resume point back and has none.

## Parts of a message

A user message that has parts shows them in `metadata["vymalo.parts"]` of its `TEXT_MESSAGE_START` (`PARTS_KEY`). A data
part is shown as sent. A file is `{kind, fileId, size, mediaType, filename?}`, `fileId` being `file-<thread>-<sha256>`. A message
with none has no member. A reader of a shared thread gets an event without parts, so sees none.

`CardFacts` gains `input_modes` (`Some` only for a card that lists `file-refs/v1`) and `parts` (the deployment takes them).
The capabilities document then has `custom["vymalo.inputModes"]` and `custom["vymalo.partLimits"]` (`INPUT_MODES_KEY`,
`PART_LIMITS_KEY`; the limits are the core's constants). A `CardFacts` literal needs both new fields. `tests/projection.rs`
and `tests/capabilities.rs` hold it.

## Features and environment

None, and no environment variables.

## Known limits of the surfaces

- Two surfaces first sent in one event share the message id `a2ui-<seq>` of that event, so their snapshots replace each other on a client that keys by message id.
- The number of surfaces a thread holds is not bounded (each is bounded to 256 KiB of alive operations).
- An operation for a surface with no `createSurface` (a deleted or never-created id) is replayed as a surface of its own; refusing it is the client's validator's job.

## See also

[`orch-agui-proto`](../agui-proto/README.md), [`orch-core`](../core/README.md),
[`docs/api/agui.md`](../../../docs/api/agui.md).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests
