//! A schedule that follows its person (draft ADR amendment to the schedules ADR, S5 of the design "API key roles and
//! schedule binding"): a person-made schedule fires with the roles of its ceiling that the person holds now; a person
//! not seen lately holds it with no claim; the kill switch holds it with no claim and spends nothing; erasing the
//! account stops the schedules first, so a firing in flight makes no thread after it; a stopped schedule the agent
//! keeps is deleted at the agent, retried while the agent is down, and its firings are dropped meanwhile.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use jiff::{SignedDuration, Timestamp};
use orch_app::{
    AccountEraseSettings, AccountRefusal, AgentScope, ApiKeyRequest, ApiKeySettings, AppConfig,
    AppError, KillSwitchSettings, NewSchedule, Permission, PersonRolesSettings, Policy, RoleGrant,
    TimetableInput,
};
use orch_core::{
    AgentId, AgentTaskState, FiringRefusal, Schedule, ScheduleSource, ScheduleState, StoppedReason,
    UserId,
};
use orch_ports::memory::{MemoryApiKeys, MemoryPersonBlocks, MemoryPersonRoles};
use orch_ports::{
    ApiKeyRolesMode, PersonRoles, PersonRolesError, Principal, Role, ScheduleStore as _,
    ScheduledFiring, SeenRoles, ThreadListing, ThreadStore as _,
};
use support::World;
use tokio::sync::Notify;

fn grant(permissions: &[Permission]) -> RoleGrant {
    RoleGrant {
        max_network_tier: None,
        permissions: permissions.iter().copied().collect::<BTreeSet<_>>(),
        agents: AgentScope::All,
        max_tier: None,
        models: None,
    }
}

fn policy() -> Policy {
    let maker = [
        Permission::ApiKeyCreate,
        Permission::AccountDelete,
        Permission::ThreadRead,
        Permission::ThreadWrite,
        Permission::AgentRead,
        Permission::AgentInvoke,
    ];
    Policy::new(
        BTreeMap::from([
            (Role::new("maker"), grant(&maker)),
            // roles that let a schedule do nothing more
            (Role::new("viewer"), grant(&[Permission::ThreadRead])),
            (Role::new("extra"), grant(&[Permission::AgentRead])),
            (
                Role::new("operator"),
                grant(&[
                    Permission::Admin,
                    Permission::ThreadRead,
                    Permission::ThreadWrite,
                    Permission::AgentRead,
                    Permission::AgentInvoke,
                ]),
            ),
        ]),
        None,
    )
    .unwrap()
}

fn with_roles(user: &str, roles: &[&str]) -> Principal {
    Principal {
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new(user))
    }
}

fn ana() -> Principal {
    with_roles("ana@example.test", &["maker"])
}

fn operator() -> Principal {
    with_roles("operator@example.test", &["operator"])
}

/// A store of seen roles whose next `current` waits at a gate: a firing that has read its schedule, parked just before
/// its claim.
#[derive(Clone)]
struct Gated {
    inner: MemoryPersonRoles,
    armed: Arc<AtomicBool>,
    parked: Arc<Notify>,
    release: Arc<Notify>,
}

impl PersonRoles for Gated {
    async fn record(
        &self,
        person: &UserId,
        roles: &[String],
        now: Timestamp,
        stale_before: Timestamp,
    ) -> Result<bool, PersonRolesError> {
        self.inner.record(person, roles, now, stale_before).await
    }

    async fn current(&self, person: &UserId) -> Result<Option<SeenRoles>, PersonRolesError> {
        if self.armed.swap(false, Ordering::SeqCst) {
            self.parked.notify_one();
            self.release.notified().await;
        }
        self.inner.current(person).await
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, PersonRolesError> {
        self.inner.erase_person(person).await
    }
}

/// A kill-switch store whose `call`th `is_blocked` waits at a gate. A firing asks once before its claim and once as it
/// writes its message, so parking on the second call parks a firing **between its claim and its write**.
#[derive(Clone)]
struct GatedBlocks {
    inner: MemoryPersonBlocks,
    calls: Arc<AtomicUsize>,
    park_on: usize,
    parked: Arc<Notify>,
    release: Arc<Notify>,
}

impl orch_ports::PersonBlocks for GatedBlocks {
    async fn block(&self, block: &orch_ports::NewBlock) -> Result<bool, orch_ports::BlockError> {
        self.inner.block(block).await
    }

