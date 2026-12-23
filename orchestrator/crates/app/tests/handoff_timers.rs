//! The timers of a team's hand-off (ADR 0074, amended 2026-12-13): the commit that writes a
//! proposal arms `HandoffAuto` and `HandoffExpiry` as inbox rows, and a timer that comes due
//! decides the hand-off only if the log still says it waits. Time is a `FixedClock` the test moves
//! and the worker is driven one `tick` at a time, so nothing here waits or races.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_app::{App, AppConfig, AppError, InboxConfig, InboxWorker, NewThread};
use orch_core::{
    Actor, ActorType, AgentId, DEFAULT_APPROVAL_EXPIRY_SECONDS, Event, EventBody, EventKind,
    HandoffApproval, HandoffDecision, Input, Member, MemberName, TeamFormedData, ThreadId, Timer,
    TurnEnd, TurnOutcome, WrittenEvent,
};
use orch_ports::memory::{FixedClock, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{InboxPayload, InboxStatus, NewTimer, PortSet, TIMER_SOURCE, ThreadStore};
use support::{alice, directory};

type Ports =
    PortSet<MemoryStore, MemoryWakeup, ScriptedAgent, FixedClock, SeqIds, orch_ports::NoModel>;
type TestApp = App<Ports>;

const EXPIRY: u64 = DEFAULT_APPROVAL_EXPIRY_SECONDS as u64;

fn t0() -> Timestamp {
    "2026-01-01T00:00:00Z".parse().unwrap()
}

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(raw: &str) -> Member {
    Member::new(raw, AgentId::new("plain"), format!("the {raw}")).unwrap()
}

/// One "database" and one clock, shared by every app and worker of a test.
struct Rig {
    store: MemoryStore,
    clock: FixedClock,
    app: Arc<TestApp>,
}

fn app_over(store: &MemoryStore, clock: &FixedClock) -> Arc<TestApp> {
    Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: store.clone(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: clock.clone(),
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth: orch_ports::RefuseAll,
                registry: directory().fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory(),
            AppConfig::default(),
        )
        .expect("a valid gate"),
    )
}

fn cfg() -> InboxConfig {
    InboxConfig {
        lease: Duration::from_secs(30),
        backoff_base: Duration::from_secs(5),
        ..InboxConfig::default()
    }
}

impl Rig {
    fn new() -> Self {
        let store = MemoryStore::new();
        let clock = FixedClock::new(t0());
        let app = app_over(&store, &clock);
        Rig { store, clock, app }
    }

    fn worker(&self, owner: &str) -> Arc<InboxWorker<Ports>> {
        InboxWorker::new(Arc::clone(&self.app), cfg(), owner)
    }

    fn advance(&self, secs: u64) {
        self.clock.advance(Duration::from_secs(secs));
    }

    /// A team thread whose lead's turn runs, under `approval`.
    async fn team(&self, approval: HandoffApproval) -> ThreadId {
        let thread = self.plain("build it").await;
        let written = |body| WrittenEvent {
            actor: Actor::system(),
            body,
        };
        self.app
            .apply(
                thread,
                Input::TeamTurnEnded {
                    events: vec![
                        written(EventBody::TeamFormed(TeamFormedData {
                            lead: name("lead"),
                            members: vec![member("lead"), member("a"), member("b")],
                            max_handoffs: None,
                            handoff_approval: Some(approval),
                            checkpoints: None,
                        })),
                        written(EventBody::TurnStarted(orch_core::TurnStartedData {
                            member: name("lead"),
                        })),
                    ],
                    waits: false,
                },
                None,
                None,
                None,
            )
            .await
            .unwrap();
        thread
    }

    async fn plain(&self, text: &str) -> ThreadId {
        self.app
            .create_thread(
                &alice(),
                NewThread {
                    title: None,
                    target: support::target("plain"),
                    text: text.to_owned(),
                },
            )
            .await
            .unwrap()
            .id
    }

    async fn event_count(&self, thread: ThreadId) -> usize {
        self.app
            .list_events(&alice(), thread, 0, 500)
            .await
            .unwrap()
            .len()
    }

