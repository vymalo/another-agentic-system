//! Comments and pins on a thread: `createComment`, `listComments`, `resolveComment`, `deleteComment`,
//! `pinMessage`, `listPins`, and the same acts for an agent the thread runs (`comment.*` tools).
//!
//! # Who may
//!
//! The thread's **owner**, and the agents the thread runs ([`orch_core::may_comment`]): on a team thread
//! each member by its name, on any other thread the agent it targets. A shared reader is nobody: another
//! person's thread is a 404. A comment is deleted by its author, and the owner deletes any of the thread.
//!
//! # What is written
//!
//! The rows are the store's ([`CommentStore`]). Each change also writes one `comment_changed` event with
//! ids and counts and **no text**, under the key `comment:<change>:<id>:<seq>`, so the stream says it
//! (`vymalo.comment`) and a comment deleted for good is not in the log. The text appears in no log line.
//!
//! # The order of the checks
//!
//! The thread (404), the policy (404 for a person who is not the owner, 403 for an agent that is none of
//! the thread's), the text (422), the anchor's rules (422 `bad_anchor`), the anchor's message or file
//! (404 for one the thread does not hold), then the store: a reply to nothing or to a reply is 422
//! `bad_anchor`, a thread of 1,000 comments is 409 `comment_limit`, a thread of 20 pins 409 `pin_limit`.

use orch_core::{
    Actor, AgentId, CommentAnchor, CommentChange, CommentChangedData, CommentRefusal, CommentScope,
    Commenter, EventBody, EventKind, Input, ThreadId, ThreadRecord, check_text, may_comment,
    may_delete,
};
use orch_ports::{
    COMMENT_LIMIT, COMMENT_PARENT_IS_REPLY, COMMENT_PARENT_MISSING, Clock as _, Comment,
    CommentState, CommentStore as _, IdGen as _, PIN_LIMIT, PIN_TARGET_MISSING, Pin, PinKind,
    Pinned, Ports, StoreError, ThreadStore as _,
};
use uuid::Uuid;

use super::{App, ApplyOutcome};
use crate::{AppError, Requester};

/// How many events one read of a kind takes.
const PAGE: u32 = 500;

/// What a person (or an agent) writes: where, what, and which thread of comments it answers.
#[derive(Clone)]
pub struct NewComment {
    /// Where it sits.
    pub anchor: CommentAnchor,
    /// The text.
    pub text: String,
    /// The comment that opened the thread of comments, for a reply.
    pub parent_id: Option<Uuid>,
}

impl std::fmt::Debug for NewComment {
    // the text is the person's: it appears in no log line
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewComment")
            .field("parent_id", &self.parent_id)
            .finish_non_exhaustive()
    }
}

/// A page of comments: oldest first, and the cursor of the next page when there is one.
#[derive(Debug, Clone)]
pub struct CommentPage {
    /// The comments.
    pub items: Vec<Comment>,
    /// Pass it back as the cursor for the next page; `None` at the end.
    pub next_cursor: Option<String>,
}

/// What a change says on the stream: the thread of comments, the comment, and how many replies it has.
struct Said<'a> {
    change: CommentChange,
    root: &'a Comment,
    comment: Uuid,
    replies: u32,
    seq: i64,
}

/// What a pin write did.
#[derive(Debug, Clone)]
pub struct PinChange {
    /// What the pin marks.
    pub kind: PinKind,
    /// The message id, or the comment's id.
    pub target: String,
    /// Whether it is pinned now.
    pub pinned: bool,
}

fn refusal(why: CommentRefusal) -> AppError {
    match why {
        CommentRefusal::BlankText | CommentRefusal::TextTooLong => {
            AppError::Unprocessable(why.to_string())
        }
        CommentRefusal::BadMessage | CommentRefusal::BadRange | CommentRefusal::BadFile => {
            AppError::arrangement_with("bad_anchor", why.to_string())
        }
    }
}