    async fn is_blocked(&self, person: &UserId) -> Result<bool, orch_ports::BlockError> {
        if self.calls.fetch_add(1, Ordering::SeqCst) + 1 == self.park_on {
            self.parked.notify_one();
            self.release.notified().await;
        }
        self.inner.is_blocked(person).await
    }

    async fn lift(
        &self,
        person: &UserId,
        by: &UserId,
        at: Timestamp,
        reason: &str,
    ) -> Result<bool, orch_ports::BlockError> {
        self.inner.lift(person, by, at, reason).await
    }

    async fn list(&self) -> Result<Vec<orch_ports::Block>, orch_ports::BlockError> {
        self.inner.list().await
    }

    async fn blocks_of(
        &self,
        person: &UserId,
    ) -> Result<Vec<orch_ports::Block>, orch_ports::BlockError> {
        self.inner.blocks_of(person).await
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, orch_ports::BlockError> {
        self.inner.erase_person(person).await
    }
}

struct Fixture {
    world: World,
    app: Arc<support::TestApp>,
    roles: MemoryPersonRoles,
    blocks: MemoryPersonBlocks,
    keys: MemoryApiKeys,
}

fn config(roles: impl PersonRoles, blocks: &MemoryPersonBlocks, keys: &MemoryApiKeys) -> AppConfig {
    AppConfig {
        policy: policy(),
        api_keys: Some(ApiKeySettings::new(keys.clone())),
        person_roles: Some(PersonRolesSettings::new(roles, 168)),
        kill_switch: Some(KillSwitchSettings::new(blocks.clone())),
        account_erase: Some(
            AccountEraseSettings::new(
                90,
                "Delete it at the identity provider.",
                b"schedule-following-pseudonym-key-0123456789abcdef",
            )
            .unwrap(),
        ),
        ..AppConfig::default()
    }
}

fn fixture() -> Fixture {
    let (roles, blocks, keys) = (
        MemoryPersonRoles::new(),
        MemoryPersonBlocks::new(),
        MemoryApiKeys::new(),
    );
    let world = World::new();
    let app = world.app_with(config(roles.clone(), &blocks, &keys));
    Fixture {
        world,
        app,
        roles,
        blocks,
        keys,
    }
}

fn daily(agent: &str) -> NewSchedule {
    NewSchedule {
        agent: AgentId::new(agent),
        prompt: "news".to_owned(),
        timetable: TimetableInput::Cron {
            expr: "0 9 * * *".to_owned(),
            zone: "UTC".to_owned(),
        },
        source: None,
    }
}

fn days(n: i64) -> SignedDuration {
    SignedDuration::from_hours(24 * n)
}

async fn read(f: &Fixture, who: &Principal, s: &Schedule) -> Schedule {
    f.app.get_schedule(who, &s.id).await.unwrap()
}

fn held(f: &Fixture, reason: FiringRefusal) -> u64 {
    f.app
        .schedule_stats()
        .held
        .iter()
        .find(|(r, _)| *r == reason)
        .unwrap()
        .1
}

fn role_names(p: &Principal) -> Vec<String> {
    p.roles.iter().map(|r| r.as_str().to_owned()).collect()
}

// ------------------------------------------------------------------------------------ follows the person

#[tokio::test]
async fn a_person_made_schedule_is_allowed_the_roles_of_its_ceiling_that_the_person_holds_now() {
    let f = fixture();
    let made_with = with_roles("ana@example.test", &["maker", "viewer", "extra"]);
    let s = f
        .app
        .create_schedule(&made_with, daily("coder"))
        .await
        .unwrap();
    assert_eq!(s.roles, ["extra", "maker", "viewer"]);
    let due = s.next_due.unwrap();

    // the person's next call: the identity provider took `viewer` and `extra`, and gave `operator` besides
    f.app
        .record_person_roles(&with_roles("ana@example.test", &["maker", "operator"]))
        .await;
    let who = f.app.schedule_principal(&s).await.unwrap();
    // never more than the ceiling, and never more than the person holds now
    assert_eq!(role_names(&who), ["maker"]);
    assert_eq!(f.app.fire_due_schedules(due, 10).await, 1);
    assert!(read(&f, &ana(), &s).await.thread.is_some());

    // the person loses what a firing needs: the next one is allowed what remains, which is nothing it needs
    f.app
        .record_person_roles(&with_roles("ana@example.test", &["viewer"]))
        .await;
    let next = read(&f, &ana(), &s).await.next_due.unwrap();
    assert_eq!(f.app.fire_due_schedules(next, 10).await, 0);
    let got = read(&f, &ana(), &s).await;
    assert!(matches!(
        got.state,
        ScheduleState::Stopped {
            reason: StoppedReason::PermissionLost,
            ..
        }
    ));
}

#[tokio::test]
async fn a_deployment_that_records_no_roles_keeps_the_ceiling_alone() {
    let f = fixture();
    let off = f.world.app_with(AppConfig {
        policy: policy(),
        ..AppConfig::default()
    });
    let s = off.create_schedule(&ana(), daily("coder")).await.unwrap();
    assert_eq!(
        role_names(&off.schedule_principal(&s).await.unwrap()),
        ["maker"]
    );
    assert_eq!(off.fire_due_schedules(s.next_due.unwrap(), 10).await, 1);
}

// ------------------------------------------------------------------------------------------ stale pause

#[tokio::test]
async fn a_person_not_seen_past_the_max_age_holds_the_schedule_with_no_claim_until_a_sign_in() {
    let f = fixture();
    let s = f.app.create_schedule(&ana(), daily("coder")).await.unwrap();
    let due = s.next_due.unwrap();
    // last seen thirty days ago
    let old = Timestamp::now() - days(30);
    f.roles
        .record(&ana().user, &["maker".to_owned()], old, old)
        .await
        .unwrap();

    assert_eq!(f.app.fire_due_schedules(due, 10).await, 0);
    let got = read(&f, &ana(), &s).await;
    assert_eq!(got.state, ScheduleState::Active);
    // no claim: armed for the same time, nothing spent, no thread, and it says why
    assert_eq!(got.next_due, Some(due));
    assert_eq!(got.last_fired, None);
    assert_eq!(got.thread, None);
    assert_eq!(got.last_refusal.unwrap().reason, FiringRefusal::RolesStale);
    // a pass that finds it held again counts nothing more
    assert_eq!(f.app.fire_due_schedules(due + days(1), 10).await, 0);
    assert_eq!(held(&f, FiringRefusal::RolesStale), 1);

    // the person signs in, and it fires once, late
    f.app.record_person_roles(&ana()).await;
    assert_eq!(f.app.fire_due_schedules(due + days(1), 10).await, 1);
    let got = read(&f, &ana(), &s).await;
    assert!(got.thread.is_some());
    assert!(got.next_due.unwrap() > due + days(1));
    // the firing that succeeded clears the refusal that held the one before
    assert_eq!(got.last_refusal, None);
    assert_eq!(f.app.fire_due_schedules(due + days(1), 10).await, 0);
}

#[tokio::test]
async fn a_person_never_seen_holds_the_schedule_as_well() {
    let f = fixture();
    let s = f.app.create_schedule(&ana(), daily("coder")).await.unwrap();
    assert_eq!(f.app.fire_due_schedules(s.next_due.unwrap(), 10).await, 0);
    let got = read(&f, &ana(), &s).await;
    assert_eq!(got.state, ScheduleState::Active);
    assert_eq!(got.next_due, s.next_due);
}

// ------------------------------------------------------------------------------------ the kill switch hold

#[tokio::test]
async fn a_blocked_persons_at_schedule_is_still_armed_after_the_lift_and_fires_once_late() {
    let f = fixture();
    f.app.record_person_roles(&ana()).await;
    let at = Timestamp::now() + SignedDuration::from_hours(1);
    let s = f
        .app
        .create_schedule(
            &ana(),
            NewSchedule {
                timetable: TimetableInput::At(at),
                ..daily("coder")
            },
        )
        .await
        .unwrap();
    f.app.record_person_roles(&operator()).await;
    f.app
        .block_person(&operator(), "ana@example.test", "mining")
        .await
        .unwrap();

    // the time comes and goes while blocked (for less than a day): no claim, no spend
    let soon = at + SignedDuration::from_hours(2);
    assert_eq!(f.app.fire_due_schedules(soon, 10).await, 0);
    let got = read(&f, &ana(), &s).await;
    assert_eq!(got.state, ScheduleState::Active);
    assert_eq!(got.next_due, Some(at), "an `at` schedule is not spent");
    assert_eq!(got.last_fired, None);
    assert_eq!(got.thread, None);
    assert_eq!(got.last_refusal.unwrap().reason, FiringRefusal::Blocked);
    assert_eq!(held(&f, FiringRefusal::Blocked), 1);

    f.app
        .unblock_person(&operator(), "ana@example.test", "reviewed")
        .await
        .unwrap();
    // it fires once, late, and is spent
    assert_eq!(f.app.fire_due_schedules(soon, 10).await, 1);
    let got = read(&f, &ana(), &s).await;
    assert!(got.thread.is_some());
    assert_eq!(got.next_due, None);
    assert_eq!(got.last_refusal, None, "the firing cleared the refusal");
    assert_eq!(f.app.fire_due_schedules(at + days(4), 10).await, 0);
}

#[tokio::test]
async fn a_held_at_schedule_more_than_a_day_late_is_missed_without_firing() {
    let f = fixture();
    f.app.record_person_roles(&ana()).await;
    let at = Timestamp::now() + SignedDuration::from_hours(1);
    let s = f
        .app
        .create_schedule(
            &ana(),
            NewSchedule {
                timetable: TimetableInput::At(at),
                ..daily("coder")
            },
        )
        .await
        .unwrap();
    f.app.record_person_roles(&operator()).await;
    f.app
        .block_person(&operator(), "ana@example.test", "mining")
        .await
        .unwrap();

    // exactly a day late is still waiting; past a day it is stopped as missed
    assert_eq!(
        f.app
            .fire_due_schedules(at + SignedDuration::from_hours(24), 10)
            .await,
        0
    );
    assert_eq!(read(&f, &ana(), &s).await.next_due, Some(at));
    assert_eq!(
        f.app
            .fire_due_schedules(at + SignedDuration::from_hours(25), 10)
            .await,
        0
    );
    let got = read(&f, &ana(), &s).await;
    assert!(
        matches!(
            got.state,
            ScheduleState::Stopped {
                reason: StoppedReason::Missed,
                ..
            }
        ),
        "{:?}",
        got.state
    );
    assert_eq!(got.next_due, None, "spent");
    let counted = f
        .app
        .schedule_stats()
        .stopped
        .iter()
        .find(|(r, _)| *r == StoppedReason::Missed)
        .unwrap()
        .1;
    assert_eq!(counted, 1);
    assert_eq!(got.last_fired, None, "and never fired");
    assert_eq!(got.thread, None);
    assert_eq!(got.last_refusal.unwrap().reason, FiringRefusal::Blocked);

    // the lift finds nothing to fire
    f.app
        .unblock_person(&operator(), "ana@example.test", "reviewed")
        .await
        .unwrap();
    assert_eq!(f.app.fire_due_schedules(at + days(3), 10).await, 0);
    assert_eq!(read(&f, &ana(), &s).await.thread, None);
}

#[tokio::test]
async fn a_held_recurring_schedule_has_no_lateness_limit() {
    let f = fixture();
    let s = f.app.create_schedule(&ana(), daily("coder")).await.unwrap();
    let due = s.next_due.unwrap();
    let old = Timestamp::now() - days(30);
    f.roles
        .record(&ana().user, &["maker".to_owned()], old, old)
        .await
        .unwrap();
    assert_eq!(f.app.fire_due_schedules(due + days(5), 10).await, 0);
    assert_eq!(read(&f, &ana(), &s).await.next_due, Some(due));
    f.app.record_person_roles(&ana()).await;
    assert_eq!(f.app.fire_due_schedules(due + days(5), 10).await, 1);
}

#[tokio::test]
async fn an_admin_is_not_held_but_a_person_who_lost_admin_is() {
    let f = fixture();
    let op = operator();
    f.app.record_person_roles(&op).await;
    let s = f.app.create_schedule(&op, daily("coder")).await.unwrap();
    // a block that names the operator (a row written by hand, as `block_person` refuses one)
    f.blocks
        .block(&orch_ports::NewBlock {
            id: orch_ports::BlockId(uuid::Uuid::now_v7()),
            person: op.user.clone(),
            by: UserId::new("second@example.test"),
            at: Timestamp::now(),
            reason: "r".to_owned(),
        })
        .await
        .unwrap();
    let due = s.next_due.unwrap();
    assert_eq!(f.app.fire_due_schedules(due, 10).await, 1);

    // the identity provider took `operator` away: the person is judged as they are now
    f.app
        .record_person_roles(&with_roles("operator@example.test", &["maker"]))
        .await;
    let next = read(&f, &op, &s).await.next_due.unwrap();
    assert_eq!(f.app.fire_due_schedules(next, 10).await, 0);
    let got = read(&f, &op, &s).await;
    assert_eq!(got.state, ScheduleState::Active);
    assert_eq!(got.next_due, Some(next));
    assert_eq!(got.last_refusal.unwrap().reason, FiringRefusal::Blocked);
}

use orch_ports::PersonBlocks as _;

// ------------------------------------------------------------------------------------------- erase

#[tokio::test]
async fn a_firing_in_flight_creates_no_thread_after_the_account_is_erased() {
    let (roles, blocks, keys) = (
        MemoryPersonRoles::new(),
        MemoryPersonBlocks::new(),
        MemoryApiKeys::new(),
    );
    let gate = Gated {
        inner: roles.clone(),
        armed: Arc::new(AtomicBool::new(false)),
        parked: Arc::new(Notify::new()),
        release: Arc::new(Notify::new()),
    };
    let world = World::new();
    let app = world.app_with(config(gate.clone(), &blocks, &keys));
    app.record_person_roles(&ana()).await;
    let s = app.create_schedule(&ana(), daily("coder")).await.unwrap();
    let due = s.next_due.unwrap();

    // the firing reads its schedule and parks just before its claim
    gate.armed.store(true, Ordering::SeqCst);
    let firing = {
        let app = Arc::clone(&app);
        tokio::spawn(async move { app.fire_due_schedules(due, 10).await })
    };
    gate.parked.notified().await;

    // the account is erased meanwhile
    app.erase_account(&ana(), "ana@example.test", "ana@example.test")
        .await
        .unwrap();
    gate.release.notify_one();

    assert_eq!(firing.await.unwrap(), 0, "the claim lost");
    let threads = world
        .store
        .list_threads(&ana().user, ThreadListing::recent(None, 10, true))
        .await
        .unwrap();
    assert!(threads.is_empty(), "no thread after the erase");
    assert!(app.list_schedules(&ana(), None).await.unwrap().is_empty());
    // the stop came first
    let stopped = app
        .schedule_stats()
        .stopped
        .iter()
        .find(|(r, _)| *r == StoppedReason::PersonErased)
        .unwrap()
        .1;
    assert_eq!(stopped, 1);
}

#[tokio::test]
async fn a_firing_claimed_before_the_erase_writes_its_thread_before_the_erase_erases() {
    let (roles, keys) = (MemoryPersonRoles::new(), MemoryApiKeys::new());
    let blocks = MemoryPersonBlocks::new();
    let gated = GatedBlocks {
        inner: blocks.clone(),
        calls: Arc::new(AtomicUsize::new(0)),
        park_on: 2,
        parked: Arc::new(Notify::new()),
        release: Arc::new(Notify::new()),
    };
    let world = World::new();
    let mut cfg = config(roles, &blocks, &keys);
    cfg.kill_switch = Some(KillSwitchSettings::new(gated.clone()));
    let app = world.app_with(cfg);
    app.record_person_roles(&ana()).await;
    let s = app.create_schedule(&ana(), daily("coder")).await.unwrap();
    let due = s.next_due.unwrap();

    // the firing has claimed the schedule and is about to write its thread message
    let firing = {
        let app = Arc::clone(&app);
        tokio::spawn(async move { app.fire_due_schedules(due, 10).await })
    };
    gated.parked.notified().await;
    assert_eq!(read_app(&app, &s).await.thread, None, "nothing written yet");

    // the erase meets the firing in flight: refused as busy, with nothing erased, and the schedule stays stopped
    let err = app
        .erase_account(&ana(), "ana@example.test", "ana@example.test")
        .await
        .unwrap_err();
    assert!(
        matches!(err, AppError::Account(AccountRefusal::Busy { running: 1 })),
        "{err:?}"
    );
    assert!(matches!(
        read_app(&app, &s).await.state,
        ScheduleState::Stopped {
            reason: StoppedReason::PersonErased,
            ..
        }
    ));

    // the firing writes its message; the erase, made again, erases it with the rest
    gated.release.notify_one();
    assert_eq!(firing.await.unwrap(), 1);
    let threads = world
        .store
        .list_threads(&ana().user, ThreadListing::recent(None, 10, true))
        .await
        .unwrap();
    assert_eq!(threads.len(), 1, "the firing wrote before the erase");
    // the thread's job runs to its end, and then the erase, made again, erases the thread with the rest
    let running = support::spawn_dispatcher(&app, support::fast(), "worker");
    let mut erased = false;
    for _ in 0..200 {
        match app
            .erase_account(&ana(), "ana@example.test", "ana@example.test")
            .await
        {
            Ok(_) => {
                erased = true;
                break;
            }
            Err(AppError::Account(AccountRefusal::Busy { .. })) => {
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            }
            Err(e) => panic!("{e:?}"),
        }
    }
    running.shutdown().await;
    assert!(erased, "the erase went through once the job ended");
    let threads = world
        .store
        .list_threads(&ana().user, ThreadListing::recent(None, 10, true))
        .await
        .unwrap();
    assert!(threads.is_empty(), "no thread after the erase");
    assert!(app.list_schedules(&ana(), None).await.unwrap().is_empty());
}

async fn read_app(app: &support::TestApp, s: &Schedule) -> Schedule {
    app.get_schedule(&ana(), &s.id).await.unwrap()
}

/// An agent-kept schedule with a finished firing at the agent, and an app whose `call`th kill-switch question parks.
fn agent_kept_fixture(park_on: usize) -> (Arc<support::TestApp>, World, GatedBlocks) {
    let (roles, keys) = (MemoryPersonRoles::new(), MemoryApiKeys::new());
    let blocks = MemoryPersonBlocks::new();
    let gated = GatedBlocks {
        inner: blocks.clone(),
        calls: Arc::new(AtomicUsize::new(0)),
        park_on,
        parked: Arc::new(Notify::new()),
        release: Arc::new(Notify::new()),
    };
    let world = World::new();
    let mut cfg = config(roles, &blocks, &keys);
    cfg.kill_switch = Some(KillSwitchSettings::new(gated.clone()));
    let app = world.app_with(cfg);
    world.agent.keep_schedules("coder", None);
    world.agent.set_firings(
        "coder",
        vec![firing_of("r-1", "2026-12-06T09:00:00Z", "t1")],
    );
    (app, world, gated)
}

#[tokio::test]
async fn an_agent_kept_firing_in_flight_makes_the_erase_busy_until_its_thread_is_written() {
    let (app, world, gated) = agent_kept_fixture(2);
    app.record_person_roles(&ana()).await;
    let s = app.create_schedule(&ana(), daily("coder")).await.unwrap();
    assert_eq!(s.source, ScheduleSource::Agent);
    let since = Timestamp::now() - SignedDuration::from_hours(1);

    // the pass has marked the firing and is about to write its thread message
    let importing = {
        let app = Arc::clone(&app);
        tokio::spawn(async move { app.import_agent_firings(since, 100).await })
    };
    gated.parked.notified().await;
    assert_eq!(read_app(&app, &s).await.thread, None, "nothing written yet");

    // the erase meets the firing in flight: refused as busy, with nothing erased
    let err = app
        .erase_account(&ana(), "ana@example.test", "ana@example.test")
        .await
        .unwrap_err();
    assert!(
        matches!(err, AppError::Account(AccountRefusal::Busy { running: 1 })),
        "{err:?}"
    );

    // the firing writes its message, and the mark ends
    gated.release.notify_one();
    assert_eq!(importing.await.unwrap(), 1);
    let threads = world
        .store
        .list_threads(&ana().user, ThreadListing::recent(None, 10, true))
        .await
        .unwrap();
    assert_eq!(threads.len(), 1, "the firing wrote before the erase");
    let in_flight = world
        .store
        .firings_in_flight(&ana().user, Timestamp::now())
        .await
        .unwrap();
    assert_eq!(in_flight, 0, "the mark ended");
}

#[tokio::test]
async fn an_agent_kept_firing_of_a_schedule_stopped_by_the_erase_writes_no_thread() {
    // parks at the first kill-switch question: after the schedule was read, before the mark
    let (app, world, gated) = agent_kept_fixture(1);
    app.record_person_roles(&ana()).await;
    app.create_schedule(&ana(), daily("coder")).await.unwrap();
    let since = Timestamp::now() - SignedDuration::from_hours(1);
    let importing = {
        let app = Arc::clone(&app);
        tokio::spawn(async move { app.import_agent_firings(since, 100).await })
    };
    gated.parked.notified().await;

    // the account is erased meanwhile: the schedule is stopped first, and nothing is in flight
    app.erase_account(&ana(), "ana@example.test", "ana@example.test")
        .await
        .unwrap();
    gated.release.notify_one();

    assert_eq!(importing.await.unwrap(), 0, "no mark, no write");
    let threads = world
        .store
        .list_threads(&ana().user, ThreadListing::recent(None, 10, true))
        .await
        .unwrap();
    assert!(threads.is_empty(), "no thread after the erase");
}

#[tokio::test]
async fn an_erase_stops_the_schedules_before_it_deletes_them() {
    let f = fixture();
    f.app.record_person_roles(&ana()).await;
    f.world.agent.keep_schedules("coder", None);
    let s = f.app.create_schedule(&ana(), daily("coder")).await.unwrap();
    assert_eq!(s.source, ScheduleSource::Agent);
    // the agent cannot be asked, so the delete step of the erase fails after the stop
    f.world.agent.set_card_down("coder", true);
    let err = f
        .app
        .erase_account(&ana(), "ana@example.test", "ana@example.test")
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Upstream { .. }), "{err:?}");
    let got = read(&f, &ana(), &s).await;
    assert!(matches!(
        got.state,
        ScheduleState::Stopped {
            reason: StoppedReason::PersonErased,
            ..
        }
    ));
    assert_eq!(got.next_due, None);
}

