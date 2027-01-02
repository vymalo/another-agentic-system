//! All the files a person uploaded, whatever the chat: found by page, removed everywhere, or replaced by a newer version
//! (`docs/api/files/all-files.md`).
//!
//! A file is one **content**: the same bytes in three chats are one file with three chats. Nothing is kept beside the
//! objects themselves. The listing is the store's own, under the caller's account alone, and the one fact a replacement adds
//! is in the meta of the new object ([`ArtifactMeta::replaces`]): the hash the chat's messages name. So a chat shows its
//! agent the newer version ([`App::chat_files`]), and its log is never written again.
//!
//! The files of a project's chats belong to the project, not to one person, and are not here. An API key reaches none of this:
//! it would see and remove what its person keeps in private chats (ADR 0141).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use futures::{StreamExt as _, TryStreamExt as _};
use jiff::Timestamp;
use orch_core::{ThreadId, UserId};
use orch_ports::{
    ArtifactError, ArtifactMeta, FileId, KeptPersonFile, PersonFileKey, PersonFiles as _, Ports,
    ThreadStore as _,
};

use super::App;
use super::chat_documents::is_document;
use super::person_files::{account_of, is_part, key_of, port_error};
use crate::error::AppError;
use crate::{Permission, Requester};

/// The files of a page when the caller names no number, and the most it may name.
pub const MY_FILES_PAGE: u32 = 30;
/// The most files of one page.
pub const MY_FILES_MAX_PAGE: u32 = 100;
/// The most files, newest first, whose names a search reads.
pub const MY_FILES_SEARCHED: usize = 1_000;
/// The most chats a file is listed with.
pub const MY_FILE_CHATS: usize = 20;
/// The longest search, in characters.
const MAX_QUERY_CHARS: usize = 200;
/// Calls to the store of files at one time.
const AT_ONCE: usize = 16;

/// What [`App::my_files`] is asked.
#[derive(Debug, Clone, Default)]
pub struct MyFilesRequest {
    /// Only files whose name holds these words, in any case.
    pub query: Option<String>,
    /// Where the page before ended ([`MyFilesPage::next`]).
    pub cursor: Option<String>,
    /// The most files of the page.
    pub limit: Option<u32>,
}

/// One page of a person's files, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MyFilesPage {
    /// The files.
    pub files: Vec<MyFile>,
    /// What the next page is asked with; `None` on the last one.
    pub next: Option<String>,
    /// How many files there are, or how many match the search.
    pub total: u64,
    /// The bytes all files of the person take, a file counted in each chat that holds it: what the storage limit reads.
    pub total_bytes: u64,
    /// There are more files than a search reads, so older ones were not looked at.
    pub truncated: bool,
}

/// One file of a person.
#[derive(Clone, PartialEq, Eq)]
pub struct MyFile {
    /// The content's hash, 64 lowercase hexadecimal digits.
    pub sha256: String,
    /// The size in bytes.
    pub size: u64,
    /// The type the bytes have.
    pub media_type: String,
    /// The cleaned name, when it has one.
    pub filename: Option<String>,
    /// When it was last uploaded or copied, in any chat.
    pub kept_at: Option<Timestamp>,
    /// The chats that hold it, at most [`MY_FILE_CHATS`].
    pub chats: Vec<MyFileChat>,
    /// How many chats hold it.
    pub chat_count: u64,
}

impl std::fmt::Debug for MyFile {
    /// Without the name: it is a person's.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MyFile")
            .field("sha256", &self.sha256)
            .field("size", &self.size)
            .field("media_type", &self.media_type)
            .field("chat_count", &self.chat_count)
            .finish_non_exhaustive()
    }
}

/// A chat that holds a file.
#[derive(Clone, PartialEq, Eq)]
pub struct MyFileChat {
    /// The chat.
    pub thread: ThreadId,
    /// Its title; `None` for one the orchestrator does not hold (a device's own).
    pub title: Option<String>,
    /// It is a private chat.
    pub temporary: bool,
}

