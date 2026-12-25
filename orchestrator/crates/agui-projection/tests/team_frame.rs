//! A team thread's members (ADR 0074, slice T8b): the `vymalo.team` card, and the member a turn and
//! its messages carry in `vymalo.member`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_agui_projection::{ACTIVITY_TEAM, Audience, Frame, MEMBER_KEY, Projector};
use orch_agui_proto::Event as Agui;
use orch_agui_proto::testkit::assert_conforms;
use orch_core::{
    Actor, AgentId, AgentMessageData, AgentStatus, AgentStatusData, Event, EventBody, GatePolicy,
    Member, MemberName, TeamFormedData, TeamMemberAddedData, TeamMemberRemovedData, ThreadState,
    ThreadStateData, Timestamp, TurnFinishedData, TurnOutcome, TurnStartedData, UserId,
    UserMessageData,
};
use serde_json::{Value, json};
use support::log::{meta_under, thread_id};
use support::verify;

fn event(seq: i64, actor: Actor, body: EventBody) -> Event {
    Event {
        seq,
        thread_id: thread_id(),
        at: format!("2026-01-01T00:00:{seq:02}Z")
            .parse::<Timestamp>()
            .unwrap(),
        actor,
        body,
    }
}

fn person() -> Actor {
    Actor::user(&UserId::new("alice@example.com"))
}

fn agent(id: &str) -> Actor {
    Actor::agent(&AgentId::new(id), None)
}

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(n: &str, a: &str, role: &str) -> Member {
    Member::new(n, AgentId::new(a), role).unwrap()
}

fn formed(seq: i64, members: Vec<Member>) -> Event {
    event(
        seq,
        Actor::system(),
        EventBody::TeamFormed(TeamFormedData {
            lead: members[0].name.clone(),
            members,
            max_handoffs: None,
            handoff_approval: None,
            checkpoints: None,
        }),
    )
}

fn said(seq: i64, by: &str, text: &str) -> Event {
    event(
        seq,
        agent(by),
        EventBody::AgentMessage(AgentMessageData::plain(format!("m{seq}"), text)),
    )
}

fn turn(seq: i64, who: &str) -> Event {
    event(
        seq,
        Actor::system(),
        EventBody::TurnStarted(TurnStartedData { member: name(who) }),
    )
}

fn project(events: &[Event]) -> Vec<Frame> {
    let mut projector = Projector::new(meta_under(GatePolicy::default()));
    let frames: Vec<Frame> = events
        .iter()
        .flat_map(|e| projector.apply(e, Audience::Viewer))
        .collect();
    for frame in &frames {
        assert_conforms(&frame.event);
    }
    verify::check(&frames).unwrap();
    frames
}

fn first_message(text: &str) -> Event {
    event(
        1,
        person(),
        EventBody::UserMessage(UserMessageData::new(text)),
    )
}

fn team_cards(frames: &[Frame]) -> Vec<Value> {
    frames
        .iter()
        .filter_map(|f| match &f.event {
            Agui::ActivitySnapshot(a) if a.activity_type == ACTIVITY_TEAM => Some(json!({
                "id": a.message_id, "replace": a.replace, "content": a.content
            })),
            _ => None,
        })
        .collect()
}

/// The `vymalo.member` of each assistant `TEXT_MESSAGE_START`, in order.
fn message_members(frames: &[Frame]) -> Vec<Option<String>> {
    frames
        .iter()
        .filter_map(|f| match &f.event {
            Agui::TextMessageStart(s) if s.role != Some(orch_agui_proto::TextMessageRole::User) => {
                Some(
                    s.base
                        .metadata
                        .as_ref()
                        .and_then(|m| m.get(MEMBER_KEY))
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                )
            }
            _ => None,
        })
        .collect()
}

fn subagent_members(frames: &[Frame]) -> Vec<Option<String>> {
    frames
        .iter()
        .filter_map(|f| match &f.event {
            Agui::SubagentStarted(s) => Some(
                s.base
                    .metadata
                    .as_ref()
                    .and_then(|m| m.get(MEMBER_KEY))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            ),
            _ => None,
        })
        .collect()
}