// ----------------------------------------------------------------------------- the agent-kept reaper

fn firing_of(remote: &str, due: &str, task: &str) -> ScheduledFiring {
    ScheduledFiring {
        remote_id: remote.to_owned(),
        due: due.to_owned(),
        task_id: task.to_owned(),
        state: AgentTaskState::Completed,
        answer: "done".to_owned(),
    }
}

#[tokio::test]
async fn a_stopped_agent_kept_schedule_is_deleted_at_the_agent_and_retried_while_the_agent_is_down()
{
    let f = fixture();
    f.app.record_person_roles(&ana()).await;
    f.world.agent.keep_schedules("coder", None);
    let s = f.app.create_schedule(&ana(), daily("coder")).await.unwrap();
    assert_eq!(f.world.agent.kept_schedule_ids("coder"), ["r-1"]);
    let since = Timestamp::now() - SignedDuration::from_hours(1);
    f.world.agent.set_firings(
        "coder",
        vec![firing_of("r-1", "2026-12-06T09:00:00Z", "t1")],
    );

    // the person loses what a firing needs; the agent's firing is refused and the schedule stops
    f.app
        .record_person_roles(&with_roles("ana@example.test", &["viewer"]))
        .await;
    assert_eq!(f.app.import_agent_firings(since, 100).await, 0);
    let got = read(&f, &ana(), &s).await;
    assert!(matches!(
        got.state,
        ScheduleState::Stopped {
            reason: StoppedReason::PermissionLost,
            ..
        }
    ));
    // the copy at the agent is deleted at the next pass, and the agent is down: it is retried, and the firing that
    // comes meanwhile is dropped, not recorded
    f.world.agent.set_card_down("coder", true);
    assert_eq!(f.app.import_agent_firings(since, 100).await, 0);
    assert_eq!(f.world.agent.kept_schedule_ids("coder"), ["r-1"]);
    f.world.agent.set_card_down("coder", false);
    // the person is back with everything, and the dropped firing is still not recorded for a stopped schedule
    f.app.record_person_roles(&ana()).await;
    assert_eq!(f.app.import_agent_firings(since, 100).await, 0);
    assert!(
        f.world.agent.kept_schedule_ids("coder").is_empty(),
        "deleted at the agent"
    );
    let got = read(&f, &ana(), &s).await;
    assert_eq!(got.thread, None, "no firing was recorded");
    assert!(matches!(got.state, ScheduleState::Stopped { .. }));
    // asked once: a later pass makes no call at the agent
    let calls = f.world.agent.calls().len();
    assert_eq!(f.app.import_agent_firings(since, 100).await, 0);
    let schedule_calls = |n: usize| {
        f.world
            .agent
            .calls()
            .iter()
            .skip(n)
            .filter(|c| matches!(c, orch_ports::memory::Call::Schedule { .. }))
            .count()
    };
    assert_eq!(schedule_calls(calls), 0);
}

