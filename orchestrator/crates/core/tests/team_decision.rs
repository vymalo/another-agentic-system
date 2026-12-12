//! The person's answer to a team's hand-off as a transition (ADR 0074 decision 10, amended
//! 2026-12-12): the events it appends, who they are by, and that it moves nothing of the job.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use ThreadState::{Blocked, Cancelled, Done, Failed, Queued, Verifying, Working};
use orch_core::*;

const STATES: [ThreadState; 7] = [Queued, Working, Verifying, Blocked, Done, Failed, Cancelled];

fn owner() -> UserId {
    UserId::new("owner@example.com")
}

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

#[test]
fn an_answer_is_valid_in_every_state_and_is_the_persons_and_the_cores() {
    let events = vec![
        TeamEvent::HandoffDecided {
            decision: HandoffDecision::Redirect {
                to: vec![name("coder-b")],
            },
        },
        TeamEvent::Capped {
            refused: vec![name("coder-b")],
        },
    ];
    for state in STATES {
        let before = Snapshot::new(state);
        let input = Input::TeamDecided {
            user: owner(),
            events: events.clone(),
        };
        let (after, cmds) = transition(&before, &input).unwrap();
        assert_eq!(after, before, "{state:?}: the job is untouched");
        let appended: Vec<(&Actor, &EventBody)> = cmds
            .iter()
            .filter_map(|c| match c {
                Command::Append(d) => Some((&d.actor, &d.body)),
                _ => None,
            })
            .collect();
        assert_eq!(cmds.len(), 2, "{state:?}: two events and nothing else");
        assert_eq!(appended[0].0, &Actor::user(&owner()));
        assert_eq!(appended[0].1.kind(), EventKind::HandoffDecided);
        assert_eq!(appended[1].0, &Actor::system());
        assert_eq!(appended[1].1.kind(), EventKind::TeamCapped);
    }
}
