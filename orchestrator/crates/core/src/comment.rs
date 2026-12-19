//! Comments and pins on a thread: the pure rules.
//!
//! A comment is a note on one message of a thread, or on one place of a file the thread holds. A comment
//! with no `parent` opens a thread of comments; a reply names the comment that opened it, and replies to a
//! reply are not allowed, so a thread of comments is two levels deep. The whole thread of comments is
//! open or resolved together. A pin marks a message or a comment, at most [`MAX_PINS`] a thread.
//!
//! What lives here: the bounds, the check of an anchor and of a text, and **who may do what**
//! ([`may_comment`], [`may_delete`]). What does not: the rows (`orch-ports`' `CommentStore`) and the
//! writing of the event that tells the stream a comment changed (`orch-app`).
//!
//! # Who may
//!
//! The thread's owner, always. Agents the thread runs: on a team thread each member, by member name; on
//! any other thread the agent the thread targets. Nobody else, a shared reader included: a comment can
//! make an agent act, and an agent acts for the owner. A comment is deleted by its author, and the owner
//! deletes any comment of the thread (an agent's included).
//!
//! # No text in the log
//!
//! The event of a change ([`CommentChangedData`]) carries ids and counts, never the text: a comment is
//! deleted for good, and the log is not. A client that sees the `vymalo.comment` activity reads the
//! comments again (`listComments`).

use serde::{Deserialize, Serialize};

use crate::ids::UserId;

/// The most pins a thread holds, for messages and comments together.
pub const MAX_PINS: usize = 20;
/// The most comments a thread holds, replies included.
pub const MAX_COMMENTS: usize = 1_000;
/// The longest text of a comment, in bytes.
pub const MAX_COMMENT_BYTES: usize = 16 * 1024;
/// The longest id of a message, a comment or a member, in characters.
pub const MAX_ID_CHARS: usize = 200;
/// The longest place of a file anchor, as JSON text, in bytes.
pub const MAX_PLACE_BYTES: usize = 2 * 1024;
/// The most comments one listing holds.
pub const COMMENT_PAGE: u32 = 100;

/// Why a comment, an anchor or a pin was refused. Each is the caller's to act on; none holds a word of
/// the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CommentRefusal {
    /// The text is empty or only white space.
    #[error("a comment has some text")]
    BlankText,
    /// The text is over [`MAX_COMMENT_BYTES`].
    #[error("a comment is at most 16 KiB")]
    TextTooLong,
    /// The anchor names no message, or an id that is not one.
    #[error("the anchor names a message")]
    BadMessage,
    /// `start` and `end` are not both given, or `start` is after `end`.
    #[error("start and end are given together, and start is not after end")]
    BadRange,
    /// `file` is not a lowercase sha-256, or `place` is not a JSON object within the bound.
    #[error("file is a sha-256 and place is a small JSON object")]
    BadFile,
}

fn plain_id(id: &str) -> bool {
    let n = id.chars().count();
    (1..=MAX_ID_CHARS).contains(&n) && !id.chars().any(char::is_control)
}

/// The text of a comment: not blank, at most [`MAX_COMMENT_BYTES`].
///
/// # Errors
/// [`CommentRefusal::BlankText`], [`CommentRefusal::TextTooLong`].
pub fn check_text(text: &str) -> Result<(), CommentRefusal> {
    if text.trim().is_empty() {
        return Err(CommentRefusal::BlankText);
    }
    if text.len() > MAX_COMMENT_BYTES {
        return Err(CommentRefusal::TextTooLong);
    }
    Ok(())
}

/// Where a comment sits: a message, a span of it, and optionally a place of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentAnchor {
    /// The message, in the id the thread's stream gives it.
    pub message_id: String,
    /// The first character of the span, counted in Unicode scalar values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u32>,
    /// One past the last character of the span.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<u32>,
    /// The file the place is in: its sha-256, lowercase hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The place in that file, as the tab of its kind says it (a cell, a page and a rectangle, a
    /// selector): a JSON object the orchestrator keeps and does not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<serde_json::Value>,
}

