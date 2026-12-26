//! The typed parts of a message as a run names them (ADR 0128, [`docs/api/message-parts-v1.md`]
//! (../../../../docs/api/message-parts-v1.md)): what a surface reads of `forwardedProps["vymalo.parts"]`,
//! before anything is written.
//!
//! A part is **named**, never carried: a data part holds its small JSON object, and a file part
//! holds only the id the upload route gave the file. [`parse`] reads that wire (**400** for a
//! shape it does not know, every time). [`App::message_parts`] turns the names into the
//! [`MessagePart`]s the log keeps, from what the person's own files say about each file. The
//! limits and the ownership of the files are held once more by the application when the message is
//! written, so this module decides nothing a surface could skip.

use orch_core::{MAX_PARTS, MessagePart, ThreadId};
use orch_ports::{FileId, Ports};
use serde_json::{Map, Value};

use crate::{AppError, Requester};

/// The key of a run's `forwardedProps` that carries the message's parts: an array of data and file
/// parts.
pub const THREAD_PARTS_KEY: &str = "vymalo.parts";

/// One part as a client names it. A file is named by the id its upload gave it; what the file is
/// (its size, its type, its name) is read from the person's files, never taken from the request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartRequest {
    /// A small JSON object of a stated media type.
    Data {
        /// The media type of `data` (`application/json` or `application/<x>+json`).
        media_type: String,
        /// The object. Whether it is one, and whether it is small enough, is checked by
        /// [`orch_core::check_parts`] when the message is written.
        data: Value,
    },
    /// A file the person uploaded for this thread.
    File {
        /// `file-<thread>-<sha256>`, as `POST /api/files/{thread}` answered.
        file_id: FileId,
    },
}

/// Why the parts of a run were refused before they could be carried: **400**. The text names the
/// key and the rule, and never repeats what the client sent.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct PartsRequestError(String);

impl From<PartsRequestError> for AppError {
    fn from(error: PartsRequestError) -> Self {
        AppError::Invalid(error.0)
    }
}

fn refused(rule: &str) -> PartsRequestError {
    PartsRequestError(format!("{THREAD_PARTS_KEY} {rule}"))
}

/// Reads `forwardedProps["vymalo.parts"]`: an array of at most [`MAX_PARTS`] parts, `null` or an
/// empty array for none.
///
/// A data part is exactly `{"kind": "data", "mediaType": <text>, "data": <JSON>}` and a file part
/// exactly `{"kind": "file", "fileId": "file-<thread>-<sha256>"}`: a member this build does not
/// know is refused, as a file's size or type sent by the client would be a claim to check, and the
/// server reads them itself.
///
/// # Errors
/// [`PartsRequestError`] for anything else.
pub fn parse(value: &Value) -> Result<Vec<PartRequest>, PartsRequestError> {
    let entries = match value {
        Value::Null => return Ok(Vec::new()),
        Value::Array(entries) => entries,
        _ => return Err(refused("must be an array of parts")),
    };
    if entries.len() > MAX_PARTS {
        return Err(refused(&format!(
            "holds {} parts; a message may have at most {MAX_PARTS}",
            entries.len()
        )));
    }
    entries.iter().map(part).collect()
}

fn part(entry: &Value) -> Result<PartRequest, PartsRequestError> {
    let object = entry
        .as_object()
        .ok_or_else(|| refused("must hold only parts, each an object with a kind"))?;
    match object.get("kind").and_then(Value::as_str) {
        Some("data") => data_part(object),
        Some("file") => file_part(object),
        _ => Err(refused("holds a part whose kind is not data or file")),
    }
}

/// Whether `object` has no member outside `allowed`.
fn only(object: &Map<String, Value>, allowed: &[&str]) -> bool {
    object.keys().all(|key| allowed.contains(&key.as_str()))
}

