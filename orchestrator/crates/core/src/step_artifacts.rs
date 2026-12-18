//! The two artifacts the steps view reads: `files_changed`, the files a run changed, and `sources`,
//! what an answer cites (`docs/api/steps-v1/artifacts.md`).
//!
//! Both are agent output, so both are read strictly and cut to bounds, and an entry that breaks a
//! rule is left out, the rest standing. An artifact with nothing usable in it is not read at all:
//! it stays the ordinary file it was sent as ([`Recognised::Other`](crate::Recognised)). The gate
//! has no opinion on either, so neither is ever `Malformed`. Pure.

use serde_json::{Map, Value};

use crate::gate::MAX_URL_BYTES;

/// The most files a `files_changed` artifact lists; the others are counted in
/// [`FilesChanged::more`].
pub const MAX_CHANGED_FILES: usize = 200;
/// The longest path of a changed file, in bytes.
pub const MAX_CHANGED_PATH_BYTES: usize = 1024;
/// The most sources an answer lists.
pub const MAX_SOURCES: usize = 20;
/// The longest title of a source, in bytes; a longer one is cut.
pub const MAX_SOURCE_TITLE_BYTES: usize = 300;
/// The longest snippet of a source, in bytes; a longer one is cut.
pub const MAX_SOURCE_SNIPPET_BYTES: usize = 500;
/// The longest id of the message a `sources` artifact is for, in bytes.
pub const MAX_SOURCE_MESSAGE_ID_BYTES: usize = 128;

/// What happened to a changed file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileStatus {
    /// The run made it.
    Added,
    /// The run changed it.
    Modified,
    /// The run removed it.
    Deleted,
    /// The run moved it (see [`ChangedFile::from`]).
    Renamed,
}

impl FileStatus {
    /// The word on the wire.
    pub fn as_str(self) -> &'static str {
        match self {
            FileStatus::Added => "added",
            FileStatus::Modified => "modified",
            FileStatus::Deleted => "deleted",
            FileStatus::Renamed => "renamed",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        match word {
            "added" => Some(FileStatus::Added),
            "modified" => Some(FileStatus::Modified),
            "deleted" => Some(FileStatus::Deleted),
            "renamed" => Some(FileStatus::Renamed),
            _ => None,
        }
    }
}

/// One file a run changed. `path` and `from` are an agent's words: untrusted text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    /// Where the file is in the repository now.
    pub path: String,
    /// What happened to it, when the agent said.
    pub status: Option<FileStatus>,
    /// Lines added, when the agent counted them.
    pub added: Option<u32>,
    /// Lines removed, when the agent counted them.
    pub removed: Option<u32>,
    /// Where a renamed file was, when the agent said.
    pub from: Option<String>,
}

/// The files a run changed, as the `files_changed` artifact lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilesChanged {
    /// At most [`MAX_CHANGED_FILES`], in the agent's order.
    pub files: Vec<ChangedFile>,
    /// The files the run changed that are not listed: what the agent said it left out, and what the
    /// cut left out.
    pub more: u32,
}

/// One source an answer cites. `title` and `snippet` are an agent's words: untrusted text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRef {
    /// Where it is: an `https` link a client may open.
    pub url: String,
    /// Its title, trimmed, at most [`MAX_SOURCE_TITLE_BYTES`].
    pub title: Option<String>,
    /// The words that were used, trimmed, at most [`MAX_SOURCE_SNIPPET_BYTES`].
    pub snippet: Option<String>,
}

/// The sources of one answer, as the `sources` artifact lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageSources {
    /// The message the sources are for, by the id the agent gave it (the `messageId` of the
    /// agent's message in the log).
    pub message_id: String,
    /// At most [`MAX_SOURCES`], in the agent's order.
    pub sources: Vec<SourceRef>,
}