impl CommentAnchor {
    /// The anchor's own rules; whether the message or the file is the thread's is the caller's to read.
    ///
    /// # Errors
    /// [`CommentRefusal::BadMessage`], [`CommentRefusal::BadRange`], [`CommentRefusal::BadFile`].
    pub fn check(&self) -> Result<(), CommentRefusal> {
        if !plain_id(&self.message_id) {
            return Err(CommentRefusal::BadMessage);
        }
        match (self.start, self.end) {
            (None, None) => {}
            (Some(start), Some(end)) if start <= end => {}
            _ => return Err(CommentRefusal::BadRange),
        }
        if let Some(file) = &self.file
            && !(file.len() == 64 && file.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        {
            return Err(CommentRefusal::BadFile);
        }
        if let Some(place) = &self.place {
            let small = place.is_object() && place.to_string().len() <= MAX_PLACE_BYTES;
            if !small || self.file.is_none() {
                return Err(CommentRefusal::BadFile);
            }
        }
        Ok(())
    }
}

/// Who wrote a comment, or who asks to change one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Commenter {
    /// A person, by their key.
    Person(UserId),
    /// An agent the thread runs: the member's name on a team thread, the agent's id on another.
    Agent(String),
}

impl Commenter {
    /// The name a comment shows: the person's key, or the agent's name.
    pub fn name(&self) -> String {
        match self {
            Commenter::Person(user) => user.to_string(),
            Commenter::Agent(name) => name.clone(),
        }
    }
}

/// What the policy knows of the thread.
#[derive(Debug, Clone, Copy)]
pub struct CommentScope<'a> {
    /// The thread's owner.
    pub owner: &'a UserId,
    /// The agent the thread targets.
    pub target_agent: &'a str,
    /// The names of the members of the team, when the thread is a team's.
    pub team: Option<&'a [&'a str]>,
}

/// Whether `who` may comment on, resolve or pin in the thread.
pub fn may_comment(scope: &CommentScope<'_>, who: &Commenter) -> bool {
    match who {
        Commenter::Person(user) => user == scope.owner,
        Commenter::Agent(name) => match scope.team {
            Some(members) => members.contains(&name.as_str()),
            None => name == scope.target_agent,
        },
    }
}

/// Whether `who` may delete a comment that `author` wrote: its author, and the thread's owner.
pub fn may_delete(scope: &CommentScope<'_>, who: &Commenter, author: &Commenter) -> bool {
    may_comment(scope, who)
        && (who == author || matches!(who, Commenter::Person(user) if user == scope.owner))
}

/// What happened to a comment, for the stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentChange {
    /// A comment or a reply was written.
    Created,
    /// The thread of comments was closed.
    Resolved,
    /// The thread of comments was opened again.
    Reopened,
    /// A comment, or a whole thread of comments, was deleted.
    Deleted,
}

impl CommentChange {
    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            CommentChange::Created => "created",
            CommentChange::Resolved => "resolved",
            CommentChange::Reopened => "reopened",
            CommentChange::Deleted => "deleted",
        }
    }
}