impl std::fmt::Debug for MyFileChat {
    /// Without the title: it is a person's.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MyFileChat")
            .field("thread", &self.thread)
            .field("known", &self.title.is_some())
            .finish_non_exhaustive()
    }
}

/// The objects of one content, newest first.
struct Content {
    sha256: [u8; 32],
    kept: Vec<KeptPersonFile>,
}

impl Content {
    fn sha256_hex(&self) -> String {
        FileId::new(ThreadId(uuid::Uuid::nil()), self.sha256).sha256_hex()
    }

    fn kept_at(&self) -> Option<Timestamp> {
        self.kept.first().and_then(|file| file.kept_at)
    }

    /// Where it stands in the list: the newest first, and among files of one time by the hash.
    fn place(&self) -> Place {
        let at = self.kept_at().map_or(0, |at| at.as_millisecond());
        (Reverse(at), self.sha256)
    }
}

type Place = (Reverse<i64>, [u8; 32]);

fn cursor_of(content: &Content) -> String {
    format!("{}.{}", content.place().0.0, content.sha256_hex())
}

fn place_of(cursor: &str) -> Result<Place, AppError> {
    cursor
        .split_once('.')
        .and_then(|(at, hash)| Some((Reverse(at.parse().ok()?), ArtifactMeta::hash_of_hex(hash)?)))
        .ok_or_else(|| AppError::Invalid("the cursor is not one of a page before".to_owned()))
}

/// The newer version of a file, in one chat.
#[derive(Clone)]
pub(crate) struct NewerVersion {
    /// The hash that the chat's messages name.
    pub(crate) first: String,
    /// The newer version.
    pub(crate) id: FileId,
    /// Its meta.
    pub(crate) meta: ArtifactMeta,
}

/// The most files of one chat that are looked at for newer versions, the newest first.
const NEWER_LOOKED_AT: usize = 200;

/// The listed objects by content, newest first.
fn contents(listed: Vec<KeptPersonFile>) -> Vec<Content> {
    let mut by_hash: BTreeMap<[u8; 32], Vec<KeptPersonFile>> = BTreeMap::new();
    for file in listed {
        by_hash
            .entry(*file.key.id().sha256())
            .or_default()
            .push(file);
    }
    let mut all: Vec<Content> = by_hash
        .into_iter()
        .map(|(sha256, mut kept)| {
            kept.sort_by_key(|file| Reverse(file.kept_at));
            Content { sha256, kept }
        })
        .collect();
    all.sort_by_key(Content::place);
    all
}

/// What a file is to an agent. A newer version is of the same sort, or the chat's agent may not take it.
fn sort_of(media_type: &str, filename: Option<&str>) -> &'static str {
    match media_type.split('/').next() {
        Some("image") => "picture",
        Some("audio") => "sound",
        Some("video") => "film",
        _ if is_document(media_type, filename) => "document",
        _ => "file",
    }
}

impl<P: Ports> App<P> {
    /// The person behind `who`, who holds `permission` and is no API key.
    fn keeper(&self, who: &impl Requester, permission: Permission) -> Result<UserId, AppError> {
        let access = self.access(who);
        if access.is_api_key() {
            return Err(AppError::Forbidden {
                permission,
                detail: "an API key does not list, remove or replace all files of its person"
                    .to_owned(),
            });
        }
        if !access.has(permission) {
            return Err(AppError::missing_permission(permission));
        }
        Ok(access.user().clone())
    }

    async fn contents_of(&self, user: &UserId) -> Result<Vec<Content>, AppError> {
        self.ports
            .files()
            .list_account(&account_of(user), None)
            .await
            .map(contents)
            .map_err(port_error)
    }

