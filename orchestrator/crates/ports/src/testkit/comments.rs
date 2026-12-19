//! `CommentStore` conformance cases: what the comment procedures rely on from any store of a thread's
//! comments and pins, stated once and run against the in-memory store, the Postgres store and the
//! SQLite store.
//!
//! An implementation supplies a fresh store (`async fn() -> Option<S>`; `None` skips the suite) that is
//! also a [`ThreadStore`], because a comment belongs to a thread. Each case makes threads and an owner of
//! its own, and gives up after 60 seconds.
//!
//! What is deliberately not asserted: the wording of an error, and how a row is kept.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use orch_core::{
    Actor, AgentId, AgentTarget, CommentAnchor, Commenter, EventBody, MAX_COMMENTS, MAX_PINS,
    ThreadId, ThreadState, UserId, UserMessageData,
};
use uuid::Uuid;

use crate::{
    COMMENT_LIMIT, COMMENT_PARENT_IS_REPLY, COMMENT_PARENT_MISSING, Comment, CommentState, Commit,
    NewEvent, NewThreadRecord, PIN_LIMIT, PIN_TARGET_MISSING, PinKind, Pinned, StoreError,
    ThreadStore,
};

const CASE_TIMEOUT: Duration = Duration::from_secs(60);

async fn within<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, f)
        .await
        .expect("the case took too long")
}

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_700_000_000 + second).expect("a time")
}

fn owner() -> UserId {
    UserId::new(&format!("{}@conformance.test", Uuid::now_v7()))
}

fn agent(name: &str) -> AgentId {
    AgentId::new(name)
}

/// A thread of `owner` that exists, with a first message.
async fn thread<S: ThreadStore>(store: &S, owner: &UserId) -> ThreadId {
    let id = ThreadId(Uuid::now_v7());
    let first = Commit {
        new_state: ThreadState::Queued,
        job: None,
        events: vec![NewEvent {
            at: at(0),
            actor: Actor::user(owner),
            body: EventBody::UserMessage(UserMessageData::new("hi")),
            idempotency_key: None,
        }],
        outbox: Vec::new(),
        binding: None,
        now: at(0),
        lease: None,
        watches: Vec::new(),
        timers: Vec::new(),
        inbox: None,
        finishes_outbox: None,
        title: None,
        description: None,
        sharing: None,
        skip_unsent_delegates: false,
    };
    store
        .create_thread(
            NewThreadRecord {
                id,
                owner: owner.clone(),
                title: "comments".to_owned(),
                description: None,
                target: AgentTarget {
                    agent_id: agent("lead-agent"),
                    release: None,
                },
                context_id: None,
                rail_parent: None,
                child_of: None,
                now: at(0),
                temporary: false,
                main: false,
                hook: None,
            },
            first,
        )
        .await
        .expect("a thread");
    id
}

fn refused<T: std::fmt::Debug>(result: &Result<T, StoreError>, why: &str) {
    match result {
        Err(StoreError::Refused(got)) => assert_eq!(*got, why),
        other => panic!("expected the refusal {why}, got {other:?}"),
    }
}

fn anchor(message: &str) -> CommentAnchor {
    CommentAnchor {
        message_id: message.to_owned(),
        start: None,
        end: None,
        file: None,
        place: None,
    }
}

fn comment(thread: ThreadId, parent: Option<&Comment>, text: &str, second: i64) -> Comment {
    Comment {
        id: Uuid::now_v7(),
        thread_id: thread,
        parent_id: parent.map(|p| p.id),
        anchor: anchor("m-1"),
        author: Commenter::Person(UserId::new("alice@conformance.test")),
        text: text.to_owned(),
        at: at(second),
        resolved: false,
        resolved_at: None,
        seq: 0,
    }
}

