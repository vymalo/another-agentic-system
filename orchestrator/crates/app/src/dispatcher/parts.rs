//! A message's typed parts as the agent is sent them (ADR 0128).
//!
//! The row holds [`MessagePart`]s, the log's own form; the agent's request holds [`SendData`] and
//! [`SendFile`]. The conversion keeps the order and drops nothing: an adapter delivers every part
//! it is given or fails the send, so a part never goes missing on the way. A file is named by the
//! id the **message's thread** gives it (`file-<thread>-<sha256>`), which is where the application
//! checked it was the person's own ([`App::check_message_parts`](crate::App)).

use orch_core::{MessagePart, ThreadId};
use orch_ports::{AgentError, FileId, OutboxItem, OutboxPayload, SendData, SendFile, StoreError};

/// The data parts and the files of `parts`, each in the order of the message.
///
/// # Errors
/// [`AgentError::Rejected`] for a file whose hash is not an id: the application checks every hash
/// before it writes a message, so this is a log written by something else, and no send can mend it.
#[inline(never)]
pub(super) fn send_parts(
    thread: ThreadId,
    parts: &[MessagePart],
) -> Result<(Vec<SendData>, Vec<SendFile>), AgentError> {
    let mut data = Vec::new();
    let mut files = Vec::new();
    for part in parts {
        match part {
            MessagePart::Data {
                media_type,
                data: d,
            } => data.push(SendData {
                media_type: media_type.clone(),
                data: d.clone(),
            }),
            MessagePart::File {
                sha256,
                size,
                media_type,
                filename,
            } => {
                let file_id = FileId::parse(&format!("file-{thread}-{sha256}")).map_err(|_| {
                    AgentError::Rejected("a file part does not name a file".to_owned())
                })?;
                files.push(SendFile {
                    file_id,
                    media_type: media_type.clone(),
                    size: *size,
                    filename: filename.clone(),
                });
            }
        }
    }
    Ok((data, files))
}

/// The data and files of a delegation's row: none for any other payload.
///
/// # Errors
/// [`StoreError::Corrupt`] for a file part whose hash is not an id: the application checks every
/// hash before it writes a message, so the row is not one it wrote, and no retry can mend it.
#[inline(never)]
pub(super) fn row_parts(row: &OutboxItem) -> Result<(Vec<SendData>, Vec<SendFile>), StoreError> {
    match &row.payload {
        OutboxPayload::Delegate { parts, .. } => send_parts(row.thread_id, parts)
            .map_err(|_| StoreError::corrupt("a delegation names a file that is not an id")),
        _ => Ok((Vec::new(), Vec::new())),
    }
}