    /// The meta of a content, from its newest object that is still there. `None` for one that is gone, and for a part of a
    /// file that is still being sent.
    async fn meta_of(&self, content: &Content) -> Result<Option<ArtifactMeta>, AppError> {
        for file in &content.kept {
            if let Some(meta) = self
                .ports
                .files()
                .head(&file.key)
                .await
                .map_err(port_error)?
            {
                return Ok((!is_part(&meta)).then_some(meta));
            }
        }
        Ok(None)
    }

    /// One page of the files the caller uploaded, newest first, each content once with the chats that hold it. Needs
    /// `thread.read`.
    ///
    /// # Errors
    /// [`AppError::Forbidden`], also for an API key; [`AppError::Invalid`] for a cursor that is not one, a page of none and a
    /// search that is too long; [`AppError::Attachment`] for a deployment with no store; [`AppError::Artifacts`].
    pub async fn my_files(
        &self,
        who: &impl Requester,
        request: &MyFilesRequest,
    ) -> Result<MyFilesPage, AppError> {
        let user = self.keeper(who, Permission::ThreadRead)?;
        let limit = match request.limit {
            Some(0) => {
                return Err(AppError::Invalid("a page has at least one file".to_owned()));
            }
            Some(limit) => limit.min(MY_FILES_MAX_PAGE),
            None => MY_FILES_PAGE,
        } as usize;
        let after = request.cursor.as_deref().map(place_of).transpose()?;
        let query = request.query.as_deref().map(str::trim).unwrap_or_default();
        if query.chars().count() > MAX_QUERY_CHARS {
            return Err(AppError::Invalid("the search is too long".to_owned()));
        }
        let query = query.to_lowercase();

        let all = self.contents_of(&user).await?;
        let total_bytes = all
            .iter()
            .flat_map(|content| &content.kept)
            .fold(0_u64, |sum, file| sum.saturating_add(file.size));
        let searched = !query.is_empty();
        let truncated = searched && all.len() > MY_FILES_SEARCHED;
        let mut total = all.len() as u64;
        let mut found = 0_u64;
        let mut page = Vec::new();
        let mut more = false;
        // The metas are read in order and only as far as the page needs; a search reads every one, for its total.
        let window = if searched {
            MY_FILES_SEARCHED
        } else {
            all.len()
        };
        // by index: a stream of borrows is not `Send` enough for a route
        let wanted: Vec<usize> = (0..window.min(all.len()))
            .filter(|n| searched || after.is_none_or(|after| all[*n].place() > after))
            .collect();
        let listed = &all;
        let mut metas = futures::stream::iter(wanted)
            .map(|n| async move { Ok::<_, AppError>((n, self.meta_of(&listed[n]).await?)) })
            .buffered(AT_ONCE);
        while let Some((n, meta)) = metas.try_next().await? {
            let content = &listed[n];
            let Some(meta) = meta else {
                // not a file of its own
                total = total.saturating_sub(1);
                continue;
            };
            if searched {
                let name = meta.filename.as_deref().unwrap_or_default();
                if !name.to_lowercase().contains(&query) {
                    continue;
                }
                found += 1;
                if after.is_some_and(|after| content.place() <= after) {
                    continue;
                }
            }
            if page.len() < limit {
                page.push((content, meta));
            } else {
                more = true;
                if !searched {
                    break;
                }
            }
        }
        drop(metas);

        let next = page
            .last()
            .filter(|_| more)
            .map(|(content, _)| cursor_of(content));
        let chats = self
            .chats_of(&user, page.iter().map(|(content, _)| *content))
            .await?;
        Ok(MyFilesPage {
            files: page
                .into_iter()
                .map(|(content, meta)| my_file(content, meta, &chats))
                .collect(),
            next,
            total: if searched { found } else { total },
            total_bytes,
            truncated,
        })
    }

