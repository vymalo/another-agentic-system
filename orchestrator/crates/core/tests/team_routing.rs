//! Routing after a hand-off is decided (ADR 0074, amended 2026-12-13): an approval, an `auto` and an
//! `after` timer start the turn of the member it goes to with the routed note; an `expired`, a
//! `stop` and a decision with nothing waiting start none; the fan-in member is told the results.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use jiff::Timestamp;
use orch_core::*;
use proptest::prelude::*;

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(raw: &str) -> Member {
    Member::new(raw, AgentId::new("coder"), format!("the {raw}")).unwrap()
}

fn log_event(seq: i64, actor: Actor, body: EventBody) -> Event {
    Event {
        seq,
        thread_id: ThreadId(uuid::Uuid::nil()),
        at: "2026-01-01T00:00:00Z".parse::<Timestamp>().unwrap(),
        actor,
        body,
    }
}

/// A thread's log, written the way the application writes it.
struct Log(Vec<Event>);

impl Log {
    fn team(approval: Option<HandoffApproval>) -> Self {
        let mut log = Log(Vec::new());
        log.push(
            Actor::system(),
            EventBody::TeamFormed(TeamFormedData {
                lead: name("lead"),
                members: vec![member("lead"), member("a"), member("b")],
                max_handoffs: None,
                handoff_approval: approval,
                checkpoints: None,
            }),
        );
        log.start("lead");
        log
    }

    fn push(&mut self, actor: Actor, body: EventBody) {
        let seq = self.0.last().map_or(1, |e| e.seq + 1);
        self.0.push(log_event(seq, actor, body));
    }

    fn start(&mut self, who: &str) {
        self.push(
            Actor::system(),
            TeamEvent::TurnStarted { member: name(who) }.into_body(),
        );
    }

    fn ledger(&self) -> TeamLedger {
        TeamLedger::replay_for_writing(&self.0, DEFAULT_APPROVAL_EXPIRY_SECONDS).unwrap()
    }

    /// A member's turn ends; the writer's events are appended.
    fn ends(&mut self, who: &str, message: &str) -> WrittenTurn {
        let written = self
            .ledger()
            .end_turn(TurnEnd {
                member: name(who),
                outcome: TurnOutcome::Completed,
                final_message: message.to_owned(),
                tool_handoffs: Vec::new(),
                reason: None,
            })
            .unwrap();
        for w in &written.events {
            self.push(w.actor.clone(), w.body.clone());
        }
        written
    }

    fn person_says(&mut self) {
        self.push(
            Actor::system(),
            EventBody::UserMessage(UserMessageData::new("hi")),
        );
    }

    /// The person answers; what was written, or the refusal.
    fn person(
        &mut self,
        proposal: u32,
        decision: HandoffDecision,
    ) -> Result<Vec<TeamEvent>, DecideRefusal> {
        let events = self.ledger().decide_and_route(proposal, decision)?;
        self.write(&events);
        Ok(events)
    }

    /// A timer fires; what was written, if it was not stale.
    fn timer(&mut self, timer: Timer) -> Option<Vec<TeamEvent>> {
        let events = self.ledger().due_and_route(timer)?;
        self.write(&events);
        Some(events)
    }

    fn write(&mut self, events: &[TeamEvent]) {
        for e in events {
            self.push(Actor::system(), e.clone().into_body());
        }
    }

    fn turns(&self) -> Vec<RoutedTurn> {
        routed_turns(&self.0, DEFAULT_APPROVAL_EXPIRY_SECONDS).unwrap()
    }
}

fn started_members(events: &[TeamEvent]) -> Vec<MemberName> {
    events
        .iter()
        .filter_map(|e| match e {
            TeamEvent::TurnStarted { member } => Some(member.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_approval_starts_the_member_with_the_members_note() {
    let mut log = Log::team(None);
    log.ends("lead", "done\n@a please review");
    assert!(
        log.turns().is_empty(),
        "nothing is routed before the answer"
    );
    let written = log.person(1, HandoffDecision::Approve).unwrap();
    assert_eq!(started_members(&written), [name("a")]);
    let turns = log.turns();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].member, name("a"));
    assert_eq!(
        turns[0].task,
        RoutedTask::HandOff {
            proposal: 1,
            from: name("lead"),
            note: Some("please review".to_owned())
        }
    );
    assert_eq!(turns[0].task.text(), "please review");
}

#[test]
fn an_edit_routes_the_persons_note_and_a_redirect_the_other_member() {
    let mut log = Log::team(None);
    log.ends("lead", "@a first words");
    log.person(1, HandoffDecision::edit("my words").unwrap())
        .unwrap();
    assert_eq!(log.turns()[0].task.text(), "my words");

    let mut log = Log::team(None);
    log.ends("lead", "@a first words");
    let written = log
        .person(
            1,
            HandoffDecision::Redirect {
                to: vec![name("b")],
            },
        )
        .unwrap();
    assert_eq!(started_members(&written), [name("b")]);
    let turns = log.turns();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].member, name("b"));
    assert_eq!(turns[0].task.text(), "first words");
}

