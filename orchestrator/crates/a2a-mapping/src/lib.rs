//! Pure mapping from A2A 1.0 values to protocol-neutral [`AgentEnvelope`]s: no I/O, no async, no
//! HTTP client (only the A2A value types of `a2a-lf`). The A2A client adapter (`orch-agent-a2a`)
//! feeds it the stream; a future in-process A2A host can use the same keys.
//!
//! Entry points: [`StreamMapper`] for a live stream and [`snapshot`] for a polled task.
//!
//! Idempotency keys (the dispatcher stores them so replays never duplicate chat events):
//!
//! | A2A value | key |
//! |---|---|
//! | artifact `X` of task `T` | `Task("a2a:T:artifact:X")` |
//! | agent message `M` | `Task("a2a:msg:M")` |
//! | status carrying message `M` | `Task("a2a:T:status-msg:M")` |
//! | status without a message | `Turn("T:status:<state>")` (the dispatcher prefixes the outbox row) |
//!
//! Files (ADR 0032). A `raw` part of an artifact is a file: one envelope per such part,
//! `AgentUpdate::File { name, media_type, filename, bytes }` (`name` is the artifact's, the type and the
//! file name are the part's own, blank text is none), under its own key. The artifact's other parts
//! make the artifact as before, and an artifact whose parts are all files has no artifact envelope. A
//! `raw` part of a message is ignored, as it was. A `url` part stays the artifact's `uri`: this crate
//! does no I/O, so fetching one from an allowed host is the A2A adapter's.
//!
//! | File in | key |
//! |---|---|
//! | artifact `X` of task `T`, part `i` (a `raw` part) | `Task("a2a:T:artifact:X:file:i")` |
//!
//! Uploads (ADR 0058, `uploads/v1`, `docs/api/uploads-v1.md`). A part of an artifact that names an upload
//! is a **file the agent put in the bucket itself**, with no bytes: a `data` part (A2A 1.0 wants
//! text, raw, url or data in every part, and the SDK refuses a part with none) whose `metadata`
//! holds the upload id under the extension's URI, `{"<uri>": {"uploadId": "<id>"}}`, with its
//! `filename` and `mediaType`. One envelope per such part, `AgentUpdate::FileUploaded { name,
//! media_type, filename, upload_id }`, under its own key; the `data` itself is ignored. The id is
//! checked by the worker, not here. A part that names no upload, or an id that is not a string of 1
//! to 1024 characters, stays what it was (a data part). Read as data whether or not the request
//! activated the extension, as A2UI is.
//!
//! | Upload in | key |
//! |---|---|
//! | artifact `X` of task `T`, part `i` (a `data` part naming an upload) | `Task("a2a:T:artifact:X:upload:i")` |
//!
//! Steps (ADR 0025, `steps/v1`). A status whose state is `working` and whose message carries a
//! valid entry under the extension's URI (`docs/api/steps-v1.md`) is a step, not a status: it maps
//! to one envelope, `AgentUpdate::Step`, with `task_state: Working`, and the status text (the label
//! for a client that ignores the extension) is not logged. The ids are made unique within the
//! thread by prefixing the task id (`<task>/<id>`, and the parent likewise). An entry that does not
//! validate, or on a status that is not `working`, is ignored: the status is read as plain A2A (fail
//! closed). The response is read as data whether or not the request activated the extension, as A2UI
//! is, so a stream, a resubscribe and a poll map to the same keys.
//!
//! | Step in | key |
//! |---|---|
//! | status message `M` of task `T`, step `S` | `Task("a2a:T:step:S:M")` |
//! | status message without an id | `Turn("T:step:S:<step state>")` |
//!
//! Streamed text (ADR 0027, `text-stream/v1`, `docs/api/text-stream-v1.md`). An artifact update
//! whose artifact carries a valid entry under the extension's URI in its metadata (`{offset}`, a
//! UTF-8 byte offset, with a stream id of 1 to 128 printable bytes as `artifactId` and exactly one
//! text part) is a **chunk of a reply being written**: one envelope with `live: Some(LiveChunk)`
//! and no update, never assembled, never an artifact, never in the log. An entry that does not
//! validate leaves the update what it was, a plain A2A artifact chunk (fail closed). A `Task`
//! never holds one (chunks are transient), so a snapshot skips an artifact that carries the entry.
//! The agent states the whole text once, in a status message whose metadata names the stream
//! (`{streamId}`) and whose text is the whole reply: that maps to one
//! `AgentUpdate::Message { message_id: <stream id>, text, is_final: true, purpose }` first (ADR
//! 0031: `purpose` is `working` for a `working` status and `answer` for `completed`,
//! `input_required` and `auth_required`; a plain A2A `Message`, and the words of any other
//! status, are not marked), then the status
//! (a `working` one without a `detail`: its words are the message; a turn-ending one keeps its
//! `detail`, which the interrupt and the verifier read, and the projection says words equal to the
//! last final message only once). A status that is a step is a step and its text is its label: the
//! marker is ignored.
//!
//! | Streamed text in | key |
//! |---|---|
//! | chunk of stream `S`, byte offset `o`, of task `T` | `Turn("T:live:S:o")` (never applied) |
//! | the whole text of stream `S` | `Task("a2a:msg:S")` |
//!
//! Reasoning (ADR 0044, `kind: "reasoning"` of `text-stream/v1`). A chunk whose entry says
//! `"kind": "reasoning"` is a chunk like a reply's, with its own stream id, and its envelope's
//! [`LiveChunk`] says [`LiveKind::Reasoning`]; a `kind` that is something else (a kind this reader does
//! not know) is neither a reply nor an artifact, and the chunk is ignored. **The mapper collects a
//! reasoning's chunks** (the stream's beginning must have passed through it, at most
//! `MAX_REASONING_BYTES` kept, an overlap trimmed) and, when the last chunk ends the stream, maps it to
//! one more envelope after the live one: `AgentUpdate::Reasoning { message_id: <stream id>, text,
//! truncated }`, where `truncated` says that a piece was lost, the agent gave up or the bound was
//! reached. Nothing states a reasoning whole on the wire, and a stream whose beginning this mapper did
//! not see (a resubscribe) is relayed and not logged.
//!
//! | Reasoning in | key |
//! |---|---|
//! | chunk of the reasoning stream `R`, byte offset `o`, of task `T` | `Turn("T:live:R:o")` (never applied) |
//! | the whole reasoning `R`, when its stream ends | `Task("a2a:T:reasoning:R")` |
//!
//! An answer given as an artifact (ADR 0031, amendment of 2026-10-07). An agent that does not
//! state its words on a status or in a `Message` (kagent's runtimes: the reply is the words of
//! `working` statuses, and the last model event's text, once, as **one unnamed artifact**, then
//! `completed` with no message) has said nothing the log would show as its answer. The rule: the
//! text of an artifact that **names nothing** (no `name`, or a blank one: an agent that names an
//! artifact says it is a deliverable) and **is only text** (every part text: a data, `raw` or `url`
//! part makes it the artifact it was) is *kept* until the turn ends instead of being said at once.
//! Appended chunks of it are one text, concatenated as written. When a **`completed`** status then
//! arrives that has **no words of its own** and the stream **has stated no message** (no streamed
//! text, no plain `Message`: the agent says its words that way, and then the text is an
//! artifact), what was kept is said as **one** `AgentUpdate::Message { purpose: Some(Answer),
//! is_final: true }` (several artifacts' texts in order, a blank line between them) **before** the
//! status, under the message id `<task>:artifact:<first artifact id>` and the key
//! `Task("a2a:msg:<message id>")`, and is not also an artifact. Any other end of the turn
//! (`failed`, `canceled`, `rejected`, `input_required`, `auth_required`), a completion with words
//! and a `Message` frame give what was kept back as the artifacts they are, before that event;
//! `working` and `submitted` statuses leave it kept. A stream that ends with text kept says nothing
//! (as for an artifact held back): the poll has it. A snapshot applies the same rule to a task
//! that is `completed` with no words of its own, under the same key, and cannot know what a
//! stream said before it: an agent that states its words says them on the status, so it is not
//! affected, and one that is neither named nor stated nothing to be told apart by.
//!
//! | Answer in | key |
//! |---|---|
//! | unnamed text artifact(s) of task `T`, the first `X` | `Task("a2a:msg:T:artifact:X")` |
//!
//! Token usage (ADR 0056, `usage/v1`, `docs/api/usage-v1.md`). A `working` status update whose
//! **event's** `metadata` carries an entry under the extension's URI is a **call report**: one
//! envelope, `AgentUpdate::Usage(UsageUpdate::Call)` with `task_state: Working`, read through
//! [`orch_core::UsageCall::parse`] (a `stepId` is made unique within the thread like a step's id,
//! `<task>/<stepId>`). A status update that carries one and **no message** is the report and nothing
//! else: no status envelope, so no empty status and no empty text. The task's **totals** are the
//! task's own: a `Task` (a snapshot, a frame of the stream) that ends or pauses the turn (terminal,
//! `input-required`, `auth-required`) and whose own `metadata` carries the entry gives
//! `AgentUpdate::Usage(UsageUpdate::Total)`, before the status. An entry on a status update other
//! than `working` is not read: the contract keeps the totals on the task. An entry that does not
//! pass the door is `AgentUpdate::UsageRejected(why)`: never logged, counted by the application.
//! The totals' optional `sandbox` member (adam-rs ADR 0043) is read apart: one that does not pass
//! leaves the totals standing, without it, and says why in `UsageTotals::sandbox_rejected`, which
//! the application counts; unknown members beside `totals` and inside its entries are ignored.
//! Like steps, the response is read as data whether or not the request activated the extension.
//! A streaming client never sees the task's metadata on a status update, so [`wants_usage_totals`]
//! names a status update that ends or pauses the turn, and [`usage_totals`] reads the totals from
//! the task a `GetTask` returns, for the adapter's one read.
//!
//! | Usage in | key |
//! |---|---|
//! | the call report `C` of task `T` | `Task("a2a:T:usage:C")` (a replay or a poll collapses) |
//! | the totals of task `T` when it reached `<state>` | `Turn("T:usage-total:<state>")` |
//! | a report that does not pass the door | `Turn("T:usage-rejected")` (never applied) |
//!
//! Child sessions (ADR 0072, `child-sessions/v1`, `docs/api/child-sessions-v1.md`). Three places
//! carry what an agent says of its sessions, each read by one strict, bounded parse (a bound broken
//! refuses the whole entry; the reason is a fixed text with no value of the entry): the `sessions`
//! object of a parent `Task` (`SessionNews::Listed`, the truth), an `event` on a status update's
//! metadata (`SessionNews::Event`, a latency optimisation; its session's state follows from the event
//! and its round), and the object a round `Task`, or the status update that ends the round, carries
//! about its session (`SessionNews::OfRound`, whose round is the task itself, in the task's own
//! state). Round states are read in the A2A JSON spelling (`TASK_STATE_COMPLETED`, what adam writes)
//! and as the plain word; `null` is unknown. Each is one envelope, `AgentUpdate::ChildSessions`, or
//! `AgentUpdate::ChildSessionsRejected(why)`, with no task state, **before** the status it came
//! with; a snapshot says a round's session first and a parent's listing after the totals and just
//! before the status. An update with an event, `working` and no message is the news and nothing else.
//! [`wants_task_read`] names a status that ends or pauses the turn, for the adapter's one read, and
//! [`sessions_news`] reads the task it returns. Read as data whether or not the request activated the
//! extension.
//!
//! | Sessions in | key |
//! |---|---|
//! | a listing or a round's session, task `T`, the `n`th that differs from the one before on the stream (1 for a snapshot and a stream's first) | `Turn("T:sessions:<n>:<16 hex digits of an FNV-1a of the news as JSON>")` (a return to an earlier state has a new `n`, so it is news; a repeat of the last one is not passed on, and a forced one keeps its key) |
//! | an event | `Turn("T:sessions-event:<16 hex digits>")` |
//! | an entry that does not pass the door | `Turn("T:sessions-rejected")` (never applied) |
//!
//! A trusted component an agent asks the client to draw (ADR 0083, `trusted-components/v1`,
//! `docs/api/trusted-components-v1.md`) rides on an agent `Message`'s metadata under the
//! extension's URI, as `{component, hints}`. It is one strict parse
//! ([`TrustedRequestData::from_metadata_value`], in the core): a component this build does not draw,
//! or hints out of bounds, mean the request is not read at all (fail closed), and the adapter drops
//! one for a component the card read for the call did not offer. A request with no words and no
//! surface is still a message: it maps to one envelope, `AgentUpdate::TrustedRequest`, under
//! `Task("a2a:msg:<id>:trusted")`, after the words and surfaces of the same message. The status
//! message of an `input-required` task is a carrier too (ADR 0083, amended 2026-11-27): adam parks
//! a turn only through its question, which is that status message. Its request maps to
//! `Task("a2a:T:status-msg:M:trusted")`, so a re-read collapses and a later question on the same
//! task does not. On any other state a status message is not a carrier.
//!
//! A snapshot (`Task`, from `GetTask`, `CancelTask` or the first frame of `SubscribeToTask`)
//! maps to the same keys as the live stream, so a poll after a crash and the live events it
//! replaces collapse into one.
//!
//! The access tier an agent works under (ADR 0061, `access-tier/v1`,
//! `docs/api/access-tier-v1.md`). The agent echoes it in the `metadata` of its task, under the
//! extension's URI: `{tier}`, on the first `Task` of the stream and again whenever it changes. The
//! mapper reads it from the metadata of a `Task` or of a status update, and remembers it: the first
//! status that is not `submitted` after the agent said it, and any status after it changed, carries it
//! as `AgentUpdate::Status { tier: Some(..) }` (the core logs it as `agent_status` `data.tier`). It is
//! read as one of four words: an entry that says anything else is
//! `AgentUpdate::TierRejected`, never logged and counted by the application, and never a task
//! failure. A status that carries a tier has a key of its own, so a change is not taken for the status
//! before it; the nth report of a stream has `:<n>` after the tier, from the second on, so a change
//! back to a tier the stream reported before is logged too. The count is the stream's own: a poll, or
//! a stream opened again after a crash, starts at the bare key, and a change back to a tier the task
//! already reported that happened while nobody listened is logged at the next change. Like steps, it
//! is read as data whether or not the request activated the extension. A snapshot reads it from the
//! task's own metadata.
//!
//! | Echo in | key |
//! |---|---|
//! | the first status of a stream that carries a tier, or a snapshot, without a message | `Turn("T:status:<state>:tier:<tier>")` |
//! | the nth (n ≥ 2) status of a stream that carries a tier, without a message | `Turn("T:status:<state>:tier:<tier>:<n>")` |
//! | an echo that is not one of the four words | `Turn("T:tier-rejected")` (never applied) |
//!
//! A2UI (ADR 0013). A `Data` part whose `mediaType` (A2A 1.0) or `metadata.mimeType` (the A2UI
//! extension's own spelling) is `application/a2ui+json` carries an array of A2UI messages, in an
//! agent message, a status message or an artifact. It never becomes text: each such part maps to
//! one envelope, `AgentUpdate::Ui` when its array passes the envelope check
//! ([`orch_core::check_operations`]: an array, within the size cap, every message a known
//! version and operation) and `AgentUpdate::UiRejected` when it does not. Nothing unchecked is
//! passed on. The envelopes of a status message come before the status, so a surface that
//! accompanies `input-required` is recorded while the run is still open.
//!
//! | A2UI part in | key |
//! |---|---|
//! | artifact `X` of task `T`, part `i` | `Task("a2a:T:artifact:X:ui:i")` |
//! | agent message `M`, part `i` | `Task("a2a:msg:M:ui:i")` |
//! | status message `M` of task `T`, part `i` | `Task("a2a:T:status-msg:M:ui:i")` |
//! | a trusted request on status message `M` of task `T` | `Task("a2a:T:status-msg:M:trusted")` |
//! | status message without an id | `Turn("T:status-ui:<state>:i")` |
//!
//! Artifacts and chunking. On the wire (ProtoJSON) `append: false` and `lastChunk: false` are
//! indistinguishable from "unset", so the first chunk of a chunked artifact looks exactly like a
//! whole artifact. An artifact that is not marked `lastChunk: true` is therefore held back until
//! the next event proves no continuation follows (any other event, or `lastChunk: true`), and
//! is then emitted once, assembled, under its single key. A stream that ends with one still held
//! back drops it: the dispatcher then polls `GetTask`, whose snapshot has it whole, under the
//! same key. The cost is that such an artifact appears when the agent's next event does (a
//! status update normally follows immediately).
//!
//! Known limits, by design: `Task.history` is not replayed (a live stream reports agent
//! messages as `Message` events and status messages as status detail; history mixes both and
//! cannot be mapped back to the same keys), and a snapshot taken while an artifact is still
//! being appended chunk by chunk contains only the chunks so far.

mod artifacts;
mod child_sessions;
mod common;
mod mapper;
mod parts;
mod sessions;
mod status;
mod steps;
mod text_stream;
mod tier;
mod usage;

/// URI of the release-channels v1 extension (ADR 0008). Here because the revision an agent echoes
/// in event metadata is read under this key; `orch-agent-a2a` re-exports it for the request side.
pub const RELEASE_CHANNELS_URI: &str =
    "https://agents.vymalo.com/a2a/extensions/release-channels/v1";

pub use artifacts::snapshot;
pub use mapper::StreamMapper;
pub use sessions::sessions_news;
pub use usage::{usage_totals, wants_task_read, wants_usage_totals};

#[cfg(test)]
mod tests;
