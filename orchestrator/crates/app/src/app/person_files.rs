//! A person's files (ADR 0128, amended): upload, read and delete the files a person attaches to
//! their messages, in the [`PersonFiles`] port.
//!
//! The rule is the one of [`store_attachment`](App::store_attachment), with two differences. The
//! key holds the **account** (`files/<hash of the account>/<thread>/<sha256>`), so a file of
//! another person is not hidden by a check: it is not at the key this caller builds. And the thread
//! need not be one the orchestrator knows: a device's own thread has an id of its own and is never
//! in this log, so an id nobody holds is accepted. A thread the orchestrator **does** hold must be
//! the caller's own, because deleting that thread removes the files of its owner's account and
//! nobody else's.
//!
//! Nothing here is the truth of a message: the log keeps references, and the message path (a later
//! slice) asks this port whether each one is there.

use std::collections::BTreeSet;

use bytes::Bytes;
use orch_core::{EventBody, MessagePart, ThreadId, UserId, check_parts};
use orch_ports::{
    AccountSegment, ArtifactError, ArtifactMeta, FileId, PersonFileKey, PersonFiles, Ports,
    StoreError, ThreadStore, declared_parts_refusal,
};

use super::{App, AttachmentRefusal};
use crate::Requester;
use crate::dispatcher::{canonical_media_type, clean_filename, person_file_type};
use crate::error::AppError;
use orch_authz::{Access, Permission};

/// A file a person uploaded: what the port keeps, as a client names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonFile {
    /// The id a message names it by: `file-<thread>-<sha256>`.
    pub id: FileId,
    /// The content's hash, 64 lowercase hexadecimal digits.
    pub sha256: String,
    /// The bytes kept.
    pub size: u64,
    /// The type the bytes have, read from them and never taken from the client.
    pub media_type: String,
    /// The cleaned name, when one was given.
    pub filename: Option<String>,
}

/// The name a client gives the parts of a file it sends in pieces. A joined file takes away the parts
/// that carry it, and never a file the person attached under a name of its own.
pub const PART_NAME: &str = "upload.part";

/// The most parts one file is joined of.
pub const MAX_PARTS: usize = 64;

/// A file sent in parts: what [`App::join_person_file`] makes one file of.
#[derive(Debug, Clone, Copy)]
pub struct PartsOfFile<'a> {
    /// The hashes of the parts, in order.
    pub parts: &'a [String],
    /// The hash of the whole file.
    pub sha256: &'a str,
    /// The file's name, a hint as in an upload.
    pub filename: Option<&'a str>,
    /// The file's type, a hint as in an upload.
    pub media_type: Option<&'a str>,
}

/// What joining the parts of a file came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinedFile {
    /// The file is kept.
    Kept(PersonFile),
    /// These parts are not there, each named once. Nothing was kept.
    Missing(Vec<String>),
}

/// The account segment of a requester: the hash of their user key.
pub(super) fn account_of(user: &UserId) -> AccountSegment {
    AccountSegment::of(user.as_str())
}

/// Whether a kept file is a part of one that comes in pieces, by the name its client gave it.
pub(super) fn is_part(meta: &ArtifactMeta) -> bool {
    meta.filename.as_deref() == Some(PART_NAME)
}

/// The key of file `sha256` in `thread` for `user`, or the refusal for a hash that is not one.
pub(super) fn key_of(
    user: &UserId,
    thread: ThreadId,
    sha256: &str,
) -> Result<PersonFileKey, AppError> {
    let id = FileId::parse(&format!("file-{thread}-{sha256}")).map_err(|_| {
        AppError::Invalid("a file's hash is 64 lowercase hexadecimal digits".into())
    })?;
    Ok(PersonFileKey::new(account_of(user), id))
}

/// The one answer for a file that is not at the caller's key: another account's, another
/// thread's and one that never was look the same.
const NOT_YOUR_FILE: &str = "a file the message names is not one of your files for this thread";

/// What the port's own errors mean to a caller: no store is a refusal, the rest are the store's.
pub(super) fn port_error(error: ArtifactError) -> AppError {
    match error {
        ArtifactError::NotConfigured => AttachmentRefusal::NoStore.into(),
        other => other.into(),
    }
}

