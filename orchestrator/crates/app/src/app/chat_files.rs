//! The files of a chat, for the tools of its agent: what its people sent (ADR 0128) and what its agents handed over
//! (ADR 0032), listed off the log and read from the stores that already hold them.
//!
//! One rule for every tool that opens a chat's files. **Nothing here checks a person**: the caller holds the thread's
//! record because something else let it (the token of the thread-tools endpoint). Both kinds of file are read at the
//! keys of that thread and its owner, so a file of another chat cannot be named, whatever the log says.

use std::collections::BTreeSet;

use bytes::Bytes;
use futures::StreamExt as _;
use orch_core::{
    AgentId, AgentUpdate, Event, EventBody, EventKind, FileRef, Input, MessagePart,
    SandboxDeclaration, ThreadId, ThreadRecord,
};
use orch_ports::{
    ArtifactError, ArtifactMeta, ArtifactStore as _, PersonFiles as _, Ports, ThreadStore as _,
};

use super::person_files::{key_of, port_error};
use super::{App, artifact_key};
use crate::AppError;
use crate::dispatcher::{clean_filename, person_file_type, sniff};

/// The most messages, and the most artifacts, one read looks at: the newest.
pub const CHAT_FILE_WINDOW: u32 = 500;

/// Who put a file in the chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChatFileBy {
    /// A person, with a message.
    Person,
    /// An agent, as an artifact.
    Agent,
}

/// A file of a chat, as its log names it.
#[derive(Clone, PartialEq, Eq)]
pub struct ChatFile {
    /// The content's hash, 64 lowercase hexadecimal digits.
    pub sha256: String,
    /// The size in bytes.
    pub size: u64,
    /// The type the bytes have, as the orchestrator read it when it kept them.
    pub media_type: String,
    /// The cleaned name, when it has one.
    pub filename: Option<String>,
    /// The event that names it.
    pub seq: i64,
    /// Who put it there.
    pub by: ChatFileBy,
}

impl std::fmt::Debug for ChatFile {
    /// Without the name: it is a person's.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatFile")
            .field("sha256", &self.sha256)
            .field("size", &self.size)
            .field("media_type", &self.media_type)
            .field("seq", &self.seq)
            .field("by", &self.by)
            .finish_non_exhaustive()
    }
}

/// The files of a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatFiles {
    /// The newest first. A content that is named again under the same name is there once, at its newest place.
    pub files: Vec<ChatFile>,
    /// Older messages or artifacts were not looked at.
    pub truncated: bool,
}

/// A file that a tool of the chat's agent made.
#[derive(Clone)]
pub struct NewChatFile {
    /// Its name; a path is cut to its last part.
    pub name: String,
    /// Its content.
    pub bytes: Bytes,
}

impl std::fmt::Debug for NewChatFile {
    /// Without the name: it is a person's.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewChatFile")
            .field("bytes", &self.bytes.len())
            .finish_non_exhaustive()
    }
}

/// Why a file was not kept in a chat.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum KeepFileError {
    /// It is over `artifacts.maxFileBytes`.
    #[error("the file is too large to keep")]
    TooLarge,
    /// The job has kept as many files, or as many bytes, as it may.
    #[error("this turn has kept as many files as it may")]
    JobLimit,
    /// The name has nothing left that a file can be called.
    #[error("the file has no usable name")]
    BadName,
    /// The turn the file belongs to is over.
    #[error("the turn is over")]
    TurnOver,
    /// This deployment keeps no files.
    #[error("files are not kept here")]
    NoStore,
    /// The store failed.
    #[error(transparent)]
    Failed(#[from] AppError),
}

