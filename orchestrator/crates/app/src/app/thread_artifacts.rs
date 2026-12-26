//! The files of a thread, by name, with their versions (`listThreadArtifacts`,
//! `docs/api/artifact-versions-v1.md`).
//!
//! An agent that keeps revising a file hands it over again under the same name. The log already says so,
//! one `artifact` event each; nothing is stored for this read. [`fold_artifacts`] groups the events by name
//! and numbers the versions in the order of the log. The same content handed over twice in a row under one
//! name is one version, because the page would show two identical ones.

use orch_authz::Permission;
use orch_core::{Event, EventBody, EventKind, ThreadId};
use orch_ports::{Ports, ThreadStore};

use super::App;
use crate::{AppError, Requester};

/// The most `artifact` events one read looks at: the newest. A thread with more says `truncated`.
pub const ARTIFACT_LIST_WINDOW: u32 = 1000;

/// One version of a thread's artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadArtifactVersion {
    /// 1 for the oldest version read, then one more each.
    pub version: u32,
    /// The event of the log that handed this content over.
    pub seq: i64,
    /// When, as RFC 3339 text.
    pub at: String,
    /// The content's hash, 64 lowercase hexadecimal digits.
    pub sha256: String,
    /// The size in bytes.
    pub size: u64,
    /// The type the store sniffed; `application/octet-stream` when the event gave none.
    pub media_type: String,
    /// The file's name as the agent gave it, cleaned.
    pub filename: Option<String>,
}

/// The files an agent handed over under one name, oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadArtifact {
    /// The artifact's name.
    pub name: String,
    /// Its versions, oldest first. Never empty.
    pub versions: Vec<ThreadArtifactVersion>,
}

/// What a thread's log says about its artifacts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadArtifacts {
    /// The artifacts, the one revised last first.
    pub artifacts: Vec<ThreadArtifact>,
    /// The log holds older `artifact` events than were read.
    pub truncated: bool,
    /// The retention sweep erased the files of this thread for age.
    pub files_erased: bool,
}

/// Groups `events` (oldest first) by artifact name. Only an artifact that carries a file is listed:
/// a link or a text has no version to open. A file handed over again with the content it already had
/// last is not a new version.
#[must_use]
pub fn fold_artifacts(events: &[Event]) -> Vec<ThreadArtifact> {
    let mut artifacts: Vec<ThreadArtifact> = Vec::new();
    for event in events {
        let EventBody::Artifact(data) = &event.body else {
            continue;
        };
        let Some(file) = &data.file else { continue };
        let at = event.at.to_string();
        let index = match artifacts.iter().position(|a| a.name == data.name) {
            Some(i) => i,
            None => {
                artifacts.push(ThreadArtifact {
                    name: data.name.clone(),
                    versions: Vec::new(),
                });
                artifacts.len() - 1
            }
        };
        let entry = &mut artifacts[index];
        if entry
            .versions
            .last()
            .is_some_and(|v| v.sha256 == file.sha256)
        {
            continue;
        }
        let version = u32::try_from(entry.versions.len() + 1).unwrap_or(u32::MAX);
        entry.versions.push(ThreadArtifactVersion {
            version,
            seq: event.seq,
            at,
            sha256: file.sha256.clone(),
            size: file.size,
            media_type: data
                .mime_type
                .clone()
                .unwrap_or_else(|| "application/octet-stream".to_owned()),
            filename: file.filename.clone(),
        });
    }
    artifacts.sort_by_key(|a| std::cmp::Reverse(a.versions.last().map_or(0, |v| v.seq)));
    artifacts
}

impl<P: Ports> App<P> {
    /// The artifacts of one of the caller's threads, by name, each with its versions
    /// ([`fold_artifacts`]). One bounded read of the newest [`ARTIFACT_LIST_WINDOW`] `artifact` events.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] for roles without `artifact.read`; [`AppError::NotFound`] for a thread
    /// that is not the caller's (ADR 0039); [`AppError::Store`] when the store fails.
    pub async fn thread_artifacts(
        &self,
        who: &impl Requester,
        thread: ThreadId,
    ) -> Result<ThreadArtifacts, AppError> {
        let access = self.access(who);
        if !access.has(Permission::ArtifactRead) {
            return Err(AppError::missing_permission(Permission::ArtifactRead));
        }
        let record = self
            .ports
            .store()
            .get_thread(None, thread)
            .await?
            .ok_or(AppError::NotFound)?;
        self.readable(&access, Permission::ArtifactRead, record)
            .await?;
        let store = self.ports.store();
        let mut newest_first = store
            .latest_events(thread, EventKind::Artifact, ARTIFACT_LIST_WINDOW + 1)
            .await?;
        let truncated = newest_first.len() > ARTIFACT_LIST_WINDOW as usize;
        newest_first.truncate(ARTIFACT_LIST_WINDOW as usize);
        newest_first.reverse();
        Ok(ThreadArtifacts {
            artifacts: fold_artifacts(&newest_first),
            truncated,
            files_erased: store.files_erased(thread).await?,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use jiff::Timestamp;
    use orch_core::{Actor, AgentId, ArtifactData, FileRef};
    use uuid::Uuid;

    use super::*;

    fn artifact(seq: i64, name: &str, sha: char, with_file: bool) -> Event {
        Event {
            seq,
            thread_id: ThreadId(Uuid::from_u128(1)),
            at: Timestamp::from_second(1_790_000_000 + seq).unwrap(),
            actor: Actor::agent(&AgentId::new("coder"), None),
            body: EventBody::Artifact(ArtifactData {
                name: name.into(),
                mime_type: Some("text/plain".into()),
                uri: None,
                text: None,
                file: with_file.then(|| FileRef {
                    sha256: sha.to_string().repeat(64),
                    size: u64::try_from(seq).unwrap(),
                    filename: Some(name.into()),
                }),
            }),
        }
    }

    #[test]
    fn a_name_handed_over_again_is_one_artifact_with_numbered_versions() {
        let log = [
            artifact(1, "a.md", 'a', true),
            artifact(2, "b.md", 'b', true),
            artifact(3, "a.md", 'c', true),
        ];
        let folded = fold_artifacts(&log);
        let names: Vec<_> = folded.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["a.md", "b.md"], "the one revised last comes first");
        let versions: Vec<_> = folded[0]
            .versions
            .iter()
            .map(|v| (v.version, v.seq, v.sha256.chars().next().unwrap()))
            .collect();
        assert_eq!(versions, [(1, 1, 'a'), (2, 3, 'c')]);
        assert_eq!(folded[1].versions.len(), 1);
    }

    #[test]
    fn the_same_content_twice_in_a_row_is_one_version_but_a_return_to_it_is_a_new_one() {
        let log = [
            artifact(1, "a.md", 'a', true),
            artifact(2, "a.md", 'a', true),
            artifact(3, "a.md", 'b', true),
            artifact(4, "a.md", 'a', true),
        ];
        let folded = fold_artifacts(&log);
        let seqs: Vec<_> = folded[0].versions.iter().map(|v| v.seq).collect();
        assert_eq!(seqs, [1, 3, 4]);
    }

    #[test]
    fn an_artifact_with_no_file_is_not_listed() {
        let log = [
            artifact(1, "pr", 'a', false),
            artifact(2, "a.md", 'a', true),
        ];
        let folded = fold_artifacts(&log);
        assert_eq!(folded.len(), 1);
        assert_eq!(folded[0].name, "a.md");
    }

    #[test]
    fn a_log_with_no_artifact_folds_to_nothing() {
        assert!(fold_artifacts(&[]).is_empty());
    }
}