impl<P: Ports> App<P> {
    /// A thread the orchestrator holds must be the caller's own; one it does not hold is a
    /// device's, and is accepted.
    async fn own_or_unknown_thread(&self, user: &UserId, thread: ThreadId) -> Result<(), AppError> {
        match self.ports.store().get_thread(None, thread).await? {
            Some(record) if &record.owner == user => Ok(()),
            // another person's thread looks like none at all (ADR 0039)
            Some(_) => Err(AppError::NotFound),
            None => Ok(()),
        }
    }

    /// Checks the typed parts of a message the caller sends to `thread` (ADR 0128): the owner's
    /// limits first ([`check_parts`], no I/O), then that **each file the message names is in the
    /// caller's own files for this thread** (the thread's own, or one a fork copied to it), and is
    /// what the message says it is.
    ///
    /// The key is built from the caller's account and the message's thread, so a file of another
    /// account, a file of another thread and a file that never existed are one answer,
    /// [`AppError::Unprocessable`], with one text: nothing says which it was. A file that is there
    /// under the caller's account but is not the size or type the message gave is
    /// [`AppError::Invalid`]: the caller owns it, so nothing leaks.
    ///
    /// # Errors
    /// [`AppError::Invalid`] for parts the limits refuse or a file that is not what the message
    /// says; [`AppError::Unprocessable`] for a file that is not the caller's for this thread;
    /// [`AppError::Attachment`] for a deployment with no store; [`AppError::Artifacts`] when the
    /// store fails.
    pub(crate) async fn check_message_parts(
        &self,
        user: &UserId,
        thread: ThreadId,
        parts: &[MessagePart],
    ) -> Result<(), AppError> {
        if parts.is_empty() {
            return Ok(());
        }
        check_parts(parts).map_err(|e| AppError::Invalid(e.to_string()))?;
        for part in parts {
            let MessagePart::File {
                sha256,
                size,
                media_type,
                ..
            } = part
            else {
                continue;
            };
            let key = key_of(user, thread, sha256)?;
            let kept = self
                .ports
                .files()
                .head(&key)
                .await
                .map_err(port_error)?
                .ok_or_else(|| AppError::Unprocessable(NOT_YOUR_FILE.to_owned()))?;
            if kept.size != *size || &kept.media_type != media_type {
                return Err(AppError::Invalid(
                    "a file's size or type is not what the message says".to_owned(),
                ));
            }
        }
        Ok(())
    }

    /// Whether the live card of the thread's agent takes `parts`, read **now** (never cached,
    /// ADR 0008): the types of its input modes and `file-refs/v1`, by the rule the adapters send
    /// under ([`declared_parts_refusal`]). A card that lists no input modes is unknown, not "none":
    /// it is not refused here, and the send decides as it always did. Called for a message to a
    /// thread whose job runs, which the agent would otherwise refuse only after the turn.
    ///
    /// # Errors
    /// [`AppError::Unprocessable`] naming the rule, never a file or a type of the person's. A card
    /// that cannot be read passes, as does a thread whose agent the directory no longer lists: the
    /// message is held and the send decides on the live card, as it always did.
    pub(crate) async fn check_card_takes_parts(
        &self,
        thread: &orch_core::ThreadRecord,
        parts: &[MessagePart],
    ) -> Result<(), AppError> {
        let agent = &thread.target.agent_id;
        let Some(endpoint) = self
            .dispatch_endpoint(&thread.owner, agent, thread.job.route.as_ref())
            .await?
        else {
            return Ok(());
        };
        let Some(card) = self.live_card(&endpoint).await else {
            return Ok(());
        };
        let parts = self.parts_for_the_agent(&card.extensions, parts);
        let files = parts.iter().filter_map(|part| match part {
            MessagePart::File { media_type, .. } => Some(media_type.as_str()),
            MessagePart::Data { .. } => None,
        });
        let data = parts.iter().filter_map(|part| match part {
            MessagePart::Data { media_type, .. } => Some(media_type.as_str()),
            MessagePart::File { .. } => None,
        });
        match declared_parts_refusal(&card.input_modes, &card.extensions, files, data) {
            None => Ok(()),
            Some(why) => Err(AppError::Unprocessable(why.to_owned())),
        }
    }