    /// The chats that the listed contents name, each read once.
    async fn chats_of(
        &self,
        user: &UserId,
        contents: impl Iterator<Item = &Content>,
    ) -> Result<BTreeMap<ThreadId, MyFileChat>, AppError> {
        let threads: BTreeSet<ThreadId> = contents
            .flat_map(|content| content.kept.iter().take(MY_FILE_CHATS))
            .map(|file| file.key.thread())
            .collect();
        futures::stream::iter(threads)
            .map(|thread| async move {
                let record = self.ports.store().get_thread(None, thread).await?;
                let own = record.filter(|record| record.owner == *user);
                let chat = MyFileChat {
                    thread,
                    temporary: own.as_ref().is_some_and(|record| record.temporary),
                    title: own.map(|record| record.title),
                };
                Ok::<_, AppError>((thread, chat))
            })
            .buffer_unordered(AT_ONCE)
            .try_collect()
            .await
    }

    /// Removes the file `sha256` of the caller in every chat that holds it, with what the document service keeps of it. Needs
    /// `thread.write`. Answers how many chats held it; removing what is not there is `Ok(0)`.
    ///
    /// The messages that name it stay as they are. An agent is then told that it is not available any more.
    ///
    /// # Errors
    /// [`AppError::Forbidden`], also for an API key; [`AppError::Invalid`] for a hash that is not one;
    /// [`AppError::Attachment`] for a deployment with no store; [`AppError::Artifacts`] and [`AppError::Store`] when a part
    /// of it could not be removed: what is left is found again, so the caller asks once more.
    pub async fn delete_my_file(
        &self,
        who: &impl Requester,
        sha256: &str,
    ) -> Result<u64, AppError> {
        let user = self.keeper(who, Permission::ThreadWrite)?;
        let held = self.keys_of(&user, sha256).await?;
        futures::stream::iter(held.iter().map(Ok))
            .try_for_each_concurrent(AT_ONCE, |key| self.take_away(key))
            .await?;
        Ok(held.len() as u64)
    }

    /// The files of `owner`'s chat `thread` that took the place of another one, the newest first: all, or only those kept at
    /// `since` or later.
    ///
    /// For callers inside the orchestrator: there is no check of a person.
    pub(crate) async fn newer_versions(
        &self,
        owner: &UserId,
        thread: ThreadId,
        since: Option<Timestamp>,
    ) -> Result<Vec<NewerVersion>, AppError> {
        let files = self.ports.files();
        let mut kept = match files.list_account(&account_of(owner), Some(thread)).await {
            Ok(kept) => kept,
            Err(ArtifactError::NotConfigured) => return Ok(Vec::new()),
            Err(error) => return Err(port_error(error)),
        };
        kept.retain(|file| since.is_none_or(|since| file.kept_at.is_some_and(|at| at >= since)));
        kept.sort_by_key(|file| Reverse(file.kept_at));
        futures::stream::iter(kept.into_iter().take(NEWER_LOOKED_AT))
            .map(|file| async move {
                let meta = files.head(&file.key).await.map_err(port_error)?;
                let newer = meta.and_then(|meta| {
                    Some(NewerVersion {
                        first: meta.replaces_hex()?,
                        id: *file.key.id(),
                        meta,
                    })
                });
                Ok::<_, AppError>(newer)
            })
            .buffered(AT_ONCE)
            .try_filter_map(|newer| std::future::ready(Ok(newer)))
            .try_collect()
            .await
    }

    /// Every key of the caller's file `sha256`, one for each chat.
    async fn keys_of(&self, user: &UserId, sha256: &str) -> Result<Vec<PersonFileKey>, AppError> {
        let wanted = ArtifactMeta::hash_of_hex(sha256).ok_or_else(|| {
            AppError::Invalid("a file's hash is 64 lowercase hexadecimal digits".to_owned())
        })?;
        let listed = self
            .ports
            .files()
            .list_account(&account_of(user), None)
            .await
            .map_err(port_error)?;
        Ok(listed
            .into_iter()
            .map(|file| file.key)
            .filter(|key| key.id().sha256() == &wanted)
            .collect())
    }