pub async fn a_comment_is_kept_and_read_back_whole<S: ThreadStore>(store: S) {
    within(async {
        let t = thread(&store, &owner()).await;
        let mut by_agent = comment(t, None, "check the edge case", 1);
        by_agent.author = Commenter::Agent("reviewer".to_owned());
        by_agent.anchor = CommentAnchor {
            message_id: "m-7~12".to_owned(),
            start: Some(4),
            end: Some(9),
            file: Some("ab".repeat(32)),
            place: Some(serde_json::json!({"sheet": "S1", "cell": "B2"})),
        };
        let stored = store.add_comment(&by_agent).await.unwrap();
        assert!(stored.seq > 0);
        assert!(!stored.resolved);
        let read = store.get_comment(t, by_agent.id).await.unwrap().unwrap();
        assert_eq!(read, stored);
        assert_eq!(read.anchor, by_agent.anchor);
        assert_eq!(read.author, Commenter::Agent("reviewer".to_owned()));
        assert_eq!(read.text, "check the edge case");
        assert_eq!(read.at, at(1));
        assert!(
            store
                .get_comment(t, Uuid::now_v7())
                .await
                .unwrap()
                .is_none()
        );
    })
    .await;
}

pub async fn comments_are_listed_oldest_first_in_pages<S: ThreadStore>(store: S) {
    within(async {
        let t = thread(&store, &owner()).await;
        let mut ids = Vec::new();
        for i in 0..5 {
            let c = store
                .add_comment(&comment(t, None, &format!("note {i}"), i))
                .await
                .unwrap();
            ids.push(c.id);
        }
        let first = store.list_comments(t, 0, None, 2).await.unwrap();
        assert_eq!(first.iter().map(|c| c.id).collect::<Vec<_>>(), ids[..2]);
        let next = store
            .list_comments(t, first.last().unwrap().seq, None, 10)
            .await
            .unwrap();
        assert_eq!(next.iter().map(|c| c.id).collect::<Vec<_>>(), ids[2..]);
        let none = store
            .list_comments(t, next.last().unwrap().seq, None, 10)
            .await
            .unwrap();
        assert!(none.is_empty());
    })
    .await;
}

pub async fn a_reply_names_a_root_and_nothing_deeper<S: ThreadStore>(store: S) {
    within(async {
        let t = thread(&store, &owner()).await;
        let root = store
            .add_comment(&comment(t, None, "root", 1))
            .await
            .unwrap();
        let reply = store
            .add_comment(&comment(t, Some(&root), "reply", 2))
            .await
            .unwrap();
        assert_eq!(reply.parent_id, Some(root.id));
        assert_eq!(reply.root(), root.id);
        // a reply to a reply, and a reply to nothing
        refused(
            &store
                .add_comment(&comment(t, Some(&reply), "deeper", 3))
                .await,
            COMMENT_PARENT_IS_REPLY,
        );
        let mut orphan = comment(t, None, "orphan", 3);
        orphan.parent_id = Some(Uuid::now_v7());
        refused(&store.add_comment(&orphan).await, COMMENT_PARENT_MISSING);
        // another thread's comment is no parent
        let other = thread(&store, &owner()).await;
        let foreign = store
            .add_comment(&comment(other, None, "x", 1))
            .await
            .unwrap();
        let mut stray = comment(t, None, "stray", 4);
        stray.parent_id = Some(foreign.id);
        refused(&store.add_comment(&stray).await, COMMENT_PARENT_MISSING);
        // nothing was written for a refusal
        assert_eq!(store.list_comments(t, 0, None, 10).await.unwrap().len(), 2);
    })
    .await;
}

pub async fn resolving_closes_the_whole_thread_of_comments_and_a_reply_opens_it_again<
    S: ThreadStore,