    /// The file part for the caller's own file `file_id`, read from what the store keeps of it
    /// (ADR 0128). The id must name `thread`; a file of another thread, of another account or
    /// none at all is the one refusal [`NOT_YOUR_FILE`].
    pub(crate) async fn file_part(
        &self,
        user: &UserId,
        thread: ThreadId,
        file_id: &FileId,
    ) -> Result<MessagePart, AppError> {
        if file_id.thread() != thread {
            return Err(AppError::Unprocessable(NOT_YOUR_FILE.to_owned()));
        }
        let key = PersonFileKey::new(account_of(user), *file_id);
        let kept = self
            .ports
            .files()
            .head(&key)
            .await
            .map_err(port_error)?
            .ok_or_else(|| AppError::Unprocessable(NOT_YOUR_FILE.to_owned()))?;
        Ok(MessagePart::File {
            sha256: file_id.sha256_hex(),
            size: kept.size,
            media_type: kept.media_type,
            filename: kept.filename,
        })
    }

    /// Keeps a person's file for `thread` in their own files and answers its id
    /// (`POST /api/files/{thread}`).
    ///
    /// In this order: `thread.write`; the thread, if the orchestrator holds it, is the caller's
    /// ([`AppError::NotFound`] otherwise); the body is not empty and not over
    /// [`attachment_limit`](Self::attachment_limit) **before anything is put**; the name is usable;
    /// the type is read from the bytes (a declared type is only a hint, and a hint the bytes
    /// contradict is dropped). The content is then hashed and put. The same bytes put twice are one
    /// file with one id.
    ///
    /// # Errors
    /// [`AppError::Forbidden`], [`AppError::NotFound`]; [`AppError::Attachment`] for a size, a type
    /// or a name the rule refuses and for a deployment with no store; [`AppError::Artifacts`] when
    /// the store fails.
    pub async fn store_person_file(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        filename: Option<&str>,
        media_type: Option<&str>,
        bytes: &[u8],
    ) -> Result<PersonFile, AppError> {
        let access = self.access(who);
        if !access.has(Permission::ThreadWrite) {
            return Err(AppError::missing_permission(Permission::ThreadWrite));
        }
        let user = &self.files_of(&access, thread, true).await?;
        self.own_or_unknown_thread(user, thread).await?;
        self.keep_person_file(&access, user, thread, (filename, media_type), bytes, 0)
            .await
    }

    /// Keeps `bytes` as a file of `user` in `thread`, whose right to it the caller checked. `freed` bytes
    /// of the person's files go away right after, so the storage limit does not count them twice.
    async fn keep_person_file(
        &self,
        access: &Access<'_>,
        user: &UserId,
        thread: ThreadId,
        (filename, media_type): (Option<&str>, Option<&str>),
        bytes: &[u8],
        freed: u64,
    ) -> Result<PersonFile, AppError> {
        let max = self.attachment_limit();
        if bytes.is_empty() {
            return Err(AttachmentRefusal::Empty.into());
        }
        if bytes.len() as u64 > max {
            return Err(AttachmentRefusal::TooLarge { max }.into());
        }
        let filename = match filename {
            Some(raw) => Some(clean_filename(raw).ok_or(AttachmentRefusal::BadFilename)?),
            None => None,
        };
        let declared = match media_type {
            Some(declared) => {
                Some(canonical_media_type(declared).ok_or(AttachmentRefusal::BadMediaType)?)
            }
            None => None,
        };
        let media_type = person_file_type(declared.as_deref(), filename.as_deref(), bytes);
        let meta = ArtifactMeta::of(media_type.clone(), filename.clone(), bytes);
        let id = FileId::new(thread, meta.sha256);
        let key = PersonFileKey::new(account_of(user), id);
        // Over a `fileStorage` rule the file is refused before it is kept. The same bytes again are one file
        // (the port is idempotent by content): they add nothing, so they are never refused for size.
        let added = (bytes.len() as u64).saturating_sub(freed);
        let kept = Box::pin(self.ports.files().head(&key))
            .await
            .map_err(port_error)?;
        if added > 0 && self.limits_on() && kept.is_none() {
            Box::pin(self.check_file_storage(access, user, added)).await?;
        }
        // A device sends a file again to keep it: a newer version stays the newer version of what it replaced.
        let meta = meta.replacing(kept.and_then(|kept| kept.replaces));
        self.ports
            .files()
            .put(&key, Bytes::copy_from_slice(bytes), &meta)
            .await
            .map_err(port_error)?;
        Ok(PersonFile {
            id,
            sha256: id.sha256_hex(),
            size: meta.size,
            media_type,
            filename,
        })
    }