    /// Removes one object, and what the document service has of its chat. The service goes first: when it is away the file
    /// stays, is listed again, and the caller can try again. A second time afterwards, because an agent that read the
    /// documents in between had the file handed over again.
    async fn take_away(&self, key: &PersonFileKey) -> Result<(), AppError> {
        self.forget_documents(key.thread()).await?;
        self.ports.files().delete(key).await.map_err(port_error)?;
        self.forget_documents(key.thread()).await
    }

    /// Puts the caller's file `with` in the place of their file `sha256`, in every chat that holds that one. `with` was
    /// uploaded before, to any chat of the caller ([`store_person_file`](Self::store_person_file)). Needs `thread.write`.
    ///
    /// From then on the agents of those chats read the newer version, and the next message of each chat tells its agent so.
    /// Asked again after a failure it goes on where it stopped.
    ///
    /// # Errors
    /// [`AppError::Forbidden`], also for an API key; [`AppError::Invalid`] for a hash that is not one and for a file that
    /// would replace itself; [`AppError::NotFound`] when either file is not the caller's; [`AppError::Unprocessable`] when
    /// one is, say, a picture and the other a document; [`AppError::Attachment`] for a deployment with no store;
    /// [`AppError::Artifacts`] and [`AppError::Store`].
    pub async fn replace_my_file(
        &self,
        who: &impl Requester,
        sha256: &str,
        with: FileId,
    ) -> Result<MyFile, AppError> {
        let user = self.keeper(who, Permission::ThreadWrite)?;
        let held = self.keys_of(&user, sha256).await?;
        let Some(first) = held.first() else {
            return Err(AppError::NotFound);
        };
        if first.id().sha256() == with.sha256() {
            return Err(AppError::Invalid(
                "the newer version is the same file".to_owned(),
            ));
        }
        let files = self.ports.files();
        let source = key_of(&user, with.thread(), &with.sha256_hex())?;
        let (new, bytes) = files
            .get(&source, self.attachment_limit())
            .await
            .map_err(port_error)?
            .ok_or(AppError::NotFound)?;
        let old = files
            .head(first)
            .await
            .map_err(port_error)?
            .ok_or(AppError::NotFound)?;
        let sorts = (
            sort_of(&old.media_type, old.filename.as_deref()),
            sort_of(&new.media_type, new.filename.as_deref()),
        );
        if sorts.0 != sorts.1 {
            return Err(AppError::Unprocessable(format!(
                "a {} is replaced by a {}, not by a {}",
                sorts.0, sorts.0, sorts.1
            )));
        }
        // One chat at a time: each is whole before the next, and the bytes are held once.
        for key in &held {
            let Some(old) = files.head(key).await.map_err(port_error)? else {
                continue;
            };
            let first = old.replaces.unwrap_or(*key.id().sha256());
            let to = PersonFileKey::new(
                key.account().clone(),
                FileId::new(key.thread(), *with.sha256()),
            );
            files
                .put(&to, bytes.clone(), &new.clone().replacing(Some(first)))
                .await
                .map_err(port_error)?;
            self.take_away(key).await?;
        }
        let content = self
            .contents_of(&user)
            .await?
            .into_iter()
            .find(|content| &content.sha256 == with.sha256())
            .ok_or(AppError::NotFound)?;
        let chats = self.chats_of(&user, std::iter::once(&content)).await?;
        Ok(my_file(&content, new, &chats))
    }
}

fn my_file(
    content: &Content,
    meta: ArtifactMeta,
    chats: &BTreeMap<ThreadId, MyFileChat>,
) -> MyFile {
    MyFile {
        sha256: content.sha256_hex(),
        size: meta.size,
        media_type: meta.media_type,
        filename: meta.filename,
        kept_at: content.kept_at(),
        chats: content
            .kept
            .iter()
            .take(MY_FILE_CHATS)
            .filter_map(|file| chats.get(&file.key.thread()).cloned())
            .collect(),
        chat_count: content.kept.len() as u64,
    }
}
