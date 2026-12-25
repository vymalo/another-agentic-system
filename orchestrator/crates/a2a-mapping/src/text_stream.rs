//! Streamed text (`text-stream/v1`, ADR 0027): the entry an artifact update carries and the live chunk it makes.

use a2a::{Message, PartContent, TaskArtifactUpdateEvent};
use orch_core::{LiveChunk, LiveEnd, LiveKind, TEXT_STREAM_EXTENSION};
use orch_ports::{AgentEnvelope, IdemKey};
use serde_json::Value;

use crate::common::text_of;
use crate::parts::claims_a2ui;
use crate::tier::revision_of;

/// The longest stream id an agent may send, in bytes (`docs/api/text-stream-v1.md`).
pub(super) const MAX_STREAM_ID_BYTES: usize = 128;

/// A stream id: 1 to 128 bytes with no control character.
pub(super) fn valid_stream_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_STREAM_ID_BYTES && !id.chars().any(char::is_control)
}

/// The stream a status message states the whole text of, and that text: a valid `streamId` under
/// the URI and a text that is not blank. `None` for any other message.
pub(super) fn stream_of(message: &Message) -> Option<(String, String)> {
    let entry = message
        .metadata
        .as_ref()?
        .get(TEXT_STREAM_EXTENSION)?
        .as_object()?;
    let id = entry
        .get("streamId")?
        .as_str()
        .filter(|s| valid_stream_id(s))?;
    Some((id.to_owned(), text_of(&message.parts)?))
}

/// A JSON number that is a non-negative whole number. A2A's `metadata` is a protobuf `Struct`
/// (*verified 2026-10-01*: `10` arrives as `10.0` through the A2A SDK), so a whole number may be
/// written either way; one above 2^53 (not exactly representable) or with a fraction is not.
pub(super) fn whole_number(value: &Value) -> Option<u64> {
    const MAX_EXACT: f64 = 9_007_199_254_740_991.0;
    if let Some(n) = value.as_u64() {
        return Some(n);
    }
    let f = value.as_f64()?;
    (f >= 0.0 && f.fract() == 0.0 && f <= MAX_EXACT).then_some(f as u64)
}

/// The entry an artifact carries under `text-stream/v1`, if it carries one.
pub(super) fn text_stream_entry(
    artifact: &a2a::Artifact,
) -> Option<&serde_json::Map<String, Value>> {
    artifact
        .metadata
        .as_ref()?
        .get(TEXT_STREAM_EXTENSION)?
        .as_object()
}

/// What an artifact update is, under `text-stream/v1`.
pub(super) enum Chunk {
    /// A chunk of a reply, of reasoning or of a drawing.
    Piece(LiveChunk),
    /// A chunk of a kind this reader does not know (`kind` is neither `"reasoning"` nor `"a2ui"`): it is
    /// neither shown nor made an artifact. A kind added later is ignored by a reader that predates it,
    /// as the contract says, and never read as a reply.
    Unknown,
}

/// The chunk an artifact update is, under `text-stream/v1`; `None` for an update that is not
/// one, or whose entry does not validate (it is then a plain artifact chunk).
pub(super) fn live_chunk_of(update: &TaskArtifactUpdateEvent) -> Option<Chunk> {
    let artifact = &update.artifact;
    let entry = text_stream_entry(artifact)?;
    let offset = whole_number(entry.get("offset")?)?;
    if !valid_stream_id(&artifact.artifact_id) {
        return None;
    }
    let [part] = artifact.parts.as_slice() else {
        return None;
    };
    let PartContent::Text(text) = &part.content else {
        return None;
    };
    if claims_a2ui(part) {
        return None;
    }
    // What the stream is the words of: a reply when the entry says nothing, reasoning or a drawing when it says so
    // (`docs/api/text-stream-v1.md` "Reasoning" and "Drawings"). A kind this reader does not know is not a reply.
    let kind = match entry.get("kind") {
        None | Some(Value::Null) => LiveKind::Reply,
        Some(Value::String(kind)) if kind == "reasoning" => LiveKind::Reasoning,
        Some(Value::String(kind)) if kind == "a2ui" => LiveKind::Surface,
        Some(_) => return Some(Chunk::Unknown),
    };
    // Giving up is said on the last chunk; said without `lastChunk` it ends the stream too.
    let abandoned = entry.get("abandoned").and_then(Value::as_bool) == Some(true);
    let end = if abandoned {
        LiveEnd::Abandoned
    } else if update.last_chunk == Some(true) {
        LiveEnd::Last
    } else {
        LiveEnd::Open
    };
    Some(Chunk::Piece(LiveChunk {
        message_id: artifact.artifact_id.clone(),
        offset,
        text: text.clone(),
        end,
        kind,
    }))
}

/// The envelope of a chunk: no update, only the piece, which is relayed and never applied.
pub(super) fn live_envelope(update: &TaskArtifactUpdateEvent, chunk: LiveChunk) -> AgentEnvelope {
    AgentEnvelope {
        task_id: update.task_id.clone(),
        context_id: update.context_id.clone(),
        task_state: None,
        revision: revision_of(&update.metadata),
        key: IdemKey::Turn(format!(
            "{}:live:{}:{}",
            update.task_id, chunk.message_id, chunk.offset
        )),
        update: None,
        live: Some(chunk),
    }
}
