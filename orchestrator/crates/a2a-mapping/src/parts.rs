//! Parts of artifacts and messages: A2UI surfaces, files (`raw` parts) and uploads (`uploads/v1`).

use a2a::{Part, PartContent};
use orch_core::{A2UI_MEDIA_TYPE, AgentUpdate, UPLOADS_EXTENSION, check_operations};
use orch_ports::{AgentEnvelope, IdemKey};
use serde_json::Value;

use crate::common::nonempty;

/// Whether `part` says it carries A2UI: the A2A 1.0 `mediaType`, or the extension's
/// `metadata.mimeType`, is `application/a2ui+json` (parameters and case ignored).
pub(super) fn claims_a2ui(part: &Part) -> bool {
    let is = |s: &str| {
        s.split(';')
            .next()
            .is_some_and(|m| m.trim().eq_ignore_ascii_case(A2UI_MEDIA_TYPE))
    };
    part.media_type.as_deref().is_some_and(is)
        || part
            .metadata
            .as_ref()
            .and_then(|m| m.get("mimeType"))
            .and_then(Value::as_str)
            .is_some_and(is)
}

/// The outcome of the envelope check for one A2UI part: its operations, or why it is refused.
pub(super) type UiCheck = Result<Vec<Value>, String>;

/// A file part (`raw`): its position, and what it says of itself.
pub(super) struct FilePart {
    pub(super) index: usize,
    pub(super) media_type: Option<String>,
    pub(super) filename: Option<String>,
    pub(super) bytes: Vec<u8>,
}

/// A part that names an upload (`uploads/v1`): its position, what it says of itself and the id.
pub(super) struct UploadPart {
    pub(super) index: usize,
    pub(super) media_type: Option<String>,
    pub(super) filename: Option<String>,
    pub(super) upload_id: String,
}

/// Parts split into what is A2UI (with each part's position), the files (`raw` parts, with their
/// positions), the uploads (`data` parts that name one) and what is none of them.
pub(super) struct Split {
    pub(super) rest: Vec<Part>,
    pub(super) ui: Vec<(usize, UiCheck)>,
    pub(super) files: Vec<FilePart>,
    pub(super) uploads: Vec<UploadPart>,
}

/// The longest upload id read: the longest `orch-thread-token` writes is about 620 bytes.
pub(super) const MAX_UPLOAD_ID_BYTES: usize = 1024;

/// The upload a `data` part names: `metadata["<uploads/v1>"]["uploadId"]`, a string of 1 to
/// [`MAX_UPLOAD_ID_BYTES`] bytes with no control character. Anything else names none.
pub(super) fn upload_id_of(part: &Part) -> Option<&str> {
    let PartContent::Data(_) = part.content else {
        return None;
    };
    let id = part
        .metadata
        .as_ref()?
        .get(UPLOADS_EXTENSION)?
        .get("uploadId")?
        .as_str()?;
    (!id.is_empty() && id.len() <= MAX_UPLOAD_ID_BYTES && !id.chars().any(char::is_control))
        .then_some(id)
}

/// Separates the A2UI parts, checking each one, and the files. A part that claims A2UI and is
/// not a data part is refused too: it is never treated as text.
pub(super) fn split_ui(parts: &[Part]) -> Split {
    let mut split = Split {
        rest: Vec::new(),
        ui: Vec::new(),
        files: Vec::new(),
        uploads: Vec::new(),
    };
    for (i, part) in parts.iter().enumerate() {
        if !claims_a2ui(part) {
            // A `raw` part is a file (ADR 0032): it is never text, and never dropped silently.
            if let PartContent::Raw(bytes) = &part.content {
                split.files.push(FilePart {
                    index: i,
                    media_type: nonempty(&part.media_type),
                    filename: nonempty(&part.filename),
                    bytes: bytes.clone(),
                });
            } else if let Some(upload_id) = upload_id_of(part) {
                // A part that names an upload is a file the agent put in the bucket (ADR 0058).
                split.uploads.push(UploadPart {
                    index: i,
                    media_type: nonempty(&part.media_type),
                    filename: nonempty(&part.filename),
                    upload_id: upload_id.to_owned(),
                });
            } else {
                split.rest.push(part.clone());
            }
            continue;
        }
        let check = match &part.content {
            PartContent::Data(v) => check_operations(v).map_err(|e| e.to_string()),
            PartContent::Text(_) | PartContent::Raw(_) | PartContent::Url(_) => {
                Err("an A2UI part must be a data part".to_owned())
            }
        };
        split.ui.push((i, check));
    }
    split
}

/// One envelope per A2UI part, in order. `key` names the part by its position.
pub(super) fn ui_envelopes(
    task_id: &str,
    context_id: &str,
    revision: &Option<String>,
    ui: Vec<(usize, UiCheck)>,
    key: impl Fn(usize) -> IdemKey,
) -> Vec<AgentEnvelope> {
    ui.into_iter()
        .map(|(index, check)| AgentEnvelope {
            task_id: task_id.to_owned(),
            context_id: context_id.to_owned(),
            task_state: None,
            revision: revision.clone(),
            key: key(index),
            update: Some(match check {
                Ok(operations) => AgentUpdate::Ui { operations },
                Err(reason) => AgentUpdate::UiRejected { reason },
            }),
            live: None,
        })
        .collect()
}