#[test]
fn a_formed_team_says_its_members_as_one_replacing_card() {
    let frames = project(&[
        first_message("build it"),
        formed(
            2,
            vec![
                member("lead", "planner", "plans <b>the work</b>"),
                member("coder", "coder", "writes it"),
            ],
        ),
    ]);
    let cards = team_cards(&frames);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0]["id"], "team");
    assert_eq!(cards[0]["replace"], true);
    let content = &cards[0]["content"];
    assert_eq!(content["lead"], "lead");
    assert_eq!(
        content["members"],
        json!([
            {"name": "lead", "agent": "planner", "role": "plans <b>the work</b>"},
            {"name": "coder", "agent": "coder", "role": "writes it"},
        ])
    );
    assert_eq!(content["at"], "2026-01-01T00:00:02Z");
}

#[test]
fn a_member_who_joins_or_leaves_says_the_card_again_with_the_list_it_has_now() {
    let frames = project(&[
        first_message("build it"),
        formed(
            2,
            vec![member("lead", "planner", ""), member("coder", "coder", "")],
        ),
        event(
            3,
            person(),
            EventBody::TeamMemberAdded(TeamMemberAddedData {
                member: member("tester", "tester", "checks it"),
            }),
        ),
        event(
            4,
            person(),
            EventBody::TeamMemberRemoved(TeamMemberRemovedData {
                name: name("coder"),
            }),
        ),
    ]);
    let names: Vec<Vec<String>> = team_cards(&frames)
        .iter()
        .map(|c| {
            c["content"]["members"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m["name"].as_str().unwrap().to_owned())
                .collect()
        })
        .collect();
    assert_eq!(
        names,
        vec![
            vec!["lead", "coder"],
            vec!["lead", "coder", "tester"],
            vec!["lead", "tester"],
        ]
    );
}

#[test]
fn a_message_carries_the_member_when_its_agent_runs_one_member() {
    let frames = project(&[
        first_message("build it"),
        formed(
            2,
            vec![member("lead", "planner", ""), member("coder", "coder", "")],
        ),
        said(3, "planner", "the plan"),
    ]);
    assert_eq!(message_members(&frames), vec![Some("lead".to_owned())]);
    assert_eq!(subagent_members(&frames), vec![Some("lead".to_owned())]);
}

#[test]
fn two_members_of_one_agent_are_told_apart_by_the_turn_that_runs() {
    let frames = project(&[
        first_message("build it"),
        formed(
            2,
            vec![member("lead", "coder", ""), member("reviewer", "coder", "")],
        ),
        turn(3, "reviewer"),
        said(4, "coder", "looks fine"),
    ]);
    assert_eq!(message_members(&frames), vec![Some("reviewer".to_owned())]);
}

#[test]
fn two_members_of_one_agent_and_no_turn_leave_the_message_unlabelled() {
    let frames = project(&[
        first_message("build it"),
        formed(
            2,
            vec![member("lead", "coder", ""), member("reviewer", "coder", "")],
        ),
        said(3, "coder", "hello"),
    ]);
    assert_eq!(message_members(&frames), vec![None]);
}

#[test]
fn a_thread_that_is_no_team_has_no_card_and_no_member() {
    let frames = project(&[first_message("hi"), said(2, "planner", "hello")]);
    assert!(team_cards(&frames).is_empty());
    assert_eq!(message_members(&frames), vec![None]);
    assert_eq!(subagent_members(&frames), vec![None]);
}

/// What the core writes when the floor of a team's thread goes back to the person (ADR 0074
/// decision 15): the turn ends, then a `completed` status of the lead's agent carries the
/// orchestrator's note, then the thread rests.
fn settled_log() -> Vec<Event> {
    vec![
        first_message("go"),
        formed(
            2,
            vec![
                member("planner", "agent-planner", ""),
                member("writer", "agent-writer", ""),
            ],
        ),
        turn(3, "writer"),
        said(4, "agent-writer", "Draft"),
        event(
            5,
            agent("agent-writer"),
            EventBody::TurnFinished(TurnFinishedData {
                member: name("writer"),
                outcome: TurnOutcome::Completed,
                result: None,
                handoff: None,
                reason: None,
            }),
        ),
        // the run ends at the checkpoint, which suspends the writer's invocation
        event(
            6,
            Actor::system(),
            EventBody::ThreadState(ThreadStateData {
                state: ThreadState::Blocked,
            }),
        ),
        event(
            7,
            agent("agent-planner"),
            EventBody::AgentStatus(AgentStatusData {
                network_tier: None,
                status: AgentStatus::Completed,
                detail: Some("You continued the checkpoint, so the team is idle.".to_owned()),
                tier: None,
            }),
        ),
    ]
}

