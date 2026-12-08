//! The typed parts of a message on the A2A client side (ADR 0128, amended; ADR 0008): the small
//! JSON data a person's message carries, and the person's files, named by **id**.
//!
//! A data part goes as an A2A data part of its own media type. A file goes as one data part of
//! [`FILE_REF_MEDIA_TYPE`], `{"fileId", "mediaType", "size", "filename"}`: the id, never a link and
//! never the bytes. The agent names the id to the model gateway, which reads the file for the
//! person's account.
//!
//! Nothing is dropped and nothing is guessed (ADR 0008). The card read for this very call decides:
//!
//! - every part's media type must be listed in its `defaultInputModes` (the type, its `type/*` or
//!   `*/*`), but for the answer to a question set
//!   ([`QUESTIONS_ANSWER_MEDIA_TYPE`](orch_core::QUESTIONS_ANSWER_MEDIA_TYPE)): a card that lists
//!   `questions/v1` takes it, as the contract says (`docs/api/questions-v1/2-answers-and-helpers.md`,
//!   section 6), whatever its input modes (adam-rs v0.25.0's coder lists `questions/v1` and not that
//!   type, *verified 2026-12-07*);
//! - a file also needs the card to list `file-refs/v1`;
//! - only a text message carries parts.
//!
//! The rules are the same on both wires. On the compact wire (ADR 0126) the parts ride in the
//! input's `message.parts`, which adam-rs's `a2a.cstack` carries as A2A JSON, untouched: the answer
//! to a question set reaches an agent on `wire: compact` as it reaches one on `wire: a2a`.
//!
//! Any part the card does not take refuses the whole message with [`AgentError::Unsupported`], and
//! nothing is sent. The refusal says which rule failed and never names a file, an id or a type of
//! the person's. The order of the parts is the text, the files, then the data. A steer is a message
//! like another.

use std::collections::BTreeSet;

use a2a::Part;
use orch_core::KnownExtension;
use orch_ports::{AgentError, SendContent, SendRequest, lists_media_type};
use serde_json::{Map, Value, json};

/// The media type of the data part that names a person's file.
pub const FILE_REF_MEDIA_TYPE: &str = "application/vnd.vymalo.file-ref+json";

/// The parts for a request's files then its data, in order; empty for a message with none, which
/// reads nothing of the card.
///
/// # Errors
/// [`AgentError::Unsupported`] when anything cannot be carried; see the module documentation.
pub(crate) fn message_parts(
    req: &SendRequest,
    input_modes: &[String],
    extensions: &BTreeSet<KnownExtension>,
) -> Result<Vec<Part>, AgentError> {
    if req.data.is_empty() && req.files.is_empty() {
        return Ok(Vec::new());
    }
    if !matches!(req.content, SendContent::Text(_)) {
        return Err(unsupported("only a text message can carry parts"));
    }
    if !req.files.is_empty() && !extensions.contains(&KnownExtension::FileRefs) {
        return Err(unsupported("the agent does not list file-refs/v1"));
    }
    if req
        .files
        .iter()
        .any(|file| !lists_media_type(input_modes, &file.media_type))
    {
        return Err(unsupported(
            "the agent's input modes do not list the type of a file",
        ));
    }
    let takes_answers = extensions.contains(&KnownExtension::Questions);
    if req.data.iter().any(|data| {
        !(lists_media_type(input_modes, &data.media_type)
            || takes_answers && data.media_type == orch_core::QUESTIONS_ANSWER_MEDIA_TYPE)
    }) {
        return Err(unsupported(
            "the agent's input modes do not list the type of a data part",
        ));
    }
    tracing::debug!(
        files = req.files.len(),
        data = req.data.len(),
        steer = req.steer,
        "sending the parts of a message"
    );
    let files = req.files.iter().map(|file| {
        let mut reference = Map::new();
        reference.insert("fileId".to_owned(), json!(file.file_id.to_string()));
        reference.insert("mediaType".to_owned(), json!(file.media_type));
        reference.insert("size".to_owned(), json!(file.size));
        if let Some(name) = &file.filename {
            reference.insert("filename".to_owned(), json!(name));
        }
        Part::data(Value::Object(reference)).with_media_type(FILE_REF_MEDIA_TYPE)
    });
    let data = req
        .data
        .iter()
        .map(|data| Part::data(data.data.clone()).with_media_type(data.media_type.clone()));
    Ok(files.chain(data).collect())
}

fn unsupported(why: &str) -> AgentError {
    AgentError::Unsupported(why.to_owned())
}