fn data_part(object: &Map<String, Value>) -> Result<PartRequest, PartsRequestError> {
    let malformed = || {
        refused(
            "holds a data part that is not {\"kind\": \"data\", \"mediaType\": text, \"data\": the object}",
        )
    };
    if !only(object, &["kind", "mediaType", "data"]) {
        return Err(malformed());
    }
    let media_type = object
        .get("mediaType")
        .and_then(Value::as_str)
        .ok_or_else(malformed)?;
    let data = object.get("data").ok_or_else(malformed)?;
    Ok(PartRequest::Data {
        media_type: media_type.to_owned(),
        data: data.clone(),
    })
}

fn file_part(object: &Map<String, Value>) -> Result<PartRequest, PartsRequestError> {
    let malformed = || {
        refused(
            "holds a file part that is not {\"kind\": \"file\", \"fileId\": file-<thread>-<sha256>}",
        )
    };
    if !only(object, &["kind", "fileId"]) {
        return Err(malformed());
    }
    let file_id = object
        .get("fileId")
        .and_then(Value::as_str)
        .and_then(|id| FileId::parse(id).ok())
        .ok_or_else(malformed)?;
    Ok(PartRequest::File { file_id })
}

impl<P: Ports> crate::App<P> {
    /// Checks the answer to a question set (`questions/v1`, ADR 0129) with the rules of the
    /// contract and the thread's files, **before anything is written**, and gives the file parts
    /// the answer names (each read from the person's own file of that id, as
    /// [`message_parts`](Self::message_parts) does).
    ///
    /// A file id that is not the person's for this thread, or names no file, is `file_not_in_thread`
    /// like any other: nothing says which. The media type of each file is what the store keeps, so
    /// `wrong_type` is checked too.
    ///
    /// # Errors
    /// [`AppError::Answer`] with the contract's code (422); [`AppError::Attachment`] for a deployment
    /// with no store and [`AppError::Artifacts`] when the store fails.
    pub async fn check_answers(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        set: &orch_core::QuestionsSet,
        answers: &orch_core::QuestionAnswers,
    ) -> Result<Vec<MessagePart>, AppError> {
        self.may_answer(who, thread).await?;
        let owner = self.files_of(&self.access(who), thread, true).await?;
        let mut known: std::collections::BTreeMap<String, (orch_core::FileLookup, MessagePart)> =
            std::collections::BTreeMap::new();
        let mut order: Vec<String> = Vec::new();
        for id in answers
            .answers
            .iter()
            .flat_map(|a| a.files.iter().flatten())
        {
            if known.contains_key(id) || order.contains(id) {
                continue;
            }
            order.push(id.clone());
            let Ok(file_id) = FileId::parse(id) else {
                continue;
            };
            match self.file_part(&owner, thread, &file_id).await {
                Ok(part @ MessagePart::File { .. }) => {
                    let media_type = match &part {
                        MessagePart::File { media_type, .. } => media_type.clone(),
                        MessagePart::Data { .. } => String::new(),
                    };
                    known.insert(
                        id.clone(),
                        (orch_core::FileLookup::InThreadAs(media_type), part),
                    );
                }
                Ok(MessagePart::Data { .. }) | Err(AppError::Unprocessable(_)) => {}
                Err(other) => return Err(other),
            }
        }
        orch_core::validate_answers_with(set, answers, |id| {
            known
                .get(id)
                .map_or(orch_core::FileLookup::NotInThread, |(lookup, _)| {
                    lookup.clone()
                })
        })
        .map_err(AppError::Answer)?;
        Ok(order
            .iter()
            .filter_map(|id| known.remove(id).map(|(_, part)| part))
            .collect())
    }