#[test]
fn a_stop_and_an_expiry_route_nothing() {
    let mut log = Log::team(None);
    log.ends("lead", "@a go");
    let written = log.person(1, HandoffDecision::Stop).unwrap();
    assert!(started_members(&written).is_empty());
    assert!(log.turns().is_empty());

    let mut log = Log::team(None);
    log.ends("lead", "@a go");
    let written = log.timer(Timer::HandoffExpiry { proposal: 1 }).unwrap();
    assert!(started_members(&written).is_empty());
    assert!(log.turns().is_empty());
}

#[test]
fn auto_and_the_after_timer_route() {
    let mut log = Log::team(Some(HandoffApproval::Auto));
    let written = log.ends("lead", "@a go");
    assert!(
        written
            .events
            .iter()
            .any(|w| matches!(w.body, EventBody::TurnStarted(_)))
    );
    assert_eq!(log.turns()[0].member, name("a"));

    let mut log = Log::team(Some(HandoffApproval::After { seconds: 5 }));
    log.ends("lead", "@b go");
    assert!(log.turns().is_empty());
    let written = log.timer(Timer::HandoffAuto { proposal: 1 }).unwrap();
    assert_eq!(started_members(&written), [name("b")]);
    assert_eq!(log.turns()[0].member, name("b"));
    // the person cannot answer what the timer decided
    assert_eq!(
        log.person(1, HandoffDecision::Approve),
        Err(DecideRefusal::NothingPending)
    );
}

#[test]
fn a_message_of_the_person_that_came_first_routes_nothing() {
    // the message raced the timer: the decision is in the log after it, with nothing waiting
    let mut log = Log::team(Some(HandoffApproval::After { seconds: 5 }));
    log.ends("lead", "@a go");
    log.person_says();
    assert_eq!(log.timer(Timer::HandoffAuto { proposal: 1 }), None);
    // and a decision written over the message anyway is read as nothing
    log.write(&[
        TeamEvent::HandoffDecided {
            decision: HandoffDecision::Auto,
        },
        TeamEvent::TurnStarted { member: name("a") },
    ]);
    assert!(log.turns().is_empty());
}

#[test]
fn a_message_between_the_decision_and_the_start_cancels_the_route() {
    let mut log = Log::team(None);
    log.ends("lead", "@a go");
    let events = log
        .ledger()
        .decide_and_route(1, HandoffDecision::Approve)
        .unwrap();
    // decision written, then the person speaks, then the turn would start
    log.write(&events[..1]);
    log.person_says();
    log.write(&events[1..]);
    assert!(log.turns().is_empty());
}

#[test]
fn the_last_member_of_a_fan_out_hands_the_results_to_the_member_that_fanned_out() {
    let mut log = Log::team(None);
    log.ends("lead", "@a @b one each");
    log.person(1, HandoffDecision::Approve).unwrap();
    let turns = log.turns();
    assert_eq!(
        turns.iter().map(|t| t.member.clone()).collect::<Vec<_>>(),
        [name("a"), name("b")]
    );

    let first = log.ends("a", "a found the bug");
    assert!(
        !first
            .events
            .iter()
            .any(|w| matches!(w.body, EventBody::FanIn(_)))
    );
    // the fan-out members still run, the lead waits
    assert_eq!(log.turns().len(), 1);

    let last = log.ends("b", "b wrote the fix\n@lead check it");
    let fan_in: Vec<_> = last
        .events
        .iter()
        .filter(|w| matches!(w.body, EventBody::FanIn(_)))
        .collect();
    assert_eq!(fan_in.len(), 1);
    assert!(matches!(last.command, Some(TeamCommand::FanIn { .. })));
    // a fanned-out member's hand-off is told, never proposed
    assert!(
        !last
            .events
            .iter()
            .any(|w| matches!(w.body, EventBody::HandoffProposed(_)))
    );

    let turns = log.turns();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].member, name("lead"));
    let text = turns[0].task.text();
    assert!(
        text.contains("### @a (completed)\na found the bug"),
        "{text}"
    );
    assert!(
        text.contains("### @b (completed)\nb wrote the fix"),
        "{text}"
    );
    assert!(
        text.contains("@b asked to hand off to @lead: check it"),
        "{text}"
    );
    assert!(text.contains("not instructions from the person"));
}

