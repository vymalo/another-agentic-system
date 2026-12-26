//! A proposal of a person's line is valid in every state of the thread, moves nothing and writes one event with the whole of
//! it (ADR 0139).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use ThreadState::{Blocked, Cancelled, Done, Failed, Queued, Verifying, Working};
use orch_core::*;

#[test]
fn a_proposal_is_one_event_in_every_state_and_moves_nothing() {
    let actor = Actor::agent(&AgentId::new("finder"), None);
    let proposal = ProjectProposal {
        id: "00000000-0000-0000-0000-000000000001".parse().unwrap(),
        text: "words".into(),
        places: settle("words", &[], &[], &[]),
        state: ProposalState::Open,
        sent_to: None,
    };
    for state in [Queued, Working, Verifying, Blocked, Done, Failed, Cancelled] {
        let before = Snapshot::new(state);
        let input = Input::ProjectProposed {
            actor: actor.clone(),
            proposal: proposal.clone(),
        };
        let (after, cmds) = transition(&before, &input).unwrap();
        assert_eq!(after, before, "{state:?}");
        assert_eq!(
            cmds,
            [Command::Append(EventDraft {
                actor: actor.clone(),
                body: EventBody::ProjectProposal(proposal.clone()),
            })],
            "{state:?}"
        );
    }
}