fn object(text: Option<&str>) -> Option<Map<String, Value>> {
    match serde_json::from_str::<Value>(text?).ok()? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

/// A count: a whole number that fits, else none.
fn count(value: Option<&Value>) -> Option<u32> {
    u32::try_from(value?.as_u64()?).ok()
}

/// A path the way git and the screen can hold it: not empty, within bounds, no control character
/// (a NUL or a line break would break the line that shows it).
fn path_of(value: Option<&Value>) -> Option<String> {
    let path = value?.as_str()?;
    (!path.is_empty()
        && path.len() <= MAX_CHANGED_PATH_BYTES
        && !path.chars().any(char::is_control))
    .then(|| path.to_owned())
}

/// `files_changed {files: [{path, status?, added?, removed?, from?}], more?}`: the files a run
/// changed. An entry that is not an object with a usable `path` is left out; a `status` that is
/// not one of the four words, and a count that is not a whole non-negative number, are dropped and
/// the entry stays. `None` when nothing is listed. Pure.
pub fn recognise_files_changed(name: &str, text: Option<&str>) -> Option<FilesChanged> {
    if name != "files_changed" {
        return None;
    }
    let object = object(text)?;
    let entries = object.get("files")?.as_array()?;
    let mut files = Vec::new();
    let mut cut = 0_usize;
    for entry in entries {
        let Some(entry) = entry.as_object() else {
            continue;
        };
        let Some(path) = path_of(entry.get("path")) else {
            continue;
        };
        if files.len() == MAX_CHANGED_FILES {
            cut += 1;
            continue;
        }
        files.push(ChangedFile {
            path,
            status: entry
                .get("status")
                .and_then(Value::as_str)
                .and_then(FileStatus::parse),
            added: count(entry.get("added")),
            removed: count(entry.get("removed")),
            from: path_of(entry.get("from")),
        });
    }
    if files.is_empty() {
        return None;
    }
    let said = count(object.get("more")).unwrap_or(0);
    let more = said.saturating_add(u32::try_from(cut).unwrap_or(u32::MAX));
    Some(FilesChanged { files, more })
}

/// An `https` link of at most [`MAX_URL_BYTES`], with no space, control character or backslash,
/// whose authority is a non-empty host without user information.
fn link_of(value: Option<&Value>) -> Option<String> {
    let url = value?.as_str()?;
    let authority = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split(['/', '?', '#']).next())?;
    let plausible = url.len() <= MAX_URL_BYTES
        && !authority.is_empty()
        && !authority.contains('@')
        && !url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\');
    plausible.then(|| url.to_owned())
}

/// `text` trimmed and cut at `max` bytes on a character boundary; none when nothing is left.
fn words(value: Option<&Value>, max: usize) -> Option<String> {
    let text = value?.as_str()?.trim();
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let cut = text.get(..end)?;
    (!cut.is_empty()).then(|| cut.to_owned())
}

/// `sources {messageId, sources: [{url, title?, snippet?}]}`: what the answer `messageId` cites.
/// An entry without an `https` link of the kind [`MAX_URL_BYTES`] allows is left out, a title and
/// a snippet are trimmed and cut. `None` without a usable `messageId` (at most
/// [`MAX_SOURCE_MESSAGE_ID_BYTES`]) or without a usable source. Pure.
pub fn recognise_sources(name: &str, text: Option<&str>) -> Option<MessageSources> {
    if name != "sources" {
        return None;
    }
    let object = object(text)?;
    let message_id = object.get("messageId")?.as_str()?;
    if message_id.is_empty() || message_id.len() > MAX_SOURCE_MESSAGE_ID_BYTES {
        return None;
    }
    let sources: Vec<SourceRef> = object
        .get("sources")?
        .as_array()?
        .iter()
        .filter_map(|entry| {
            let entry = entry.as_object()?;
            Some(SourceRef {
                url: link_of(entry.get("url"))?,
                title: words(entry.get("title"), MAX_SOURCE_TITLE_BYTES),
                snippet: words(entry.get("snippet"), MAX_SOURCE_SNIPPET_BYTES),
            })
        })
        .take(MAX_SOURCES)
        .collect();
    if sources.is_empty() {
        return None;
    }
    Some(MessageSources {
        message_id: message_id.to_owned(),
        sources,
    })
}