    /// Makes one file of parts the caller uploaded to `thread` before, each a file of its own
    /// ([`store_person_file`](Self::store_person_file)). A network that breaks off a long upload then
    /// costs one part, not the file. Needs `thread.write`.
    ///
    /// The parts that are not there are answered, and nothing is kept: the client sends them and asks
    /// again. Asked again once the file is kept, it answers that file, so a lost answer costs nothing.
    /// The parts named [`PART_NAME`] are removed afterwards; one that stays behind goes with its thread.
    ///
    /// # Errors
    /// Those of [`store_person_file`](Self::store_person_file), and [`AppError::Invalid`] for a hash
    /// that is not one, for fewer than 2 or more than [`MAX_PARTS`] parts, and for parts that do not hash
    /// to the file.
    pub async fn join_person_file(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        whole: PartsOfFile<'_>,
    ) -> Result<JoinedFile, AppError> {
        let access = self.access(who);
        if !access.has(Permission::ThreadWrite) {
            return Err(AppError::missing_permission(Permission::ThreadWrite));
        }
        if !(2..=MAX_PARTS).contains(&whole.parts.len()) {
            return Err(AppError::Invalid(format!(
                "a file is joined of 2 to {MAX_PARTS} parts"
            )));
        }
        let user = &self.files_of(&access, thread, true).await?;
        self.own_or_unknown_thread(user, thread).await?;
        let key = key_of(user, thread, whole.sha256)?;
        let parts = whole
            .parts
            .iter()
            .map(|part| key_of(user, thread, part))
            .collect::<Result<Vec<_>, _>>()?;
        let files = self.ports.files();

        if let Some(kept) = files.head(&key).await.map_err(port_error)? {
            self.remove_parts(&key, &parts).await;
            return Ok(JoinedFile::Kept(PersonFile {
                id: *key.id(),
                sha256: key.id().sha256_hex(),
                size: kept.size,
                media_type: kept.media_type,
                filename: kept.filename,
            }));
        }

        // The sizes first, so that no byte is read for a file that is refused or not whole.
        let max = self.attachment_limit();
        let (mut size, mut freed) = (0_u64, 0_u64);
        let mut missing = BTreeSet::new();
        let mut seen = BTreeSet::new();
        for part in &parts {
            let Some(meta) = files.head(part).await.map_err(port_error)? else {
                missing.insert(part.id().sha256_hex());
                continue;
            };
            size = size.saturating_add(meta.size);
            if seen.insert(part) && is_part(&meta) {
                freed = freed.saturating_add(meta.size);
            }
        }
        if size > max {
            return Err(AttachmentRefusal::TooLarge { max }.into());
        }
        if !missing.is_empty() {
            return Ok(JoinedFile::Missing(missing.into_iter().collect()));
        }

        let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or_default());
        for part in &parts {
            // One that went since its size was read is missing after all.
            let Some((_, piece)) = files.get(part, max).await.map_err(port_error)? else {
                return Ok(JoinedFile::Missing(vec![part.id().sha256_hex()]));
            };
            bytes.extend_from_slice(&piece);
        }
        if ArtifactMeta::of("", None, &bytes).sha256 != *key.id().sha256() {
            return Err(AppError::Invalid(
                "the parts together are not the file with this hash".to_owned(),
            ));
        }
        let hints = (whole.filename, whole.media_type);
        let kept = self
            .keep_person_file(&access, user, thread, hints, &bytes, freed)
            .await?;
        self.remove_parts(&key, &parts).await;
        Ok(JoinedFile::Kept(kept))
    }

    /// Removes the parts a joined file no longer needs. The file is kept by now, so a part the store does
    /// not give up is only logged: it goes with the thread's other files.
    async fn remove_parts(&self, whole: &PersonFileKey, parts: &[PersonFileKey]) {
        let files = self.ports.files();
        for part in parts.iter().filter(|part| *part != whole) {
            let removed = match files.head(part).await {
                Ok(Some(meta)) if is_part(&meta) => files.delete(part).await,
                Ok(_) => Ok(()),
                Err(e) => Err(e),
            };
            if let Err(e) = removed {
                tracing::warn!(thread = %part.thread(), error = %orch_core::report(&e),
                    "a part of a joined file could not be removed");
            }
        }
    }

    /// The meta and the bytes of the caller's own file `sha256` of `thread`
    /// (`GET /api/files/{thread}/{sha256}`). Needs `thread.read`. A file of another account is not
    /// at the key built from this caller's, so it is [`AppError::NotFound`], the same as one that
    /// never existed.
    ///
    /// # Errors
    /// [`AppError::Forbidden`]; [`AppError::Invalid`] for a hash that is not 64 lowercase
    /// hexadecimal digits; [`AppError::NotFound`]; [`AppError::Attachment`] for a deployment with
    /// no store; [`AppError::Artifacts`] when the store fails or holds bytes that miss their hash.
    pub async fn read_person_file(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        sha256: &str,
    ) -> Result<(ArtifactMeta, Bytes), AppError> {
        let access = self.access(who);
        if !access.has(Permission::ThreadRead) {
            return Err(AppError::missing_permission(Permission::ThreadRead));
        }
        let key = key_of(
            &self.files_of(&access, thread, false).await?,
            thread,
            sha256,
        )?;
        // Over the ceiling a file could not have been put, so a larger one is not ours.
        let max = self.attachment_limit();
        self.ports
            .files()
            .get(&key, max)
            .await
            .map_err(port_error)?
            .ok_or(AppError::NotFound)
    }

    /// The bytes of the file `file` that `owner` keeps, for the voice note task: the message named
    /// it, and the application checked it was the person's own when it wrote the message. `None`
    /// for a file that is not there or is larger than `max` bytes.
    ///
    /// # Errors
    /// [`AppError::Artifacts`] when the store fails or holds bytes that miss their hash.
    pub(crate) async fn read_own_file(
        &self,
        owner: &UserId,
        file: &FileId,
        max: u64,
    ) -> Result<Option<Bytes>, AppError> {
        let key = PersonFileKey::new(account_of(owner), *file);
        let found = self
            .ports
            .files()
            .get(&key, max.min(self.attachment_limit()))
            .await
            .map_err(port_error)?;
        Ok(found.map(|(_, bytes)| bytes))
    }

    /// Removes one of the caller's own files of `thread` (`DELETE /api/files/{thread}/{sha256}`),
    /// for a file taken out of a draft. Needs `thread.write`. Removing what is not there is `Ok`.
    ///
    /// # Errors
    /// [`AppError::Forbidden`]; [`AppError::Invalid`] for a hash that is not one;
    /// [`AppError::NotFound`] for a thread the orchestrator holds and the caller does not own;
    /// [`AppError::Attachment`] for a deployment with no store; [`AppError::Artifacts`].
    pub async fn delete_person_file(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        sha256: &str,
    ) -> Result<(), AppError> {
        let access = self.access(who);
        if !access.has(Permission::ThreadWrite) {
            return Err(AppError::missing_permission(Permission::ThreadWrite));
        }
        let owner = self.files_of(&access, thread, true).await?;
        if owner != *who.user() {
            // a message of somebody else may name it
            return Err(orch_core::ProjectRefusal::Forbidden.into());
        }
        let key = key_of(&owner, thread, sha256)?;
        self.own_or_unknown_thread(&owner, thread).await?;
        self.ports.files().delete(&key).await.map_err(port_error)?;
        self.forget_documents(thread).await
    }

    /// Erases what the document service has of `thread`, whose files a person takes away. Those that are left are handed over
    /// again when an agent asks for them.
    pub(super) async fn forget_documents(&self, thread: ThreadId) -> Result<(), AppError> {
        if self.purge_chat_documents(thread).await {
            Ok(())
        } else {
            Err(StoreError::unavailable("the documents of the chat could not be erased").into())
        }
    }

    /// Removes every file the caller uploaded for `thread` (`DELETE /api/files/{thread}`), and no
    /// one else's. Needs `thread.delete`. Answers how many files went; removing what is not there
    /// is `Ok(0)`.
    ///
    /// Deleting a thread does this by itself. This route is for a thread the orchestrator does not
    /// hold (a device's), and for a person who wants the files of one of their threads gone: the
    /// messages that name them then name nothing.
    ///
    /// # Errors
    /// [`AppError::Forbidden`]; [`AppError::NotFound`] for a thread the orchestrator holds and the
    /// caller does not own; [`AppError::Attachment`] for a deployment with no store;
    /// [`AppError::Artifacts`].
    pub async fn delete_person_files(
        &self,
        who: &impl Requester,
        thread: ThreadId,
    ) -> Result<u64, AppError> {
        let access = self.access(who);
        if !access.has(Permission::ThreadDelete) {
            return Err(AppError::missing_permission(Permission::ThreadDelete));
        }
        self.own_or_unknown_thread(who.user(), thread).await?;
        let files = self
            .ports
            .files()
            .delete_thread(&account_of(who.user()), thread)
            .await
            .map_err(port_error)?;
        self.forget_documents(thread).await?;
        Ok(files)
    }

    /// Removes every file of `owner`, and no other account's: the part of an account erase
    /// (ADR 0098) that reaches the person's files. The erase's own route decides who may ask and
    /// calls this once the account's rows are gone; it is idempotent, so a retry is safe. Answers
    /// how many files went.
    ///
    /// # Errors
    /// [`AppError::Attachment`] for a deployment with no store (nothing was ever kept: the caller
    /// may go on); [`AppError::Artifacts`] when the store fails (the caller tries again).
    pub async fn erase_person_files(&self, owner: &UserId) -> Result<u64, AppError> {
        self.ports
            .files()
            .delete_account(&account_of(owner))
            .await
            .map_err(port_error)
    }

    /// Removes the files of a deleted thread of `owner`; `false` when the store could not be
    /// reached (a deployment with no store has none to remove). Used by the delete, after the log
    /// is gone: nothing can name them any more.
    pub(crate) async fn purge_person_files(&self, owner: &UserId, thread: ThreadId) -> bool {
        match self
            .ports
            .files()
            .delete_thread(&account_of(owner), thread)
            .await
        {
            Ok(files) => {
                tracing::debug!(%thread, files, "the person's files of a deleted thread were erased");
                true
            }
            Err(ArtifactError::NotConfigured) => true,
            Err(e) => {
                tracing::warn!(%thread, error = %orch_core::report(&e), class = ?orch_core::Classify::class(&e),
                    "the person's files of a deleted thread could not be erased");
                false
            }
        }
    }

    /// A fork gives its own thread to the person's files its copied messages name: each is copied
    /// from the parent's key to the fork's, so a message of the fork reads its file as the
    /// parent's did. The copy is by the caller's account: a file of another account (a thread
    /// someone else owns) is not theirs to copy and is skipped, as is one the store lost. Any other
    /// failure of the store is the fork's, before it commits.
    pub(crate) async fn copy_person_files_to_fork(
        &self,
        user: &UserId,
        parent: ThreadId,
        fork: ThreadId,
        events: &[orch_core::Event],
    ) -> Result<(), AppError> {
        use futures::StreamExt as _;
        const CONCURRENT_COPIES: usize = 8;
        let account = account_of(user);
        let named = person_file_hashes(events);
        if named.is_empty() {
            return Ok(());
        }
        // a file that was replaced is not there any more: its newer version goes in its place
        let newer = self.newer_versions(user, parent, None).await?;
        let newer = newer.into_iter().filter(|file| named.contains(&file.first));
        let copies: BTreeSet<FileId> = named
            .iter()
            .filter_map(|sha256| FileId::parse(&format!("file-{parent}-{sha256}")).ok())
            .chain(newer.map(|file| file.id))
            .collect();
        let copies = copies
            .into_iter()
            .map(|id| PersonFileKey::new(account.clone(), id));
        let mut copies = futures::stream::iter(copies)
            .map(|from| async move {
                match self.ports.files().copy(&from, fork).await {
                    Err(ArtifactError::NotFound | ArtifactError::NotConfigured) => {
                        tracing::debug!(%parent, %fork, "a copied message names a file the person's files do not have; not copied");
                        Ok(())
                    }
                    other => other,
                }
            })
            .buffer_unordered(CONCURRENT_COPIES);
        while let Some(copied) = copies.next().await {
            copied?;
        }
        Ok(())
    }
}

/// The hash of each file part of each person's message in `events`, once each.
fn person_file_hashes(events: &[orch_core::Event]) -> BTreeSet<String> {
    events
        .iter()
        .filter_map(|event| match &event.body {
            EventBody::UserMessage(message) => Some(message),
            _ => None,
        })
        .flat_map(|message| message.parts.iter().filter_map(|p| p.file_sha256()))
        .map(str::to_owned)
        .collect()
}