>(
    store: S,
) {
    within(async {
        let t = thread(&store, &owner()).await;
        let root = store
            .add_comment(&comment(t, None, "root", 1))
            .await
            .unwrap();
        let reply = store
            .add_comment(&comment(t, Some(&root), "reply", 2))
            .await
            .unwrap();
        let alone = store
            .add_comment(&comment(t, None, "alone", 3))
            .await
            .unwrap();
        // naming the reply closes the thread of comments it is in
        let closed = store
            .set_comments_resolved(t, reply.id, true, at(10))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(closed.id, root.id);
        assert!(closed.resolved);
        assert_eq!(closed.resolved_at, Some(at(10)));
        let all = store.list_comments(t, 0, None, 10).await.unwrap();
        let state = |id: Uuid| all.iter().find(|c| c.id == id).unwrap().resolved;
        assert!(state(root.id) && state(reply.id) && !state(alone.id));
        let only_open = store
            .list_comments(t, 0, Some(CommentState::Open), 10)
            .await
            .unwrap();
        assert_eq!(
            only_open.iter().map(|c| c.id).collect::<Vec<_>>(),
            [alone.id]
        );
        let only_closed = store
            .list_comments(t, 0, Some(CommentState::Resolved), 10)
            .await
            .unwrap();
        assert_eq!(only_closed.len(), 2);
        // a reply to a closed thread of comments opens it again
        let late = store
            .add_comment(&comment(t, Some(&root), "one more thing", 11))
            .await
            .unwrap();
        assert!(!late.resolved);
        let all = store
            .list_comments(t, 0, Some(CommentState::Open), 10)
            .await
            .unwrap();
        assert_eq!(all.len(), 4, "the whole thread of comments is open again");
        // reopening by hand, and a comment that is not there
        store
            .set_comments_resolved(t, root.id, true, at(12))
            .await
            .unwrap();
        let reopened = store
            .set_comments_resolved(t, root.id, false, at(13))
            .await
            .unwrap()
            .unwrap();
        assert!(!reopened.resolved && reopened.resolved_at.is_none());
        assert!(
            store
                .set_comments_resolved(t, Uuid::now_v7(), true, at(14))
                .await
                .unwrap()
                .is_none()
        );
    })
    .await;
}

pub async fn deleting_a_root_deletes_its_replies_and_their_pins<S: ThreadStore>(store: S) {
    within(async {
        let t = thread(&store, &owner()).await;
        let root = store
            .add_comment(&comment(t, None, "root", 1))
            .await
            .unwrap();
        let reply = store
            .add_comment(&comment(t, Some(&root), "reply", 2))
            .await
            .unwrap();
        let kept = store
            .add_comment(&comment(t, None, "kept", 3))
            .await
            .unwrap();
        for c in [&reply, &kept] {
            store
                .pin(t, PinKind::Comment, &c.id.to_string(), at(4))
                .await
                .unwrap();
        }
        store.pin(t, PinKind::Message, "m-1", at(5)).await.unwrap();
        // a reply goes alone
        assert_eq!(store.delete_comment(t, reply.id).await.unwrap(), 1);
        assert!(store.get_comment(t, root.id).await.unwrap().is_some());
        let pins = store.list_pins(t).await.unwrap();
        assert_eq!(pins.len(), 2, "the reply's pin went with it");
        // a root takes its replies
        let again = store
            .add_comment(&comment(t, Some(&root), "again", 6))
            .await
            .unwrap();
        store
            .pin(t, PinKind::Comment, &again.id.to_string(), at(7))
            .await
            .unwrap();
        assert_eq!(store.delete_comment(t, root.id).await.unwrap(), 2);
        assert!(store.get_comment(t, again.id).await.unwrap().is_none());
        let pins = store.list_pins(t).await.unwrap();
        assert_eq!(
            pins.iter()
                .map(|p| (p.kind, p.target.clone()))
                .collect::<Vec<_>>(),
            [
                (PinKind::Comment, kept.id.to_string()),
                (PinKind::Message, "m-1".to_owned())
            ]
        );
        // gone is gone, and nothing is 0
        assert_eq!(store.delete_comment(t, root.id).await.unwrap(), 0);
        assert_eq!(store.delete_comment(t, Uuid::now_v7()).await.unwrap(), 0);
    })
    .await;
}