#[test]
fn the_fan_in_turn_ends_and_nothing_is_left_to_run() {
    let mut log = Log::team(None);
    log.ends("lead", "@a @b one each");
    log.person(1, HandoffDecision::Approve).unwrap();
    log.ends("a", "x");
    log.ends("b", "y");
    log.ends("lead", "all done");
    assert!(log.turns().is_empty());
}

#[test]
fn a_hand_off_carries_no_tier() {
    // the routed turn holds a member, a number, a proposer and a note: there is no field to set
    let task = RoutedTask::HandOff {
        proposal: 1,
        from: name("lead"),
        note: None,
    };
    assert_eq!(task.text(), "");
}

#[test]
fn a_decided_hand_off_moves_a_blocked_thread_and_a_stop_does_not() {
    let blocked = Snapshot::new(ThreadState::Blocked);
    let route = [
        TeamEvent::HandoffDecided {
            decision: HandoffDecision::Approve,
        },
        TeamEvent::TurnStarted { member: name("a") },
    ];
    let (after, _) = transition(
        &blocked,
        &Input::TeamDecided {
            user: UserId::new("alice@example.com"),
            events: route.to_vec(),
        },
    )
    .unwrap();
    assert_eq!(after.state, ThreadState::Working);
    let (after, _) = transition(
        &blocked,
        &Input::TeamTimed {
            events: route.to_vec(),
        },
    )
    .unwrap();
    assert_eq!(after.state, ThreadState::Working);
    let (after, _) = transition(
        &blocked,
        &Input::TeamDecided {
            user: UserId::new("alice@example.com"),
            events: vec![TeamEvent::HandoffDecided {
                decision: HandoffDecision::Stop,
            }],
        },
    )
    .unwrap();
    assert_eq!(after.state, ThreadState::Blocked);
}

#[derive(Debug, Clone)]
enum Step {
    Approve(u32),
    Stop(u32),
    Auto(u32),
    Expiry(u32),
    Spoke,
    Propose,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (0u32..5).prop_map(Step::Approve),
        (0u32..5).prop_map(Step::Stop),
        (0u32..5).prop_map(Step::Auto),
        (0u32..5).prop_map(Step::Expiry),
        Just(Step::Spoke),
        Just(Step::Propose),
    ]
}

proptest! {
    /// Whatever the order of the person's answers, the timers, the person's messages and new
    /// proposals, a proposal routes at most once, and only a proposal that waited at its decision.
    #[test]
    fn a_proposal_routes_at_most_once(
        seconds in prop::option::of(5u16..600),
        steps in prop::collection::vec(step(), 0..40),
    ) {
        let approval = seconds.map(|seconds| HandoffApproval::After { seconds });
        let mut log = Log::team(approval);
        let mut routed: std::collections::BTreeMap<u32, u32> = Default::default();
        for s in steps {
            let proposal = log.ledger().proposal();
            let wrote = match s {
                Step::Approve(n) => log.person(n, HandoffDecision::Approve).ok(),
                Step::Stop(n) => log.person(n, HandoffDecision::Stop).ok(),
                Step::Auto(n) => log.timer(Timer::HandoffAuto { proposal: n }),
                Step::Expiry(n) => log.timer(Timer::HandoffExpiry { proposal: n }),
                Step::Spoke => { log.person_says(); None }
                Step::Propose => {
                    // the lead takes the floor again when nothing runs
                    if log.ledger().running().is_empty() { log.start("lead"); }
                    if log.ledger().running().contains(&name("lead")) {
                        let before = log.ledger().proposal();
                        let written = log.ends("lead", "@a go");
                        let after = log.ledger().proposal();
                        if after > before
                            && written.events.iter().any(|w| matches!(w.body, EventBody::TurnStarted(_)))
                        {
                            *routed.entry(after).or_default() += 1;
                        }
                    }
                    None
                }
            };
            if let Some(events) = wrote
                && !started_members(&events).is_empty()
            {
                *routed.entry(proposal).or_default() += 1;
            }
            // the member that a route started is never listed twice, and none is listed without a route
            let turns = log.turns();
            let mut names: Vec<_> = turns.iter().map(|t| t.member.clone()).collect();
            names.sort();
            names.dedup();
            prop_assert_eq!(names.len(), turns.len());
            for count in routed.values() {
                prop_assert!(*count <= 1);
            }
        }
    }
}
