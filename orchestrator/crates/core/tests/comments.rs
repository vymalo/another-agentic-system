//! A change of a comment is valid in every state of a thread, moves nothing and writes one event that
//! holds ids and counts and no text.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use ThreadState::{Blocked, Cancelled, Done, Failed, Queued, Verifying, Working};
use orch_core::*;

const STATES: [ThreadState; 7] = [Queued, Working, Verifying, Blocked, Done, Failed, Cancelled];

#[test]
fn a_comment_change_is_one_event_in_every_state_and_moves_nothing() {
    let actor = Actor::user(&UserId::new("me@example.com"));
    let data = CommentChangedData {
        root: "root".into(),
        comment: "reply".into(),
        change: CommentChange::Created,
        message_id: "m-1".into(),
        replies: 1,
        resolved: false,
    };
    for state in STATES {
        let before = Snapshot::new(state);
        let input = Input::CommentChanged {
            actor: actor.clone(),
            data: data.clone(),
        };
        let (after, cmds) = transition(&before, &input).unwrap();
        assert_eq!(after, before, "{state:?}");
        assert_eq!(
            cmds,
            vec![Command::Append(EventDraft {
                actor: actor.clone(),
                body: EventBody::CommentChanged(data.clone()),
            })],
            "{state:?}"
        );
    }
}