fn store_refusal(error: StoreError) -> AppError {
    match error {
        StoreError::NotFound => AppError::NotFound,
        StoreError::Refused(COMMENT_PARENT_MISSING) => AppError::arrangement_with(
            "bad_anchor",
            "the comment it answers is not one of this thread".to_owned(),
        ),
        StoreError::Refused(COMMENT_PARENT_IS_REPLY) => AppError::arrangement_with(
            "bad_anchor",
            "a reply answers the comment that opened the thread of comments".to_owned(),
        ),
        StoreError::Refused(COMMENT_LIMIT) => AppError::blocked(
            "comment_limit",
            "the thread holds the most comments there are",
        ),
        StoreError::Refused(PIN_LIMIT) => {
            AppError::blocked("pin_limit", "a thread holds at most 20 pins")
        }
        StoreError::Refused(PIN_TARGET_MISSING) => AppError::NotFound,
        other => other.into(),
    }
}

impl<P: Ports> App<P> {
    /// The policy's view of `thread`: its owner, its agent, and the members when it is a team's.
    async fn comment_scope(
        &self,
        thread: &ThreadRecord,
    ) -> Result<(String, Option<Vec<String>>), AppError> {
        let roster = self.team_roster(thread.id).await?;
        let team = roster.map(|r| {
            r.members
                .iter()
                .map(|m| m.name.as_str().to_owned())
                .collect::<Vec<_>>()
        });
        Ok((thread.target.agent_id.as_str().to_owned(), team))
    }

    async fn may(
        &self,
        thread: &ThreadRecord,
        who: &Commenter,
        author: Option<&Commenter>,
    ) -> Result<bool, AppError> {
        let (agent, team) = self.comment_scope(thread).await?;
        let members: Option<Vec<&str>> = team
            .as_ref()
            .map(|t| t.iter().map(String::as_str).collect());
        let scope = CommentScope {
            owner: &thread.owner,
            target_agent: &agent,
            team: members.as_deref(),
        };
        Ok(match author {
            None => may_comment(&scope, who),
            Some(author) => may_delete(&scope, who, author),
        })
    }

    /// A thread of the person's own, read (`thread.read`): another person's is a 404.
    async fn owned_for_reading(
        &self,
        who: &impl Requester,
        thread: ThreadId,
    ) -> Result<ThreadRecord, AppError> {
        let record = self.get_thread(who, thread).await?;
        if &record.owner != who.user() {
            return Err(AppError::NotFound);
        }
        Ok(record)
    }

    /// A thread of the person's own, for writing (`thread.write`).
    async fn owned_for_writing(
        &self,
        who: &impl Requester,
        thread: ThreadId,
    ) -> Result<ThreadRecord, AppError> {
        let record = self.writable_thread(&self.access(who), thread).await?;
        if &record.owner != who.user() {
            return Err(AppError::NotFound);
        }
        Ok(record)
    }