    async fn hand_off(&self, thread: ThreadId, turn: &str) {
        self.app
            .end_team_turn(
                thread,
                turn,
                TurnEnd {
                    member: name("lead"),
                    outcome: TurnOutcome::Completed,
                    final_message: "done\n@a take it".to_owned(),
                    tool_handoffs: Vec::new(),
                    reason: None,
                },
            )
            .await
            .unwrap();
    }

    async fn decisions(&self, thread: ThreadId) -> Vec<Event> {
        self.app
            .list_events(&alice(), thread, 0, 500)
            .await
            .unwrap()
            .into_iter()
            .filter(|e| e.kind() == EventKind::HandoffDecided)
            .collect()
    }

    async fn row(&self, thread: ThreadId, timer: Timer) -> Option<orch_ports::InboxItem> {
        let key = NewTimer {
            id: orch_ports::InboxId(uuid::Uuid::nil()),
            after: SignedDuration::ZERO,
            timer,
        }
        .idempotency_key(thread);
        self.store.find_inbox(TIMER_SOURCE, &key).await.unwrap()
    }
}

fn decision(event: &Event) -> HandoffDecision {
    match &event.body {
        EventBody::HandoffDecided(d) => d.decision.clone(),
        other => panic!("not a decision: {other:?}"),
    }
}

#[tokio::test]
async fn the_proposal_arms_the_timers_its_preset_asks_for_in_its_own_commit() {
    let rig = Rig::new();
    let ask = rig.team(HandoffApproval::Ask).await;
    rig.hand_off(ask, "t1").await;
    assert!(
        rig.row(ask, Timer::HandoffAuto { proposal: 1 })
            .await
            .is_none()
    );
    let expiry = rig
        .row(ask, Timer::HandoffExpiry { proposal: 1 })
        .await
        .expect("the expiry is an inbox row");
    assert_eq!(expiry.status, InboxStatus::Pending);
    assert_eq!(
        expiry.available_at,
        t0().checked_add(SignedDuration::from_secs(EXPIRY.try_into().unwrap()))
            .unwrap()
    );
    assert_eq!(
        expiry.decode().unwrap(),
        InboxPayload::Timer {
            thread: ask,
            timer: Timer::HandoffExpiry { proposal: 1 }
        }
    );

    let after = rig.team(HandoffApproval::After { seconds: 20 }).await;
    rig.hand_off(after, "t1").await;
    let auto = rig
        .row(after, Timer::HandoffAuto { proposal: 1 })
        .await
        .expect("the auto timer is an inbox row");
    assert_eq!(
        auto.available_at,
        t0().checked_add(SignedDuration::from_secs(20)).unwrap()
    );
    assert!(
        rig.row(after, Timer::HandoffExpiry { proposal: 1 })
            .await
            .is_some()
    );

    // `auto` decides at once, so nobody is asked and no timer is armed
    let auto_mode = rig.team(HandoffApproval::Auto).await;
    rig.hand_off(auto_mode, "t1").await;
    assert!(
        rig.row(auto_mode, Timer::HandoffAuto { proposal: 1 })
            .await
            .is_none()
    );
    assert!(
        rig.row(auto_mode, Timer::HandoffExpiry { proposal: 1 })
            .await
            .is_none()
    );
}

#[tokio::test]
async fn the_after_timer_decides_an_undecided_hand_off_once_and_the_expiry_is_then_stale() {
    let rig = Rig::new();
    let worker = rig.worker("w1");
    let thread = rig.team(HandoffApproval::After { seconds: 20 }).await;
    rig.hand_off(thread, "t1").await;

    assert_eq!(worker.tick().await, 0, "nothing is due");
    rig.advance(19);
    assert_eq!(worker.tick().await, 0, "one second early");
    assert!(rig.decisions(thread).await.is_empty());

    rig.advance(1);
    assert_eq!(worker.tick().await, 1);
    let decided = rig.decisions(thread).await;
    assert_eq!(decided.len(), 1);
    assert_eq!(decision(&decided[0]), HandoffDecision::Auto);
    assert_eq!(decided[0].actor.r#type, ActorType::System);
    assert_eq!(
        rig.row(thread, Timer::HandoffAuto { proposal: 1 })
            .await
            .unwrap()
            .status,
        InboxStatus::Applied
    );

    // the expiry fires later and finds the hand-off decided
    rig.advance(EXPIRY);
    assert_eq!(worker.tick().await, 1);
    assert_eq!(rig.decisions(thread).await.len(), 1);
    assert_eq!(
        rig.row(thread, Timer::HandoffExpiry { proposal: 1 })
            .await
            .unwrap()
            .status,
        InboxStatus::Applied
    );
    // and the person's late answer is refused as the hand-off no longer waiting
    let late = rig
        .app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Approve)
        .await
        .unwrap_err();
    assert!(
        matches!(&late, AppError::Blocked { code, .. } if *code == "no_pending_handoff"),
        "{late:?}"
    );
}