/// Data of `comment_changed`: ids and counts only, never the text (see the module's notes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentChangedData {
    /// The comment that opened the thread of comments: the activity's id.
    pub root: String,
    /// The comment this change is about.
    pub comment: String,
    /// What happened.
    pub change: CommentChange,
    /// The message the thread of comments is anchored to.
    pub message_id: String,
    /// How many replies the thread of comments holds now.
    pub replies: u32,
    /// Whether the thread of comments is resolved now.
    pub resolved: bool,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn anchor() -> CommentAnchor {
        CommentAnchor {
            message_id: "m-1".to_owned(),
            start: None,
            end: None,
            file: None,
            place: None,
        }
    }

    #[test]
    fn a_text_is_not_blank_and_not_over_the_bound() {
        assert_eq!(check_text("  \n"), Err(CommentRefusal::BlankText));
        assert!(check_text("looks right").is_ok());
        assert!(check_text(&"x".repeat(MAX_COMMENT_BYTES)).is_ok());
        assert_eq!(
            check_text(&"x".repeat(MAX_COMMENT_BYTES + 1)),
            Err(CommentRefusal::TextTooLong)
        );
    }

    #[test]
    fn an_anchor_names_a_message_and_a_span_that_is_whole() {
        assert!(anchor().check().is_ok());
        let mut a = anchor();
        a.message_id = String::new();
        assert_eq!(a.check(), Err(CommentRefusal::BadMessage));
        a.message_id = "a\nb".to_owned();
        assert_eq!(a.check(), Err(CommentRefusal::BadMessage));
        let mut a = anchor();
        a.start = Some(3);
        assert_eq!(a.check(), Err(CommentRefusal::BadRange));
        a.end = Some(2);
        assert_eq!(a.check(), Err(CommentRefusal::BadRange));
        a.end = Some(3);
        assert!(a.check().is_ok());
    }

    #[test]
    fn a_file_is_a_sha_and_a_place_needs_one() {
        let mut a = anchor();
        a.file = Some("A".repeat(64));
        assert_eq!(a.check(), Err(CommentRefusal::BadFile));
        a.file = Some("a".repeat(64));
        assert!(a.check().is_ok());
        a.place = Some(serde_json::json!({"sheet": "S", "cell": "B2"}));
        assert!(a.check().is_ok());
        a.place = Some(serde_json::json!([1]));
        assert_eq!(a.check(), Err(CommentRefusal::BadFile));
        a.place = Some(serde_json::json!({"q": "x".repeat(MAX_PLACE_BYTES)}));
        assert_eq!(a.check(), Err(CommentRefusal::BadFile));
        let mut b = anchor();
        b.place = Some(serde_json::json!({"x": 1}));
        assert_eq!(b.check(), Err(CommentRefusal::BadFile), "no file, no place");
    }

    #[test]
    fn the_owner_and_the_agents_of_the_thread_may_comment_and_nobody_else() {
        let owner = UserId::new("alice@example.com");
        let alone = CommentScope {
            owner: &owner,
            target_agent: "coder",
            team: None,
        };
        let person = |s: &str| Commenter::Person(UserId::new(s));
        let agent = |s: &str| Commenter::Agent(s.to_owned());
        assert!(may_comment(&alone, &person("alice@example.com")));
        assert!(!may_comment(&alone, &person("bob@example.com")));
        assert!(may_comment(&alone, &agent("coder")));
        assert!(!may_comment(&alone, &agent("other")));
        let members = ["lead", "reviewer"];
        let team = CommentScope {
            team: Some(&members),
            ..alone
        };
        assert!(may_comment(&team, &agent("reviewer")));
        // on a team thread the target agent is not a member by that name
        assert!(!may_comment(&team, &agent("coder")));
        assert!(may_comment(&team, &person("alice@example.com")));
        assert!(!may_comment(&team, &person("bob@example.com")));
    }

    #[test]
    fn an_author_deletes_their_own_and_the_owner_deletes_any() {
        let owner = UserId::new("alice@example.com");
        let scope = CommentScope {
            owner: &owner,
            target_agent: "coder",
            team: None,
        };
        let alice = Commenter::Person(owner.clone());
        let bot = Commenter::Agent("coder".to_owned());
        assert!(may_delete(&scope, &bot, &bot));
        assert!(may_delete(&scope, &alice, &alice));
        assert!(
            may_delete(&scope, &alice, &bot),
            "the owner may delete an agent's"
        );
        assert!(
            !may_delete(&scope, &bot, &alice),
            "an agent may not delete the owner's"
        );
        let bob = Commenter::Person(UserId::new("bob@example.com"));
        assert!(!may_delete(&scope, &bob, &bob), "a stranger has no say");
    }

    #[test]
    fn the_event_of_a_change_holds_no_text() {
        let data = CommentChangedData {
            root: "r".into(),
            comment: "c".into(),
            change: CommentChange::Created,
            message_id: "m".into(),
            replies: 2,
            resolved: false,
        };
        let json = serde_json::to_value(&data).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"root": "r", "comment": "c", "change": "created", "messageId": "m", "replies": 2, "resolved": false})
        );
        assert_eq!(
            serde_json::from_value::<CommentChangedData>(json).unwrap(),
            data
        );
    }
}
