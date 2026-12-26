//! What a person's line in a shared project suggests says itself on the stream (`vymalo.project-proposal`, ADR 0139): one
//! card under `project-proposal-<id>`, `replace: true`, with the contract's proposal whole, until the person decided.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_agui_projection::{ACTIVITY_PROJECT_PROPOSAL, Audience, Frame, Projector};
use orch_agui_proto::Event as Agui;
use orch_agui_proto::testkit::assert_conforms;
use orch_core::{
    Actor, AgentId, Event, EventBody, GatePolicy, ProjectPlace, ProjectProposal, ProjectReaders,
    ProposalState, ThreadId, Timestamp, UserId,
};
use serde_json::json;
use support::log::{meta_under, thread_id};
use support::verify;
use uuid::Uuid;

fn event(seq: i64, actor: Actor, proposal: ProjectProposal) -> Event {
    Event {
        seq,
        thread_id: thread_id(),
        at: format!("2026-01-01T00:00:{seq:02}Z")
            .parse::<Timestamp>()
            .unwrap(),
        actor,
        body: EventBody::ProjectProposal(proposal),
    }
}

#[test]
fn the_same_card_says_the_proposal_and_then_where_the_words_went() {
    let chat = ThreadId(Uuid::from_u128(5));
    let open = ProjectProposal {
        id: Uuid::from_u128(1),
        text: "Which day do we go?".into(),
        places: vec![ProjectPlace {
            agent_id: Some("guide".into()),
            team_id: None,
            thread_id: Some(chat),
            title: "Trip to the museum".into(),
            readers: ProjectReaders::Everyone,
            why: "It is about the same trip.".into(),
        }],
        state: ProposalState::Open,
        sent_to: None,
    };
    let log = [
        event(1, Actor::agent(&AgentId::new("finder"), None), open.clone()),
        event(2, Actor::user(&UserId::new("p-1")), open.ended(Some(chat))),
    ];
    let mut projector = Projector::new(meta_under(GatePolicy::default()));
    let frames: Vec<Frame> = log
        .iter()
        .flat_map(|e| projector.apply(e, Audience::Viewer))
        .collect();
    for frame in &frames {
        assert_conforms(&frame.event);
    }
    // said with no run open: each opens one and closes it
    verify::check(&frames).unwrap();
    let cards: Vec<_> = frames
        .iter()
        .filter_map(|f| match &f.event {
            Agui::ActivitySnapshot(a) if a.activity_type == ACTIVITY_PROJECT_PROPOSAL => Some(a),
            _ => None,
        })
        .collect();
    assert_eq!(cards.len(), 2);
    for card in &cards {
        assert_eq!(
            card.message_id.to_string(),
            "project-proposal-00000000-0000-0000-0000-000000000001"
        );
        assert_eq!(card.replace, Some(true));
    }
    assert_eq!(
        json!(cards[0].content),
        json!({
            "id": "00000000-0000-0000-0000-000000000001",
            "text": "Which day do we go?",
            "places": [{
                "threadId": "00000000-0000-0000-0000-000000000005",
                "title": "Trip to the museum",
                "readers": "everyone", "agentId": "guide",
                "why": "It is about the same trip."
            }],
            "state": "open",
            "at": "2026-01-01T00:00:01Z"
        })
    );
    assert_eq!(cards[1].content["state"], "sent");
    assert_eq!(cards[1].content["sentTo"], chat.0.to_string());
}