#[tokio::test]
async fn the_expiry_decides_an_unanswered_ask_hand_off_as_expired() {
    let rig = Rig::new();
    let worker = rig.worker("w1");
    let thread = rig.team(HandoffApproval::Ask).await;
    rig.hand_off(thread, "t1").await;
    rig.advance(EXPIRY - 1);
    assert_eq!(worker.tick().await, 0);
    rig.advance(1);
    assert_eq!(worker.tick().await, 1);
    let decided = rig.decisions(thread).await;
    assert_eq!(decided.len(), 1);
    assert_eq!(decision(&decided[0]), HandoffDecision::Expired);
    assert_eq!(decided[0].actor.r#type, ActorType::System);
    let late = rig
        .app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Approve)
        .await
        .unwrap_err();
    assert!(
        matches!(&late, AppError::Blocked { code, .. } if *code == "no_pending_handoff"),
        "{late:?}"
    );
}

#[tokio::test]
async fn a_persons_answer_cancels_both_timers() {
    let rig = Rig::new();
    let worker = rig.worker("w1");
    let thread = rig.team(HandoffApproval::After { seconds: 20 }).await;
    rig.hand_off(thread, "t1").await;
    rig.app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Stop)
        .await
        .unwrap();
    let events = rig.decisions(thread).await.len();
    assert_eq!(events, 1);

    rig.advance(EXPIRY);
    assert_eq!(worker.tick().await, 2, "both rows are taken and finished");
    let after = rig.decisions(thread).await;
    assert_eq!(after.len(), 1, "no timer wrote a second decision");
    assert_eq!(decision(&after[0]), HandoffDecision::Stop);
    for timer in [
        Timer::HandoffAuto { proposal: 1 },
        Timer::HandoffExpiry { proposal: 1 },
    ] {
        assert_eq!(
            rig.row(thread, timer).await.unwrap().status,
            InboxStatus::Applied
        );
    }
}

#[tokio::test]
async fn a_message_of_the_person_ends_the_hand_off_and_its_timers_with_it() {
    let rig = Rig::new();
    let worker = rig.worker("w1");
    let thread = rig.team(HandoffApproval::After { seconds: 20 }).await;
    rig.hand_off(thread, "t1").await;
    rig.app
        .post_message(&alice(), thread, "never mind, I will".to_owned(), None)
        .await
        .unwrap();
    rig.advance(EXPIRY);
    assert_eq!(worker.tick().await, 2);
    assert!(rig.decisions(thread).await.is_empty());
}

#[tokio::test]
async fn the_timers_of_an_older_proposal_do_not_decide_a_newer_one() {
    let rig = Rig::new();
    let worker = rig.worker("w1");
    let thread = rig.team(HandoffApproval::After { seconds: 20 }).await;
    rig.hand_off(thread, "t1").await;
    rig.app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Approve)
        .await
        .unwrap();
    // the lead's turn runs again, and hands off a second time, 100 s later
    rig.app
        .apply(
            thread,
            Input::TeamDecided {
                user: alice(),
                events: vec![
                    orch_core::TeamEvent::TurnFinished {
                        member: name("a"),
                        outcome: TurnOutcome::Completed,
                    },
                    orch_core::TeamEvent::TurnStarted {
                        member: name("lead"),
                    },
                ],
            },
            None,
            None,
            None,
        )
        .await
        .unwrap();
    rig.advance(100);
    rig.hand_off(thread, "t2").await;
    // the first proposal's timers come due now; the second's auto timer is 20 s away
    assert_eq!(
        worker.tick().await,
        1,
        "the first auto timer, due since 20 s"
    );
    assert_eq!(rig.decisions(thread).await.len(), 1, "only the person's");
    rig.advance(20);
    assert_eq!(worker.tick().await, 1);
    let decided = rig.decisions(thread).await;
    assert_eq!(decided.len(), 2);
    assert_eq!(decision(&decided[1]), HandoffDecision::Auto);
}