pub async fn a_thread_holds_at_most_twenty_pins_and_pinning_twice_is_one<S: ThreadStore>(store: S) {
    assert_eq!(MAX_PINS, 20);
    within(async {
        let t = thread(&store, &owner()).await;
        for i in 0..MAX_PINS {
            let pinned = store
                .pin(t, PinKind::Message, &format!("m-{i}"), at(1))
                .await
                .unwrap();
            assert_eq!(pinned, Pinned::New);
        }
        // the 21st
        refused(
            &store.pin(t, PinKind::Message, "m-over", at(2)).await,
            PIN_LIMIT,
        );
        // what is pinned already is no new place
        assert_eq!(
            store.pin(t, PinKind::Message, "m-3", at(3)).await.unwrap(),
            Pinned::Already
        );
        assert_eq!(store.list_pins(t).await.unwrap().len(), MAX_PINS);
        // taking one off frees a place; taking off what is not pinned says so
        assert!(store.unpin(t, PinKind::Message, "m-3").await.unwrap());
        assert!(!store.unpin(t, PinKind::Message, "m-3").await.unwrap());
        assert_eq!(
            store
                .pin(t, PinKind::Message, "m-over", at(4))
                .await
                .unwrap(),
            Pinned::New
        );
        // the limit is the thread's: another thread has its own
        let other = thread(&store, &owner()).await;
        assert_eq!(
            store
                .pin(other, PinKind::Message, "m-0", at(5))
                .await
                .unwrap(),
            Pinned::New
        );
    })
    .await;
}

pub async fn pins_are_listed_in_the_order_they_were_made<S: ThreadStore>(store: S) {
    within(async {
        let t = thread(&store, &owner()).await;
        let c = store.add_comment(&comment(t, None, "c", 1)).await.unwrap();
        store.pin(t, PinKind::Message, "m-2", at(1)).await.unwrap();
        store
            .pin(t, PinKind::Comment, &c.id.to_string(), at(2))
            .await
            .unwrap();
        store.pin(t, PinKind::Message, "m-1", at(3)).await.unwrap();
        let pins = store.list_pins(t).await.unwrap();
        assert_eq!(
            pins.iter().map(|p| p.target.clone()).collect::<Vec<_>>(),
            ["m-2".to_owned(), c.id.to_string(), "m-1".to_owned()]
        );
        assert_eq!(pins[1].kind, PinKind::Comment);
        assert_eq!(pins[0].at, at(1));
        // a message and a comment of one name are two pins
        store
            .pin(t, PinKind::Message, &c.id.to_string(), at(4))
            .await
            .unwrap();
        assert_eq!(store.list_pins(t).await.unwrap().len(), 4);
    })
    .await;
}

pub async fn a_pin_on_a_comment_the_thread_does_not_hold_is_refused<S: ThreadStore>(store: S) {
    within(async {
        let t = thread(&store, &owner()).await;
        let other = thread(&store, &owner()).await;
        let theirs = store
            .add_comment(&comment(other, None, "x", 1))
            .await
            .unwrap();
        refused(
            &store
                .pin(t, PinKind::Comment, &Uuid::now_v7().to_string(), at(1))
                .await,
            PIN_TARGET_MISSING,
        );
        refused(
            &store
                .pin(t, PinKind::Comment, &theirs.id.to_string(), at(1))
                .await,
            PIN_TARGET_MISSING,
        );
        assert!(store.list_pins(t).await.unwrap().is_empty());
    })
    .await;
}