// ------------------------------------------------------------------------- a key's schedule stays here

#[tokio::test]
async fn a_schedule_made_with_a_key_is_the_orchestrators_and_the_agent_is_refused() {
    let f = fixture();
    f.world.agent.keep_schedules("coder", None);
    let created = f
        .app
        .create_api_key(
            &ana(),
            ApiKeyRequest {
                name: "CI".to_owned(),
                scopes: ["thread.write".to_owned(), "agent.invoke".to_owned()]
                    .into_iter()
                    .collect(),
                expires_in_days: Some(30),
                roles_mode: ApiKeyRolesMode::Snapshot,
            },
        )
        .await
        .unwrap();
    let key = f.app.authenticate_api_key(created.secret()).await.unwrap();

    // the agent offers schedules, and a key's schedule is the orchestrator's all the same
    let s = f.app.create_schedule(&key, daily("coder")).await.unwrap();
    assert_eq!(s.source, ScheduleSource::Orchestrator);
    assert!(f.world.agent.kept_schedule_ids("coder").is_empty());

    let asked = NewSchedule {
        source: Some(ScheduleSource::Agent),
        ..daily("coder")
    };
    match f
        .app
        .create_schedule(&key, asked.clone())
        .await
        .unwrap_err()
    {
        AppError::Schedule(r) => {
            assert_eq!(r.code(), "agent_schedules_not_for_keys");
            assert_eq!(r.at(), "source");
        }
        other => panic!("{other:?}"),
    }
    assert!(f.world.agent.kept_schedule_ids("coder").is_empty());
    // a person's own credential still may
    let by_person = f.app.create_schedule(&ana(), asked).await.unwrap();
    assert_eq!(by_person.source, ScheduleSource::Agent);
    let _ = &f.keys;
}