#[tokio::test]
async fn a_restart_and_two_replicas_decide_once() {
    let rig = Rig::new();
    let thread = rig.team(HandoffApproval::After { seconds: 20 }).await;
    rig.hand_off(thread, "t1").await;
    // the process that armed the timers is gone; a new one over the same store takes the rows
    let revived = app_over(&rig.store, &rig.clock);
    let w1 = InboxWorker::new(Arc::clone(&revived), cfg(), "w1");
    let w2 = InboxWorker::new(Arc::clone(&rig.app), cfg(), "w2");
    rig.advance(20);
    assert_eq!(
        w1.tick().await + w2.tick().await,
        1,
        "one worker takes the auto row"
    );
    let decided = rig.decisions(thread).await;
    assert_eq!(decided.len(), 1);
    assert_eq!(decision(&decided[0]), HandoffDecision::Auto);
    // the expiry is taken by the other replica and finds the hand-off decided
    rig.advance(EXPIRY);
    assert_eq!(w2.tick().await + w1.tick().await, 1);
    assert_eq!(rig.decisions(thread).await.len(), 1);
    assert_eq!(w1.tick().await + w2.tick().await, 0, "applied once");
}

#[tokio::test]
async fn a_timer_of_a_thread_that_is_not_a_team_or_is_gone_changes_nothing() {
    let rig = Rig::new();
    let worker = rig.worker("w1");
    let plain = rig.plain("no team").await;
    let ghost = ThreadId(uuid::Uuid::from_u128(0xdead));
    let before = rig.event_count(plain).await;
    for (n, thread) in [plain, ghost].into_iter().enumerate() {
        let row = orch_ports::NewInbox {
            id: orch_ports::InboxId(uuid::Uuid::from_u128(0xf00d + n as u128)),
            source: TIMER_SOURCE.to_owned(),
            idempotency_key: format!("row-{n}"),
            payload: InboxPayload::Timer {
                thread,
                timer: Timer::HandoffExpiry { proposal: 1 },
            },
            correlation: None,
        };
        rig.store.receive(row, t0()).await.unwrap();
    }
    assert_eq!(worker.tick().await, 2);
    assert_eq!(rig.event_count(plain).await, before);
    for n in 0..2u128 {
        let done = rig
            .store
            .get_inbox(orch_ports::InboxId(uuid::Uuid::from_u128(0xf00d + n)))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(done.status, InboxStatus::Applied, "{done:?}");
    }
}

/// The state the thread's last `thread_state` event says.
async fn last_state(rig: &Rig, thread: ThreadId) -> orch_core::ThreadState {
    rig.app
        .list_events(&alice(), thread, 0, 500)
        .await
        .unwrap()
        .into_iter()
        .rev()
        .find_map(|e| match e.body {
            EventBody::ThreadState(s) => Some(s.state),
            _ => None,
        })
        .expect("a state was logged")
}

#[tokio::test]
async fn the_after_timer_routes_the_hand_off_and_the_thread_works_again() {
    let rig = Rig::new();
    let worker = rig.worker("w1");
    let thread = rig.team(HandoffApproval::After { seconds: 20 }).await;
    rig.hand_off(thread, "t1").await;
    assert_eq!(
        last_state(&rig, thread).await,
        orch_core::ThreadState::Blocked
    );
    assert!(rig.app.routed_team_turns(thread).await.unwrap().is_empty());

    rig.advance(20);
    assert_eq!(worker.tick().await, 1);
    let turns = rig.app.routed_team_turns(thread).await.unwrap();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].member, name("a"));
    assert_eq!(turns[0].task.text(), "take it");
    assert_eq!(
        last_state(&rig, thread).await,
        orch_core::ThreadState::Working
    );

    // the expiry and a late answer route nothing more
    rig.advance(EXPIRY);
    worker.tick().await;
    let late = rig
        .app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Approve)
        .await
        .unwrap_err();
    assert!(matches!(&late, AppError::Blocked { .. }), "{late:?}");
    assert_eq!(rig.app.routed_team_turns(thread).await.unwrap().len(), 1);
}