/// The files `event` names.
fn named(event: Event) -> Vec<ChatFile> {
    let seq = event.seq;
    match event.body {
        EventBody::UserMessage(message) => message
            .parts
            .into_iter()
            .filter_map(|part| match part {
                MessagePart::File {
                    sha256,
                    size,
                    media_type,
                    filename,
                } => Some(ChatFile {
                    sha256,
                    size,
                    media_type,
                    filename,
                    seq,
                    by: ChatFileBy::Person,
                }),
                MessagePart::Data { .. } => None,
            })
            .collect(),
        EventBody::Artifact(artifact) => artifact
            .file
            .map(|file| ChatFile {
                sha256: file.sha256,
                size: file.size,
                media_type: artifact
                    .mime_type
                    .unwrap_or_else(|| "application/octet-stream".to_owned()),
                filename: file.filename,
                seq,
                by: ChatFileBy::Agent,
            })
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

impl<P: Ports> App<P> {
    /// The files that the messages and the artifacts of `thread` name. Two bounded reads of the log, and, when a person sent
    /// a file, one of the store: a file that the person replaced is listed as its newer version. One that was erased since is
    /// still listed, and [`read_chat_file`](Self::read_chat_file) says so.
    ///
    /// For callers inside the orchestrator: there is no check of a person.
    ///
    /// # Errors
    /// [`AppError::Store`] when the log cannot be read.
    pub async fn chat_files(&self, thread: &ThreadRecord) -> Result<ChatFiles, AppError> {
        let store = self.ports.store();
        let read = |kind| store.latest_events(thread.id, kind, CHAT_FILE_WINDOW + 1);
        let (messages, artifacts) =
            futures::try_join!(read(EventKind::UserMessage), read(EventKind::Artifact))?;
        let window = CHAT_FILE_WINDOW as usize;
        let truncated = messages.len() > window || artifacts.len() > window;
        let mut files: Vec<ChatFile> = messages
            .into_iter()
            .take(window)
            .chain(artifacts.into_iter().take(window))
            .flat_map(named)
            .collect();
        // stable: the files of one message stay in its order
        files.sort_by_key(|file| std::cmp::Reverse(file.seq));
        let mut seen = BTreeSet::new();
        files.retain(|file| seen.insert((file.by, file.sha256.clone(), file.filename.clone())));
        if files.iter().any(|file| file.by == ChatFileBy::Person) {
            self.show_newer_versions(thread, &mut files).await;
        }
        Ok(ChatFiles { files, truncated })
    }

    /// Puts the newer version in the place of each file that its person replaced. With a store that is away the files stay as
    /// the log names them.
    async fn show_newer_versions(&self, thread: &ThreadRecord, files: &mut Vec<ChatFile>) {
        let newer = match self.newer_versions(&thread.owner, thread.id, None).await {
            Ok(newer) => newer,
            Err(error) => {
                tracing::warn!(thread = %thread.id, %error, "the newer versions of a chat's files could not be read");
                return;
            }
        };
        for file in files.iter_mut().filter(|f| f.by == ChatFileBy::Person) {
            // the newest comes first
            if let Some(newer) = newer.iter().find(|newer| newer.first == file.sha256) {
                file.sha256 = newer.id.sha256_hex();
                file.size = newer.meta.size;
                file.media_type.clone_from(&newer.meta.media_type);
                file.filename.clone_from(&newer.meta.filename);
            }
        }
        let mut seen = BTreeSet::new();
        files.retain(|file| seen.insert((file.by, file.sha256.clone(), file.filename.clone())));
    }

    /// The bytes of `file` of `thread`. `None` for one that is not there any more, that is larger than `max` bytes, or
    /// that this deployment has no store for.
    ///
    /// For callers inside the orchestrator: there is no check of a person.
    ///
    /// # Errors
    /// [`AppError::Artifacts`] when a store fails or holds bytes that miss their hash.
    pub async fn read_chat_file(
        &self,
        thread: &ThreadRecord,
        file: &ChatFile,
        max: u64,
    ) -> Result<Option<Bytes>, AppError> {
        if file.size > max {
            return Ok(None);
        }
        match file.by {
            ChatFileBy::Person => {
                let key = key_of(&thread.owner, thread.id, &file.sha256)?;
                match self.ports.files().get(&key, max).await {
                    Ok(found) => Ok(found.map(|(_, bytes)| bytes)),
                    Err(ArtifactError::NotFound | ArtifactError::NotConfigured) => Ok(None),
                    Err(error) => Err(port_error(error)),
                }
            }
            ChatFileBy::Agent => {
                let key = artifact_key(thread.id, &file.sha256)?;
                let (meta, mut stream) = match self.ports.artifacts().get(&key).await {
                    Ok(Some(found)) => found,
                    Ok(None) | Err(ArtifactError::NotFound | ArtifactError::NotConfigured) => {
                        return Ok(None);
                    }
                    Err(error) => return Err(error.into()),
                };
                if meta.size > max {
                    return Ok(None);
                }
                let mut bytes = Vec::new();
                while let Some(piece) = stream.next().await {
                    let piece = piece?;
                    if (bytes.len() + piece.len()) as u64 > max {
                        return Ok(None);
                    }
                    bytes.extend_from_slice(&piece);
                }
                Ok(Some(bytes.into()))
            }
        }
    }

    /// Keeps `file` as a file of the chat `thread`, handed over by `agent` in job `job`: the bytes go to the artifact
    /// store, then the log gets the reference, as for a file an agent sends (ADR 0032), and under the same limits.
    /// `key` makes a repeat of one call harmless.
    ///
    /// For callers inside the orchestrator: there is no check of a person.
    ///
    /// # Errors
    /// [`KeepFileError`]. Nothing is in the log then.
    pub async fn keep_chat_file(
        &self,
        thread: ThreadId,
        agent: &AgentId,
        job: u32,
        file: NewChatFile,
        key: String,
    ) -> Result<(), KeepFileError> {
        let limits = self.file_limits();
        if file.bytes.len() as u64 > limits.max_file_bytes {
            return Err(KeepFileError::TooLarge);
        }
        let name = clean_filename(&file.name).ok_or(KeepFileError::BadName)?;
        let running = self
            .thread_for_tools(thread)
            .await?
            .is_some_and(|record| !record.state.is_terminal() && record.job.number == job);
        if !running {
            return Err(KeepFileError::TurnOver);
        }
        // the name's extension first (a `.csv`, a `.zip`), then the bytes (plain text, sound)
        let media_type = match sniff(None, Some(&name), &file.bytes) {
            unknown if unknown == "application/octet-stream" => {
                person_file_type(None, Some(&name), &file.bytes)
            }
            known => known,
        };
        let meta = ArtifactMeta::of(media_type.clone(), Some(name.clone()), &file.bytes);
        let at = meta.key(thread);
        let sha256 = at.sha256_hex();
        let kept = self.job_files(thread, job).await.map_err(AppError::from)?;
        if !kept.admits(
            limits.max_files_per_job,
            limits.max_per_job_bytes,
            &sha256,
            meta.size,
        ) {
            return Err(KeepFileError::JobLimit);
        }
        match self.ports.artifacts().put(&at, file.bytes, &meta).await {
            Ok(()) => {}
            Err(ArtifactError::NotConfigured) => return Err(KeepFileError::NoStore),
            Err(error) => return Err(AppError::from(error).into()),
        }
        let revision = self
            .ports
            .store()
            .get_binding(thread)
            .await
            .map_err(AppError::from)?
            .and_then(|binding| binding.revision);
        let input = Input::Agent {
            agent: agent.clone(),
            revision,
            update: AgentUpdate::FileKept {
                name: name.clone(),
                mime_type: media_type,
                file: FileRef {
                    sha256,
                    size: meta.size,
                    filename: Some(name),
                },
            },
        };
        self.apply(thread, input, Some(key), None, None).await?;
        Ok(())
    }

    /// Whether the agent of `thread` has nowhere of its own to run commands, so that a small shell is of use to it: its
    /// live card declares no sandbox, or says nothing of one. An agent whose card cannot be read now is not known to
    /// have none.
    pub async fn agent_has_no_sandbox(&self, thread: &ThreadRecord) -> bool {
        let agent = &thread.target.agent_id;
        let endpoint = self
            .dispatch_endpoint(&thread.owner, agent, thread.job.route.as_ref())
            .await;
        match endpoint {
            Ok(Some(endpoint)) => matches!(
                self.declared_sandbox(&endpoint).await,
                Some(None | Some(SandboxDeclaration::None))
            ),
            Ok(None) => false,
            Err(error) => {
                tracing::warn!(thread = %thread.id, %error, "the agent of a thread could not be looked up");
                false
            }
        }
    }
}