    /// The parts of a message to `thread` as the log keeps them (ADR 0128): each data part as
    /// sent, each file part from the person's own file of that id.
    ///
    /// The id must be of this thread and of a file the caller keeps. Every other case is the one
    /// answer [`AppError::Unprocessable`] with one text, as in
    /// [`check_message_parts`](crate::App): another account's file, another thread's file and a
    /// file that never was look the same.
    ///
    /// This reads what each file is. It does not hold the limits; the application does that, with
    /// the ownership again, when the message is written.
    ///
    /// # Errors
    /// [`AppError::Unprocessable`] for a file that is not the caller's for this thread;
    /// [`AppError::Attachment`] for a deployment with no store; [`AppError::Artifacts`] when the
    /// store fails.
    pub async fn message_parts(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        requested: &[PartRequest],
    ) -> Result<Vec<MessagePart>, AppError> {
        // the chat's when the thread is a project's (ADR 0139)
        let owner = self.files_of(&self.access(who), thread, true).await?;
        let mut parts = Vec::with_capacity(requested.len());
        for part in requested {
            parts.push(match part {
                PartRequest::Data { media_type, data } => MessagePart::Data {
                    media_type: media_type.clone(),
                    data: data.clone(),
                },
                PartRequest::File { file_id } => self.file_part(&owner, thread, file_id).await?,
            });
        }
        Ok(parts)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use serde_json::json;

    use super::*;

    const ID: &str = "file-018f3a52-0000-7000-8000-000000000001-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    #[test]
    fn nothing_and_null_and_an_empty_list_are_no_parts() {
        assert_eq!(parse(&json!(null)).unwrap(), []);
        assert_eq!(parse(&json!([])).unwrap(), []);
    }

    #[test]
    fn a_data_part_and_a_file_part_are_read_in_order() {
        let parts = parse(&json!([
            {"kind": "data", "mediaType": "application/vnd.pages+json", "data": {"pages": [1]}},
            {"kind": "file", "fileId": ID},
        ]))
        .unwrap();
        assert_eq!(
            parts,
            [
                PartRequest::Data {
                    media_type: "application/vnd.pages+json".to_owned(),
                    data: json!({"pages": [1]}),
                },
                PartRequest::File {
                    file_id: FileId::parse(ID).unwrap(),
                },
            ]
        );
    }

    #[test]
    fn what_is_not_a_list_of_known_parts_is_refused_and_names_the_key() {
        for bad in [
            json!("file"),
            json!({"kind": "file", "fileId": ID}),
            json!(["file"]),
            json!([{"fileId": ID}]),
            json!([{"kind": "image", "fileId": ID}]),
            json!([{"kind": "file"}]),
            json!([{"kind": "file", "fileId": 3}]),
            json!([{"kind": "file", "fileId": "file-nope"}]),
            // a size, a type or a link the client claims is not read: the server reads the file
            json!([{"kind": "file", "fileId": ID, "size": 3}]),
            json!([{"kind": "file", "fileId": ID, "url": "https://example.com/x"}]),
            json!([{"kind": "data", "data": {}}]),
            json!([{"kind": "data", "mediaType": "application/json"}]),
            json!([{"kind": "data", "mediaType": 7, "data": {}}]),
            json!([{"kind": "data", "mediaType": "application/json", "data": {}, "x": 1}]),
        ] {
            let error = parse(&bad).unwrap_err().to_string();
            assert!(error.starts_with("vymalo.parts "), "{bad}: {error}");
        }
    }

    #[test]
    fn more_than_the_most_a_message_may_have_is_refused_before_any_part_is_read() {
        let many = Value::Array(vec![json!({"kind": "file", "fileId": ID}); MAX_PARTS + 1]);
        let error = parse(&many).unwrap_err().to_string();
        assert!(error.contains("at most 16"), "{error}");
    }

    #[test]
    fn a_refusal_never_repeats_what_the_client_sent() {
        let error = parse(&json!([{"kind": "file", "fileId": "file-<script>"}]))
            .unwrap_err()
            .to_string();
        assert!(!error.contains("script"), "{error}");
        let error = parse(&json!([{"kind": "<script>"}]))
            .unwrap_err()
            .to_string();
        assert!(!error.contains("script"), "{error}");
    }
}