pub async fn the_comments_of_one_thread_are_not_the_comments_of_another<S: ThreadStore>(store: S) {
    within(async {
        let person = owner();
        let a = thread(&store, &person).await;
        let b = thread(&store, &person).await;
        let in_a = store.add_comment(&comment(a, None, "a", 1)).await.unwrap();
        assert!(store.get_comment(b, in_a.id).await.unwrap().is_none());
        assert!(
            store
                .list_comments(b, 0, None, 10)
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(store.delete_comment(b, in_a.id).await.unwrap(), 0);
        assert!(
            store
                .set_comments_resolved(b, in_a.id, true, at(2))
                .await
                .unwrap()
                .is_none()
        );
        assert!(store.get_comment(a, in_a.id).await.unwrap().is_some());
        // seq only grows, and a deleted comment's is never given again
        let one = store.add_comment(&comment(b, None, "b", 1)).await.unwrap();
        store.delete_comment(b, one.id).await.unwrap();
        let two = store.add_comment(&comment(b, None, "b2", 2)).await.unwrap();
        assert!(two.seq > one.seq);
    })
    .await;
}

pub async fn a_thread_that_does_not_exist_takes_no_comment_or_pin<S: ThreadStore>(store: S) {
    within(async {
        let nowhere = ThreadId(Uuid::now_v7());
        let result = store.add_comment(&comment(nowhere, None, "x", 1)).await;
        assert!(matches!(result, Err(StoreError::NotFound)), "{result:?}");
        let result = store.pin(nowhere, PinKind::Message, "m-1", at(1)).await;
        assert!(matches!(result, Err(StoreError::NotFound)), "{result:?}");
        assert!(
            store
                .list_comments(nowhere, 0, None, 10)
                .await
                .unwrap()
                .is_empty()
        );
        assert!(store.list_pins(nowhere).await.unwrap().is_empty());
    })
    .await;
}

pub async fn erasing_a_thread_erases_its_comments_and_pins<S: ThreadStore>(store: S) {
    within(async {
        let person = owner();
        let gone = thread(&store, &person).await;
        let kept = thread(&store, &person).await;
        for t in [gone, kept] {
            let c = store
                .add_comment(&comment(t, None, "note", 1))
                .await
                .unwrap();
            store
                .pin(t, PinKind::Comment, &c.id.to_string(), at(2))
                .await
                .unwrap();
        }
        let version = store
            .get_thread(Some(&person), gone)
            .await
            .unwrap()
            .unwrap()
            .version;
        store
            .delete_threads(&person, &[(gone, version)], at(3))
            .await
            .unwrap();
        assert!(
            store
                .list_comments(gone, 0, None, 10)
                .await
                .unwrap()
                .is_empty()
        );
        assert!(store.list_pins(gone).await.unwrap().is_empty());
        assert_eq!(
            store.list_comments(kept, 0, None, 10).await.unwrap().len(),
            1
        );
        assert_eq!(store.list_pins(kept).await.unwrap().len(), 1);
    })
    .await;
}

pub async fn a_thread_holds_at_most_a_thousand_comments<S: ThreadStore>(store: S) {
    within(async {
        let t = thread(&store, &owner()).await;
        for i in 0..MAX_COMMENTS {
            store
                .add_comment(&comment(t, None, "n", i64::try_from(i).unwrap()))
                .await
                .unwrap();
        }
        refused(
            &store.add_comment(&comment(t, None, "over", 9_999)).await,
            COMMENT_LIMIT,
        );
        // deleting one makes room
        let first = store.list_comments(t, 0, None, 1).await.unwrap();
        store.delete_comment(t, first[0].id).await.unwrap();
        store
            .add_comment(&comment(t, None, "fits", 10_000))
            .await
            .unwrap();
    })
    .await;
}

pub async fn concurrent_pins_never_pass_the_last_place<S: ThreadStore>(store: S) {
    let store = Arc::new(store);
    for _ in 0..3 {
        let t = within(thread(&*store, &owner())).await;
        let mut tasks = Vec::new();
        for i in 0..(MAX_PINS + 8) {
            let store = Arc::clone(&store);
            tasks.push(tokio::spawn(async move {
                store
                    .pin(t, PinKind::Message, &format!("m-{i}"), at(1))
                    .await
            }));
        }
        let mut pinned = 0;
        let mut turned_away = 0;
        for task in tasks {
            match within(task).await.unwrap() {
                Ok(Pinned::New) => pinned += 1,
                Err(StoreError::Refused(PIN_LIMIT)) => turned_away += 1,
                other => panic!("unexpected {other:?}"),
            }
        }
        assert_eq!((pinned, turned_away), (MAX_PINS, 8));
        assert_eq!(store.list_pins(t).await.unwrap().len(), MAX_PINS);
    }
}
