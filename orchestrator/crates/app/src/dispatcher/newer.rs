//! The newer versions of a chat's files, for its agent.
//!
//! A person replaces a file away from the chat, and no message says so ([`App::replace_my_file`](crate::App::replace_my_file)).
//! So the next message of the chat tells the agent, and brings the newer version with it: a file that the agent takes goes as
//! any file of the message does, a document through the document service (`documents.rs`).
//!
//! * **Once.** Only what was replaced since the message before this one. Two messages close together may both bring it.
//! * **Never a failed send.** When the store is away, or the agent's card does not take the file, the words go alone.

use std::collections::BTreeSet;
use std::time::Duration;

use orch_core::EventKind;
use orch_ports::{
    OutboxItem, Ports, RunBindings, SendFile, ThreadStore as _, declared_parts_refusal,
};

use super::voice::attribute;
use super::{Ctx, Dispatcher};
use crate::AppError;
use crate::app::chat_documents::is_document;

/// The most files that one message brings again.
const AT_MOST: usize = 10;
/// A store of files tells its times in whole seconds, and by a clock of its own.
const SLACK: jiff::SignedDuration = jiff::SignedDuration::from_secs(5);
/// How long the send waits for the store of files.
const WAIT: Duration = Duration::from_secs(3);

const SAYS: &str = "The person replaced this file with a newer version after they sent it. The newer version comes with this message. Go by it, and not by the one before.";

impl<P: Ports, B: RunBindings> Dispatcher<P, B> {
    /// The words and the files of a message with what its person replaced in the chat since the message before.
    pub(super) async fn with_newer_versions(
        &self,
        row: &OutboxItem,
        ctx: &Ctx,
        mut text: String,
        mut files: Vec<SendFile>,
    ) -> (String, Vec<SendFile>) {
        let newer = match tokio::time::timeout(WAIT, self.replaced_since(row, ctx)).await {
            Ok(Ok(newer)) => newer,
            Ok(Err(error)) => {
                tracing::warn!(thread = %row.thread_id, %error, "the replaced files of a chat could not be read; the message goes without them");
                return (text, files);
            }
            Err(_) => {
                tracing::warn!(thread = %row.thread_id, "the replaced files of a chat took too long to read; the message goes without them");
                return (text, files);
            }
        };
        let here: BTreeSet<_> = files.iter().map(|file| file.file_id).collect();
        let newer: Vec<SendFile> = newer
            .into_iter()
            .filter(|file| !here.contains(&file.file_id))
            .take(AT_MOST)
            .collect();
        if newer.is_empty() {
            return (text, files);
        }
        let Some(card) = self.app.live_card(&ctx.endpoint).await else {
            return (text, files);
        };
        let by_tool = self.app.documents_by_tool(&card.extensions);
        for file in newer {
            let read = by_tool && is_document(&file.media_type, file.filename.as_deref());
            let taken = declared_parts_refusal(
                &card.input_modes,
                &card.extensions,
                [file.media_type.as_str()],
                [],
            )
            .is_none();
            if !read && !taken {
                continue;
            }
            let name = attribute(file.filename.as_deref().unwrap_or("file"));
            text.push_str(&format!(
                "\n\n<replaced-file file=\"{name}\">\n{SAYS}\n</replaced-file>"
            ));
            files.push(file);
        }
        (text, files)
    }

    /// What the person of `ctx` replaced in the chat since their message before this one, the newest first. None in a chat
    /// with no earlier message.
    async fn replaced_since(&self, row: &OutboxItem, ctx: &Ctx) -> Result<Vec<SendFile>, AppError> {
        let last = self
            .app
            .ports()
            .store()
            .latest_events(row.thread_id, EventKind::UserMessage, 2)
            .await?;
        let Some(before) = last.get(1) else {
            return Ok(Vec::new());
        };
        let newer = self
            .app
            .newer_versions(&ctx.person, row.thread_id, Some(before.at - SLACK))
            .await?;
        Ok(newer
            .into_iter()
            .map(|newer| SendFile {
                file_id: newer.id,
                media_type: newer.meta.media_type,
                size: newer.meta.size,
                filename: newer.meta.filename,
            })
            .collect())
    }
}