    /// Whether the thread's log holds a message the stream calls `id`, or a file named `sha`.
    async fn holds_anchor(
        &self,
        thread: ThreadId,
        anchor: &CommentAnchor,
    ) -> Result<bool, AppError> {
        let store = self.ports.store();
        let id = anchor.message_id.as_str();
        let mut found_message = false;
        'kinds: for kind in [EventKind::UserMessage, EventKind::AgentMessage] {
            let mut after = 0;
            loop {
                let page = store.list_events_of_kind(thread, kind, after, PAGE).await?;
                let full = page.len() == PAGE as usize;
                for event in &page {
                    let named = match &event.body {
                        EventBody::UserMessage(d) => d
                            .message_id
                            .clone()
                            .unwrap_or_else(|| format!("evt-{}", event.seq)),
                        EventBody::AgentMessage(d) => {
                            // the stream says a message that repeats an id as `<id>~<seq>`
                            if id == format!("{}~{}", d.message_id, event.seq) {
                                found_message = true;
                                break 'kinds;
                            }
                            d.message_id.clone()
                        }
                        _ => continue,
                    };
                    if named == id {
                        found_message = true;
                        break 'kinds;
                    }
                }
                if let Some(last) = page.last() {
                    after = last.seq;
                }
                if !full {
                    break;
                }
            }
        }
        if !found_message {
            return Ok(false);
        }
        let Some(sha) = anchor.file.as_deref() else {
            return Ok(true);
        };
        // a file of the thread: one an agent handed over, or one the person sent
        for kind in [EventKind::Artifact, EventKind::UserMessage] {
            let mut after = 0;
            loop {
                let page = store.list_events_of_kind(thread, kind, after, PAGE).await?;
                let full = page.len() == PAGE as usize;
                for event in &page {
                    let has = match &event.body {
                        EventBody::Artifact(d) => d.file.as_ref().is_some_and(|f| f.sha256 == sha),
                        EventBody::UserMessage(d) => d.parts.iter().any(|p| {
                            matches!(p, orch_core::MessagePart::File { sha256, .. } if sha256 == sha)
                        }),
                        _ => false,
                    };
                    if has {
                        return Ok(true);
                    }
                }
                if let Some(last) = page.last() {
                    after = last.seq;
                }
                if !full {
                    break;
                }
            }
        }
        Ok(false)
    }

    /// Writes the event that says a comment changed. A failure here is the caller's to report: the rows
    /// are written already, and the stream missing one card heals with the next change.
    async fn say_comment_changed(&self, thread: ThreadId, who: &Commenter, said: Said<'_>) {
        let Said {
            change,
            root,
            comment,
            replies,
            seq,
        } = said;
        let actor = match who {
            Commenter::Person(user) => Actor::user(user),
            Commenter::Agent(name) => Actor::agent(&AgentId::new(name), None),
        };
        let input = Input::CommentChanged {
            actor,
            data: CommentChangedData {
                root: root.id.to_string(),
                comment: comment.to_string(),
                change,
                message_id: root.anchor.message_id.clone(),
                replies,
                resolved: root.resolved,
            },
        };
        let key = format!("comment:{}:{comment}:{seq}", change.as_str());
        match self.apply(thread, input, Some(key), None, None).await {
            Ok(ApplyOutcome::Applied { .. } | ApplyOutcome::Duplicate) => {}
            Ok(ApplyOutcome::Fenced) | Err(_) => {
                tracing::warn!(thread = %thread, "a comment changed and the log did not say so");
            }
        }
    }

    async fn replies_of(&self, thread: ThreadId, root: Uuid) -> Result<u32, AppError> {
        let mut replies = 0u32;
        let mut after = 0;
        loop {
            let page = self
                .ports
                .store()
                .list_comments(thread, after, None, orch_core::COMMENT_PAGE)
                .await?;
            let full = page.len() == orch_core::COMMENT_PAGE as usize;
            replies += u32::try_from(page.iter().filter(|c| c.parent_id == Some(root)).count())
                .unwrap_or(u32::MAX);
            if let Some(last) = page.last() {
                after = last.seq;
            }
            if !full {
                return Ok(replies);
            }
        }
    }

    /// The person writes a comment, or a reply, on a thread of their own.
    ///
    /// # Errors
    /// See the module's notes: [`AppError::NotFound`], [`AppError::Forbidden`],
    /// [`AppError::Unprocessable`] for the text, [`AppError::Arrangement`] `bad_anchor`,
    /// [`AppError::Blocked`] `comment_limit`.
    pub async fn create_comment(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        new: NewComment,
    ) -> Result<Comment, AppError> {
        let record = self.owned_for_writing(who, thread).await?;
        self.write_comment(&record, Commenter::Person(who.user().clone()), new)
            .await
    }

    /// An agent the thread runs writes a comment: the same rules, and the same rows, as the person's.
    ///
    /// # Errors
    /// As [`create_comment`](Self::create_comment); [`AppError::Forbidden`] is not used: an agent that is
    /// none of the thread's is a [`AppError::NotFound`], as a stranger is.
    pub async fn agent_create_comment(
        &self,
        thread: ThreadId,
        agent: &str,
        new: NewComment,
    ) -> Result<Comment, AppError> {
        let record = self
            .ports
            .store()
            .get_thread(None, thread)
            .await?
            .ok_or(AppError::NotFound)?;
        self.write_comment(&record, Commenter::Agent(agent.to_owned()), new)
            .await
    }

    /// The name an agent comments under on `thread`: the member it runs on a team thread (one only; two
    /// members of one agent cannot be told apart), and its id on any other thread.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not there, [`AppError::Blocked`] `member_ambiguous`
    /// for an agent that runs several members, [`AppError::Blocked`] `not_a_member` for one that runs none.
    pub async fn comment_author_of(
        &self,
        thread: ThreadId,
        agent: &AgentId,
    ) -> Result<String, AppError> {
        match self.team_roster(thread).await? {
            None => Ok(agent.as_str().to_owned()),
            Some(roster) => {
                let mut mine = roster.members.iter().filter(|m| &m.agent == agent);
                match (mine.next(), mine.next()) {
                    (Some(only), None) => Ok(only.name.as_str().to_owned()),
                    (Some(_), Some(_)) => Err(AppError::blocked(
                        "member_ambiguous",
                        "the agent runs more than one member of the team",
                    )),
                    (None, _) => Err(AppError::blocked(
                        "not_a_member",
                        "the agent runs no member of the team",
                    )),
                }
            }
        }
    }

    /// An agent the thread runs answers the thread of comments that `parent` is in, on the same anchor.
    ///
    /// # Errors
    /// As [`agent_create_comment`](Self::agent_create_comment); [`AppError::NotFound`] for a comment the
    /// thread does not hold.
    pub async fn agent_reply_comment(
        &self,
        thread: ThreadId,
        agent: &str,
        parent: Uuid,
        text: String,
    ) -> Result<Comment, AppError> {
        let record = self
            .ports
            .store()
            .get_thread(None, thread)
            .await?
            .ok_or(AppError::NotFound)?;
        let author = Commenter::Agent(agent.to_owned());
        if !self.may(&record, &author, None).await? {
            return Err(AppError::NotFound);
        }
        let found = self
            .ports
            .store()
            .get_comment(thread, parent)
            .await?
            .ok_or(AppError::NotFound)?;
        let root = found.root();
        let anchor = match found.parent_id {
            Some(_) => self
                .ports
                .store()
                .get_comment(thread, root)
                .await?
                .map_or(found.anchor.clone(), |r| r.anchor),
            None => found.anchor.clone(),
        };
        self.write_comment(
            &record,
            author,
            NewComment {
                anchor,
                text,
                parent_id: Some(root),
            },
        )
        .await
    }

    async fn write_comment(
        &self,
        record: &ThreadRecord,
        author: Commenter,
        new: NewComment,
    ) -> Result<Comment, AppError> {
        if !self.may(record, &author, None).await? {
            return Err(AppError::NotFound);
        }
        check_text(&new.text).map_err(refusal)?;
        new.anchor.check().map_err(refusal)?;
        if !self.holds_anchor(record.id, &new.anchor).await? {
            return Err(AppError::NotFound);
        }
        let comment = Comment {
            id: self.ports().ids().new_id(),
            thread_id: record.id,
            parent_id: new.parent_id,
            anchor: new.anchor,
            author: author.clone(),
            text: new.text,
            at: self.ports().clock().now(),
            resolved: false,
            resolved_at: None,
            seq: 0,
        };
        let stored = self
            .ports
            .store()
            .add_comment(&comment)
            .await
            .map_err(store_refusal)?;
        let root = match stored.parent_id {
            Some(parent) => self
                .ports
                .store()
                .get_comment(record.id, parent)
                .await?
                .unwrap_or_else(|| stored.clone()),
            None => stored.clone(),
        };
        let replies = self.replies_of(record.id, root.id).await?;
        let said = Said {
            change: CommentChange::Created,
            root: &root,
            comment: stored.id,
            replies,
            seq: stored.seq,
        };
        self.say_comment_changed(record.id, &author, said).await;
        tracing::info!(thread = %record.id, "a comment was written");
        Ok(stored)
    }

    /// The comments of a thread of the person's own, oldest first. `cursor` is what the last page gave.
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Forbidden`], [`AppError::Invalid`] for a cursor that is not one.
    pub async fn list_comments(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        cursor: Option<&str>,
        state: Option<CommentState>,
    ) -> Result<CommentPage, AppError> {
        let record = self.owned_for_reading(who, thread).await?;
        self.read_comments(&record, cursor, state).await
    }

    /// An agent the thread runs reads the comments (`comment_list`).
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread the agent does not run.
    pub async fn agent_list_comments(
        &self,
        thread: ThreadId,
        agent: &str,
        cursor: Option<&str>,
        state: Option<CommentState>,
    ) -> Result<CommentPage, AppError> {
        let record = self
            .ports
            .store()
            .get_thread(None, thread)
            .await?
            .ok_or(AppError::NotFound)?;
        if !self
            .may(&record, &Commenter::Agent(agent.to_owned()), None)
            .await?
        {
            return Err(AppError::NotFound);
        }
        self.read_comments(&record, cursor, state).await
    }

    async fn read_comments(
        &self,
        record: &ThreadRecord,
        cursor: Option<&str>,
        state: Option<CommentState>,
    ) -> Result<CommentPage, AppError> {
        let after: i64 =
            match cursor {
                None => 0,
                Some(c) => c.parse::<i64>().ok().filter(|n| *n >= 0).ok_or_else(|| {
                    AppError::Invalid("the cursor is one this API gave".to_owned())
                })?,
            };
        let limit = orch_core::COMMENT_PAGE;
        let mut items = self
            .ports
            .store()
            .list_comments(record.id, after, state, limit.saturating_add(1))
            .await?;
        let more = items.len() > limit as usize;
        items.truncate(limit as usize);
        let next_cursor = more
            .then(|| items.last().map(|c| c.seq.to_string()))
            .flatten();
        Ok(CommentPage { items, next_cursor })
    }

    /// The person closes or opens again a whole thread of comments.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not theirs or a comment it does not hold.
    pub async fn resolve_comment(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        id: Uuid,
        resolved: bool,
    ) -> Result<Comment, AppError> {
        let record = self.owned_for_writing(who, thread).await?;
        self.set_resolved(&record, Commenter::Person(who.user().clone()), id, resolved)
            .await
    }

    /// An agent the thread runs closes a thread of comments (`comment_resolve`).
    ///
    /// # Errors
    /// [`AppError::NotFound`] as for [`agent_list_comments`](Self::agent_list_comments).
    pub async fn agent_resolve_comment(
        &self,
        thread: ThreadId,
        agent: &str,
        id: Uuid,
        resolved: bool,
    ) -> Result<Comment, AppError> {
        let record = self
            .ports
            .store()
            .get_thread(None, thread)
            .await?
            .ok_or(AppError::NotFound)?;
        self.set_resolved(&record, Commenter::Agent(agent.to_owned()), id, resolved)
            .await
    }

    async fn set_resolved(
        &self,
        record: &ThreadRecord,
        by: Commenter,
        id: Uuid,
        resolved: bool,
    ) -> Result<Comment, AppError> {
        if !self.may(record, &by, None).await? {
            return Err(AppError::NotFound);
        }
        let now = self.ports().clock().now();
        let root = self
            .ports
            .store()
            .set_comments_resolved(record.id, id, resolved, now)
            .await?
            .ok_or(AppError::NotFound)?;
        let replies = self.replies_of(record.id, root.id).await?;
        let change = if resolved {
            CommentChange::Resolved
        } else {
            CommentChange::Reopened
        };
        let stamp = now.as_microsecond();
        let said = Said {
            change,
            root: &root,
            comment: id,
            replies,
            seq: stamp,
        };
        self.say_comment_changed(record.id, &by, said).await;
        Ok(root)
    }

    /// The author deletes a comment of their own, and the owner any: for good, with the replies of a root.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not theirs, a comment it does not hold, or one that is
    /// another's to delete.
    pub async fn delete_comment(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        id: Uuid,
    ) -> Result<(), AppError> {
        let record = self.owned_for_writing(who, thread).await?;
        self.remove_comment(&record, Commenter::Person(who.user().clone()), id)
            .await
    }

    async fn remove_comment(
        &self,
        record: &ThreadRecord,
        by: Commenter,
        id: Uuid,
    ) -> Result<(), AppError> {
        let found = self
            .ports
            .store()
            .get_comment(record.id, id)
            .await?
            .ok_or(AppError::NotFound)?;
        if !self.may(record, &by, Some(&found.author)).await? {
            return Err(AppError::NotFound);
        }
        let root = match found.parent_id {
            Some(parent) => self.ports.store().get_comment(record.id, parent).await?,
            None => None,
        };
        let gone = self.ports.store().delete_comment(record.id, id).await?;
        if gone == 0 {
            return Err(AppError::NotFound);
        }
        // a reply leaves its root with one reply fewer; a root leaves nothing to hold the count
        let (card, replies) = match root {
            Some(root) => {
                let replies = self.replies_of(record.id, root.id).await?;
                (root, replies)
            }
            None => (found.clone(), 0),
        };
        let stamp = self.ports().clock().now().as_microsecond();
        let said = Said {
            change: CommentChange::Deleted,
            root: &card,
            comment: id,
            replies,
            seq: stamp,
        };
        self.say_comment_changed(record.id, &by, said).await;
        Ok(())
    }

    /// The person pins (`pinned`) or unpins a message of the thread, or a comment of it.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a message or comment the thread does not hold,
    /// [`AppError::Blocked`] `pin_limit` for a thread that holds 20 pins already.
    pub async fn pin(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        kind: PinKind,
        target: &str,
        pinned: bool,
    ) -> Result<PinChange, AppError> {
        let record = self.owned_for_writing(who, thread).await?;
        self.set_pinned(&record, kind, target, pinned).await
    }

    async fn set_pinned(
        &self,
        record: &ThreadRecord,
        kind: PinKind,
        target: &str,
        pinned: bool,
    ) -> Result<PinChange, AppError> {
        if pinned {
            if kind == PinKind::Message {
                let anchor = CommentAnchor {
                    message_id: target.to_owned(),
                    start: None,
                    end: None,
                    file: None,
                    place: None,
                };
                anchor.check().map_err(refusal)?;
                if !self.holds_anchor(record.id, &anchor).await? {
                    return Err(AppError::NotFound);
                }
            }
            let now = self.ports().clock().now();
            let done = self
                .ports
                .store()
                .pin(record.id, kind, target, now)
                .await
                .map_err(store_refusal)?;
            if done == Pinned::New {
                tracing::info!(thread = %record.id, "something was pinned");
            }
        } else {
            self.ports.store().unpin(record.id, kind, target).await?;
        }
        Ok(PinChange {
            kind,
            target: target.to_owned(),
            pinned,
        })
    }

    /// The pins of a thread of the person's own, in the order they were made.
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Forbidden`].
    pub async fn list_pins(
        &self,
        who: &impl Requester,
        thread: ThreadId,
    ) -> Result<Vec<Pin>, AppError> {
        let record = self.owned_for_reading(who, thread).await?;
        Ok(self.ports.store().list_pins(record.id).await?)
    }
}