#[test]
fn the_note_that_settles_a_team_opens_no_member_and_is_the_orchestrators() {
    let frames = project(&settled_log());
    // one invocation, the writer's: the lead's agent wrote the status, but it did not speak
    assert_eq!(subagent_members(&frames), vec![Some("writer".to_owned())]);
    let note = frames
        .iter()
        .find_map(|f| match &f.event {
            Agui::TextMessageStart(s) if s.message_id.as_str() == "st-7" => Some(s.clone()),
            _ => None,
        })
        .expect("the note is said");
    assert_eq!(note.subagent_run_id, None);
    assert_eq!(note.name.as_deref(), Some("orchestrator"));
    let metadata = note.base.metadata.expect("metadata");
    assert_eq!(metadata.get(MEMBER_KEY), None);
    assert_eq!(metadata["vymalo.actor"]["type"], "system");
}

fn failed(seq: i64, who: &str, agent_id: &str, reason: Option<&str>) -> Event {
    event(
        seq,
        agent(agent_id),
        EventBody::TurnFinished(TurnFinishedData {
            member: name(who),
            outcome: TurnOutcome::Failed,
            result: None,
            handoff: None,
            reason: reason.map(str::to_owned),
        }),
    )
}

/// Every `vymalo.status` activity: its content, its actor's name and whether it is inside a
/// subagent.
fn statuses(frames: &[Frame]) -> Vec<(Value, String, bool)> {
    frames
        .iter()
        .filter_map(|f| match &f.event {
            Agui::ActivitySnapshot(a) if a.activity_type == "vymalo.status" => Some((
                Value::Object(a.content.clone()),
                a.base.metadata.as_ref().unwrap()["vymalo.actor"]["name"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
                a.subagent_run_id.is_some(),
            )),
            _ => None,
        })
        .collect()
}

fn two_members() -> Vec<Event> {
    vec![
        first_message("go"),
        formed(
            2,
            vec![
                member("planner", "agent-planner", ""),
                member("writer", "agent-writer", ""),
            ],
        ),
    ]
}

#[test]
fn a_failed_turn_says_the_members_reason_as_its_own_failed_status() {
    let mut log = two_members();
    log.push(turn(3, "writer"));
    log.push(said(4, "agent-writer", "Draft"));
    log.push(failed(5, "writer", "agent-writer", Some("out of quota")));
    let said = statuses(&project(&log));
    assert_eq!(
        said,
        vec![(
            json!({"status": "failed", "detail": "out of quota", "member": "writer",
                   "at": "2026-01-01T00:00:05Z"}),
            "agent-writer".to_owned(),
            true
        )]
    );
}

#[test]
fn a_reason_of_a_member_whose_invocation_is_not_open_is_not_put_in_another_members() {
    let mut log = two_members();
    log.push(turn(3, "planner"));
    log.push(said(4, "agent-planner", "Plan"));
    log.push(turn(5, "writer"));
    log.push(failed(6, "writer", "agent-writer", Some("out of quota")));
    let said = statuses(&project(&log));
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].1, "agent-writer");
    assert!(!said[0].2, "not inside the planner's invocation");
}

#[test]
fn a_failed_turn_with_no_reason_says_nothing_new() {
    let mut log = two_members();
    log.push(turn(3, "writer"));
    let before = project(&log).len();
    log.push(failed(4, "writer", "agent-writer", None));
    let frames = project(&log);
    assert_eq!(frames.len(), before);
    assert_eq!(statuses(&frames), vec![]);
}