#[tokio::test]
async fn an_expiry_routes_nothing_and_leaves_the_thread_idle_with_the_floor_to_the_person() {
    let rig = Rig::new();
    let worker = rig.worker("w1");
    let thread = rig.team(HandoffApproval::Ask).await;
    rig.hand_off(thread, "t1").await;
    rig.advance(EXPIRY);
    assert_eq!(worker.tick().await, 1);
    assert!(rig.app.routed_team_turns(thread).await.unwrap().is_empty());
    // the owner's decisions of 2026-12-13 and 2026-12-15: the thread is `idle`, with a note, not
    // blocked and not done
    assert_eq!(last_state(&rig, thread).await, orch_core::ThreadState::Idle);
}

#[tokio::test]
async fn a_message_of_the_person_that_came_first_routes_nothing_when_the_timer_fires() {
    let rig = Rig::new();
    let worker = rig.worker("w1");
    let thread = rig.team(HandoffApproval::After { seconds: 20 }).await;
    rig.hand_off(thread, "t1").await;
    rig.app
        .post_message(&alice(), thread, "never mind, I will".to_owned(), None)
        .await
        .unwrap();
    rig.advance(20);
    worker.tick().await;
    assert!(rig.app.routed_team_turns(thread).await.unwrap().is_empty());
}

#[tokio::test]
async fn the_persons_answer_routes_once_with_their_note_and_a_second_answer_routes_nothing() {
    let rig = Rig::new();
    let thread = rig.team(HandoffApproval::Ask).await;
    rig.hand_off(thread, "t1").await;
    rig.app
        .decide_handoff(
            &alice(),
            thread,
            1,
            HandoffDecision::edit("my own words").unwrap(),
        )
        .await
        .unwrap();
    let again = rig
        .app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Approve)
        .await
        .unwrap_err();
    assert!(matches!(&again, AppError::Blocked { .. }), "{again:?}");
    let turns = rig.app.routed_team_turns(thread).await.unwrap();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].task.text(), "my own words");
    assert_eq!(
        last_state(&rig, thread).await,
        orch_core::ThreadState::Working
    );
}

#[tokio::test]
async fn auto_routes_in_the_commit_of_the_turn_and_the_last_fanned_out_member_writes_the_fan_in() {
    let rig = Rig::new();
    let thread = rig.team(HandoffApproval::Auto).await;
    let to_both = |who: &str, message: &str| TurnEnd {
        member: name(who),
        outcome: TurnOutcome::Completed,
        final_message: message.to_owned(),
        tool_handoffs: Vec::new(),
        reason: None,
    };
    rig.app
        .end_team_turn(thread, "t1", to_both("lead", "split\n@a @b one each"))
        .await
        .unwrap();
    let turns = rig.app.routed_team_turns(thread).await.unwrap();
    assert_eq!(turns.len(), 2);
    rig.app
        .end_team_turn(thread, "t2", to_both("a", "found it"))
        .await
        .unwrap();
    assert_eq!(rig.app.routed_team_turns(thread).await.unwrap().len(), 1);
    rig.app
        .end_team_turn(thread, "t3", to_both("b", "fixed it"))
        .await
        .unwrap();
    let turns = rig.app.routed_team_turns(thread).await.unwrap();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].member, name("lead"));
    let told = turns[0].task.text();
    assert!(
        told.contains("found it") && told.contains("fixed it"),
        "{told}"
    );
    // the same end again writes nothing and a stale member's turn is refused
    let again = rig
        .app
        .end_team_turn(thread, "t3", to_both("b", "fixed it"))
        .await
        .unwrap_err();
    assert!(matches!(&again, AppError::Blocked { .. }), "{again:?}");
    assert_eq!(rig.app.routed_team_turns(thread).await.unwrap().len(), 1);
}
