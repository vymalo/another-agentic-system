//! Erasing an account through the application (ADR 0098): the permission, the confirmation and the
//! account are checked before anything is touched, a job refuses it, what lives elsewhere is revoked
//! first and a provider that cannot be reached stops the erase before any content goes, everything the
//! person owns goes and nobody else's, the counts stay under a pseudonym until their time, a second call
//! is a 404, and late inputs for the erased threads are dropped and counted.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use jiff::{SignedDuration, Timestamp};
use orch_app::{
    AccountEraseSettings, AccountRefusal, App, AppConfig, AppError, InboxConfig, InboxWorker,
    LateSource, LinkSettings, Permission, Policy, RoleGrant, SkillLibrarySettings,
};
use orch_cell::Cell;
use orch_core::cloud_agent::CloudAgentSkill;
use orch_core::skill_library::{SkillDraft, SkillId, SkillSource};
use orch_core::{
    AccountId, Actor, AgentId, AgentTarget, Classify, ErrorClass, EventBody, ModelUsageTotalData,
    SkillLimits, ThreadId, ThreadState, Timer, TokenCounts, UsageMonth, UserId, UserMessageData,
};
use orch_ports::memory::{
    FixedClock, MemoryArtifacts, MemorySkillLibrary, MemoryStore, MemoryWakeup, ScriptedAgent,
    SeqIds,
};
use orch_ports::{
    AccountLink, ArtifactMeta, ArtifactStore, Commit, ExternalId, ExternalLogin, InboxId,
    InboxPayload, InboxStatus, LibraryRoom, LinkFlow, LinkFlowError, LinkProvider, LinkRemoved,
    LinkStart, LinkState, NewEvent, NewInbox, NewThreadRecord, PortSet, Principal, RefuseAll, Role,
    SkillLibrary as _, ThreadStore, UsageLedger as _,
};
use orch_workers::{UsageSweepConfig, UsageSweepWorker};
use support::{alice, directory};

/// The key the pseudonyms of every test are made under: a sentinel that must be in no answer, no error
/// and no log.
const KEY: &str = "SENTINEL-pseudonym-key-0123456789abcdef";
const NOW: &str = "2026-10-28T12:00:00Z";

type Ports = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    FixedClock,
    SeqIds,
    orch_ports::NoModel,
    orch_ports::FixedRegistry,
    RefuseAll,
    MemoryArtifacts,
>;

// ---- a GitHub that can be told to be down -------------------------------------------------------

#[derive(Default)]
struct Script {
    asked: Vec<String>,
    linked: bool,
    down: bool,
}

#[derive(Clone, Default)]
struct Github(Arc<Cell<Script>>);

impl Github {
    fn linked() -> Self {
        let github = Github::default();
        github.0.with(|s| s.linked = true);
        github
    }
    fn asked(&self) -> Vec<String> {
        self.0.with(|s| s.asked.clone())
    }
    fn down(&self, down: bool) {
        self.0.with(|s| s.down = down);
    }
    fn linked_now(&self) -> bool {
        self.0.with(|s| s.linked)
    }
}

fn octocat(owner: &UserId) -> AccountLink {
    let at = Timestamp::from_second(1_800_000_000).unwrap();
    AccountLink::from_stored(
        owner.clone(),
        LinkProvider::GitHub,
        ExternalId::new(583_231),
        ExternalLogin::new("octocat").unwrap(),
        LinkState::Linked,
        at,
        at,
    )
}

impl LinkFlow for Github {
    fn providers(&self) -> Vec<LinkProvider> {
        vec![LinkProvider::GitHub]
    }
    async fn status(
        &self,
        owner: &UserId,
        _: LinkProvider,
    ) -> Result<Option<AccountLink>, LinkFlowError> {
        Ok(self.0.with(|s| {
            s.asked.push("status".into());
            s.linked.then(|| octocat(owner))
        }))
    }
    async fn begin(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: &str,
        _: Timestamp,
    ) -> Result<LinkStart, LinkFlowError> {
        Err(LinkFlowError::NotConfigured)
    }
    async fn complete(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: &str,
        _: &str,
        _: Timestamp,
    ) -> Result<AccountLink, LinkFlowError> {
        Err(LinkFlowError::NotConfigured)
    }
    async fn unlink(
        &self,
        _: &UserId,
        _: LinkProvider,
        force: bool,
        _: Timestamp,
    ) -> Result<LinkRemoved, LinkFlowError> {
        self.0.with(|s| {
            s.asked.push(format!("unlink force={force}"));
            if s.down && !force {
                return Err(LinkFlowError::ProviderUnavailable);
            }
            s.linked = false;
            Ok(LinkRemoved {
                revoked_at_provider: true,
            })
        })
    }
    async fn lease(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: jiff::SignedDuration,
        _: Timestamp,
    ) -> Result<orch_ports::TokenLease, LinkFlowError> {
        Err(LinkFlowError::NotConfigured)
    }
}

// ---- the deployment -------------------------------------------------------------------------------

fn settings() -> AccountEraseSettings {
    AccountEraseSettings::new(
        90,
        "Delete your account at the identity provider.",
        KEY.as_bytes(),
    )
    .unwrap()
}

fn policy() -> Policy {
    let eraser = |extra: &[Permission]| RoleGrant {
        permissions: [Permission::AccountDelete, Permission::ThreadRead]
            .into_iter()
            .chain(extra.iter().copied())
            .collect(),
        ..RoleGrant::none()
    };
    Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (Role::new("eraser"), eraser(&[])),
            (Role::new("boss"), eraser(&[Permission::Admin])),
        ]),
        Some(Role::new("user")),
    )
    .unwrap()
}

fn who(email: &str, roles: &[&str]) -> Principal {
    Principal {
        subject: None,
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new(email))
    }
}

fn ana() -> Principal {
    who("ana@example.test", &["eraser"])
}

fn ben() -> Principal {
    who("ben@example.test", &["eraser"])
}

struct Rig {
    clock: FixedClock,
    store: MemoryStore,
    files: MemoryArtifacts,
    app: Arc<App<Ports>>,
}

fn rig(github: Option<&Github>, erase: bool) -> Rig {
    rig_with(github, erase, None)
}

fn rig_with(
    github: Option<&Github>,
    erase: bool,
    devices: Option<orch_app::DeviceSettings>,
) -> Rig {
    let config = AppConfig {
        devices,
        ..AppConfig::default()
    };
    rig_from(github, erase, config)
}

fn rig_from(github: Option<&Github>, erase: bool, config: AppConfig) -> Rig {
    let store = MemoryStore::new();
    let files = MemoryArtifacts::new();
    let clock = FixedClock::new(NOW.parse().unwrap());
    let directory = directory();
    let app = Arc::new(
        App::new(
            PortSet {
                artifacts: files.clone(),
                store: store.clone(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: clock.clone(),
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth: RefuseAll,
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig {
                policy: policy(),
                links: github.map(|g| LinkSettings::new(Arc::new(g.clone()))),
                account_erase: erase.then(settings),
                ..config
            },
        )
        .expect("a valid configuration"),
    );
    Rig {
        clock,
        store,
        files,
        app,
    }
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// A thread of `owner` in `state` whose log holds the message and `events`.
async fn thread(
    store: &MemoryStore,
    owner: &UserId,
    state: ThreadState,
    events: Vec<NewEvent>,
) -> ThreadId {
    let id = ThreadId(uuid::Uuid::now_v7());
    let mut all = vec![NewEvent {
        at: at(NOW),
        actor: Actor::user(owner),
        body: EventBody::UserMessage(UserMessageData::new("hi")),
        idempotency_key: None,
    }];
    all.extend(events);
    store
        .create_thread(
            NewThreadRecord {
                id,
                owner: owner.clone(),
                title: "t".into(),
                description: None,
                target: AgentTarget {
                    agent_id: AgentId::new("coder"),
                    release: None,
                },
                context_id: None,
                rail_parent: None,
                child_of: None,
                now: at(NOW),
                temporary: false,
                main: false,
                hook: None,
            },
            Commit {
                new_state: state,
                job: None,
                events: all,
                outbox: Vec::new(),
                binding: None,
                now: at(NOW),
                lease: None,
                watches: Vec::new(),
                timers: Vec::new(),
                inbox: None,
                finishes_outbox: None,
                title: None,
                description: None,
                sharing: None,
                skip_unsent_delegates: false,
            },
        )
        .await
        .unwrap();
    id
}

fn usage(task: &str, input: u64) -> NewEvent {
    NewEvent {
        at: at(NOW),
        actor: Actor::agent(&AgentId::new("coder"), None),
        body: EventBody::ModelUsageTotal(ModelUsageTotalData {
            kind: None,
            client_kind: None,
            job: 1,
            agent: "coder".into(),
            task: task.into(),
            path: Vec::new(),
            totals: vec![orch_core::ModelTokens {
                provider: Some("openai".into()),
                model: "glm".into(),
                tokens: TokenCounts {
                    input_tokens: input,
                    output_tokens: 1,
                    total_tokens: input + 1,
                    ..TokenCounts::default()
                },
            }],
            sandbox: None,
            counted: true,
        }),
        idempotency_key: None,
    }
}

async fn alive(store: &MemoryStore, id: ThreadId) -> bool {
    store.get_thread(None, id).await.unwrap().is_some()
}

fn october() -> UsageMonth {
    "2026-10".parse().unwrap()
}

/// Ana's key, as the path and the confirmation carry it.
const ANA: &str = "ana@example.test";

// ---- who may, and what is checked first -----------------------------------------------------------

#[tokio::test]
async fn it_needs_account_delete_and_asks_for_it_first() {
    let rig = rig(None, true);
    let id = thread(&rig.store, &alice(), ThreadState::Done, vec![]).await;
    // `user` holds `thread.delete` and everything else of the default role, and not `account.delete`
    let plain = who("alice@example.com", &["user"]);
    for (account, confirm) in [
        ("alice@example.com", "alice@example.com"),
        ("someone@else.test", "whatever"),
    ] {
        let err = rig
            .app
            .erase_account(&plain, account, confirm)
            .await
            .unwrap_err();
        assert!(
            matches!(
                err,
                AppError::Forbidden {
                    permission: Permission::AccountDelete,
                    ..
                }
            ),
            "{err:?}"
        );
    }
    assert!(alive(&rig.store, id).await, "nothing was touched");
}

#[tokio::test]
async fn a_deployment_that_erases_nothing_says_404_and_touches_nothing() {
    let rig = rig(None, false);
    let id = thread(&rig.store, &UserId::new(ANA), ThreadState::Done, vec![]).await;
    let err = rig.app.erase_account(&ana(), ANA, ANA).await.unwrap_err();
    assert!(matches!(err, AppError::NotFound), "{err:?}");
    assert!(!rig.app.account_erase_enabled());
    assert!(alive(&rig.store, id).await);
}

#[tokio::test]
async fn another_persons_account_is_a_404_an_administrators_included() {
    let rig = rig(None, true);
    let bens = thread(
        &rig.store,
        &UserId::new("ben@example.test"),
        ThreadState::Done,
        vec![],
    )
    .await;
    // ana asks to erase ben's account, with ben's own key as the confirmation
    let err = rig
        .app
        .erase_account(&ana(), "ben@example.test", "ben@example.test")
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound), "{err:?}");
    assert_eq!(err.class(), ErrorClass::NotFound);
    // an administrator who holds the permission is no exception
    let boss = who("boss@example.test", &["boss"]);
    let err = rig
        .app
        .erase_account(&boss, "ben@example.test", "ben@example.test")
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound), "{err:?}");
    assert!(alive(&rig.store, bens).await);
    // the answer for another person's account is the answer for one that does not exist
    let nobody = rig
        .app
        .erase_account(&ana(), "nobody@example.test", "nobody@example.test")
        .await
        .unwrap_err();
    assert_eq!(format!("{err}"), format!("{nobody}"));
}

#[tokio::test]
async fn the_account_is_compared_as_the_key_is_made_not_as_it_was_typed() {
    let rig = rig(None, true);
    let id = thread(&rig.store, &UserId::new(ANA), ThreadState::Done, vec![]).await;
    let done = rig
        .app
        .erase_account(&ana(), "  ANA@Example.test ", ANA)
        .await
        .unwrap();
    assert_eq!(done.threads_erased, 1);
    assert!(!alive(&rig.store, id).await);
}

#[tokio::test]
async fn a_confirmation_that_is_not_the_key_touches_nothing() {
    let github = Github::linked();
    let rig = rig(Some(&github), true);
    let id = thread(&rig.store, &UserId::new(ANA), ThreadState::Done, vec![]).await;
    for confirm in [
        "",
        "ana",
        "ana@example.test ",
        "ANA@example.test",
        "ben@example.test",
    ] {
        let err = rig
            .app
            .erase_account(&ana(), ANA, confirm)
            .await
            .unwrap_err();
        assert!(
            matches!(err, AppError::Account(AccountRefusal::ConfirmationMismatch)),
            "{confirm:?}: {err:?}"
        );
        assert_eq!(err.class(), ErrorClass::Invalid);
        assert!(!format!("{err} {err:?}").contains("ben@"), "{err}");
    }
    assert!(alive(&rig.store, id).await);
    assert!(github.linked_now(), "nothing was revoked");
    assert!(github.asked().is_empty(), "GitHub was not asked");
}

// ---- a job in progress ----------------------------------------------------------------------------

#[tokio::test]
async fn a_job_in_progress_refuses_it_and_nothing_changes() {
    let github = Github::linked();
    let rig = rig(Some(&github), true);
    let owner = UserId::new(ANA);
    let idle = thread(&rig.store, &owner, ThreadState::Done, vec![usage("t1", 5)]).await;
    let queued = thread(&rig.store, &owner, ThreadState::Queued, vec![]).await;
    let working = thread(&rig.store, &owner, ThreadState::Working, vec![]).await;
    let err = rig.app.erase_account(&ana(), ANA, ANA).await.unwrap_err();
    assert!(
        matches!(err, AppError::Account(AccountRefusal::Busy { running: 2 })),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Rejected);
    assert!(
        format!("{err}").contains("2 of your threads"),
        "it says how many: {err}"
    );
    for id in [idle, queued, working] {
        assert!(alive(&rig.store, id).await);
    }
    assert!(
        github.linked_now() && github.asked().is_empty(),
        "nothing was revoked"
    );
    assert_eq!(rig.app.accounts_erased(), 0);
}

// ---- what is erased -------------------------------------------------------------------------------

#[tokio::test]
async fn everything_of_the_person_goes_and_nothing_of_anybody_else() {
    let github = Github::linked();
    let rig = rig(Some(&github), true);
    let (me, other) = (UserId::new(ANA), UserId::new("ben@example.test"));
    let mine = [
        thread(&rig.store, &me, ThreadState::Done, vec![usage("t1", 10)]).await,
        thread(&rig.store, &me, ThreadState::Failed, vec![usage("t2", 20)]).await,
        thread(&rig.store, &me, ThreadState::Blocked, vec![]).await,
    ];
    let theirs = thread(&rig.store, &other, ThreadState::Done, vec![usage("t3", 30)]).await;
    // a file of each of ana's threads and of ben's
    let meta = ArtifactMeta::of("text/plain", None, b"kept");
    for id in mine.iter().copied().chain([theirs]) {
        rig.files
            .put(&meta.key(id), Bytes::from_static(b"kept"), &meta)
            .await
            .unwrap();
    }

    // a record of a safety stop of each
    for (n, owner, id) in [(1, &me, mine[0]), (2, &other, theirs)] {
        let stop = orch_ports::SafetyStop {
            id: uuid::Uuid::from_u128(n),
            owner: owner.clone(),
            thread_id: id,
            agent: orch_core::AgentId::new("coder"),
            check: orch_core::SafetyCheck::CpuGuard,
            stopped_at: at(NOW),
            delete_after: at(NOW)
                .checked_add(SignedDuration::from_hours(90 * 24))
                .unwrap(),
        };
        assert!(rig.store.record_safety_stop(&stop).await.unwrap());
    }

    let done = rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();

    assert_eq!(done.threads_erased, 3);
    assert_eq!(done.files_pending, 0, "the files went at once");
    assert_eq!(
        done.identity_note,
        "Delete your account at the identity provider."
    );
    let until = at(NOW)
        .checked_add(SignedDuration::from_hours(90 * 24))
        .unwrap();
    assert_eq!(done.kept_until, Some(until));
    for id in mine {
        assert!(!alive(&rig.store, id).await);
        assert!(rig.files.get(&meta.key(id)).await.unwrap().is_none());
    }
    assert!(github.asked().contains(&"unlink force=false".to_owned()));
    assert!(!github.linked_now(), "revoked at GitHub and removed");
    let stops = rig.store.safety_stops(10).await.unwrap();
    assert_eq!(stops.len(), 1, "ana's record is gone, ben's stays");
    assert_eq!(stops[0].owner, other);
    // ben's is whole
    assert!(alive(&rig.store, theirs).await);
    assert!(rig.files.get(&meta.key(theirs)).await.unwrap().is_some());
    assert_eq!(rig.store.month(&other, october()).await.unwrap().tasks, 1);
    // ana reads no usage any more: the counts are kept under a pseudonym that is not the key
    assert_eq!(rig.store.month(&me, october()).await.unwrap().tasks, 0);
    let pseudonym = UserId::new(&settings().pseudonym(&me));
    assert_eq!(
        rig.store.month(&pseudonym, october()).await.unwrap().tasks,
        2
    );
    assert!(!pseudonym.as_str().contains("ana"));
    assert_eq!(rig.app.accounts_erased(), 1);
    assert_eq!(rig.app.delete_stats().threads_deleted, 3);
}

#[tokio::test]
async fn the_persons_own_skills_go_and_nobody_elses() {
    let library = MemorySkillLibrary::new();
    let config = AppConfig {
        skill_library: Some(SkillLibrarySettings::new(
            library.clone(),
            SkillLimits::default(),
        )),
        ..AppConfig::default()
    };
    let rig = rig_from(None, true, config);
    let (me, other) = (UserId::new(ANA), UserId::new("ben@example.test"));
    let draft = SkillDraft {
        title: "Release notes".into(),
        skill: CloudAgentSkill {
            name: "release-notes".into(),
            description: "When a release is due".into(),
            text: "Write them.".into(),
            files: BTreeMap::new(),
        },
        source: SkillSource::Written,
    };
    let room = LibraryRoom {
        skills: 10,
        bytes: 10_000,
    };
    let (mine, theirs) = (
        SkillId::from_entropy([1; 16]),
        SkillId::from_entropy([2; 16]),
    );
    for (owner, id) in [(&me, &mine), (&other, &theirs)] {
        library
            .insert(owner, id, &draft, room, at(NOW))
            .await
            .unwrap();
    }

    rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();

    assert_eq!(library.get(&me, &mine).await.unwrap(), None);
    assert!(library.get(&other, &theirs).await.unwrap().is_some());
}

#[tokio::test]
async fn a_very_large_account_is_erased_in_batches_and_the_answer_is_the_same() {
    let rig = rig(None, true);
    let (me, other) = (UserId::new(ANA), UserId::new("ben@example.test"));
    // more than two batches, in every state a thread may be erased in
    let mut mine = Vec::new();
    for n in 0..205 {
        let state = [ThreadState::Done, ThreadState::Failed, ThreadState::Blocked][n % 3];
        mine.push(thread(&rig.store, &me, state, vec![]).await);
    }
    let theirs = thread(&rig.store, &other, ThreadState::Done, vec![]).await;

    let done = rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();

    assert_eq!(done.threads_erased, 205);
    assert_eq!(done.files_pending, 0);
    for id in mine {
        assert!(!alive(&rig.store, id).await);
    }
    assert!(alive(&rig.store, theirs).await);
    assert_eq!(rig.app.delete_stats().threads_deleted, 205);
    // the second call finds nothing: a 404, as ever
    let again = rig.app.erase_account(&ana(), ANA, ANA).await.unwrap_err();
    assert!(matches!(again, AppError::NotFound), "{again:?}");
}

#[tokio::test]
async fn the_pseudonym_is_a_keyed_hash_that_is_not_the_key_and_differs_between_people() {
    let me = UserId::new(ANA);
    let a = settings().pseudonym(&me);
    assert_eq!(a, settings().pseudonym(&me), "stable under one key");
    assert_ne!(a, settings().pseudonym(&UserId::new("ben@example.test")));
    assert_ne!(
        a,
        AccountEraseSettings::new(90, "", b"another-key-another-key-another-key")
            .unwrap()
            .pseudonym(&me),
        "another key, another pseudonym"
    );
    assert!(!a.contains("ana") && !a.contains("example") && !a.contains(KEY));
    // and the settings print no key
    assert!(!format!("{:?}", settings()).contains("SENTINEL"));
}

#[tokio::test]
async fn the_kept_counts_go_when_their_time_comes_and_not_before() {
    let rig = rig(None, true);
    let me = UserId::new(ANA);
    thread(&rig.store, &me, ThreadState::Done, vec![usage("t1", 10)]).await;
    let done = rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
    let until = done.kept_until.unwrap();
    let pseudonym = UserId::new(&settings().pseudonym(&me));

    let before = until.checked_sub(SignedDuration::from_secs(1)).unwrap();
    assert_eq!(rig.store.sweep_kept(before, 100).await.unwrap(), 0);
    assert_eq!(
        rig.store.month(&pseudonym, october()).await.unwrap().tasks,
        1
    );
    assert_eq!(rig.store.sweep_kept(until, 100).await.unwrap(), 1);
    assert_eq!(
        rig.store.month(&pseudonym, october()).await.unwrap().tasks,
        0
    );
}

#[tokio::test]
async fn a_person_with_no_usage_has_nothing_kept() {
    let rig = rig(None, true);
    thread(&rig.store, &UserId::new(ANA), ThreadState::Done, vec![]).await;
    let done = rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
    assert_eq!(done.kept_until, None);
}

#[tokio::test]
async fn the_usage_sweep_of_the_worker_removes_the_kept_counts_once_their_time_has_come() {
    let rig = rig(None, true);
    let me = UserId::new(ANA);
    thread(&rig.store, &me, ThreadState::Done, vec![usage("t1", 10)]).await;
    rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
    let pseudonym = UserId::new(&settings().pseudonym(&me));
    let sweep = UsageSweepWorker::new(Arc::clone(&rig.app), UsageSweepConfig::default());

    rig.clock.advance(Duration::from_secs(89 * 24 * 3600));
    assert_eq!(sweep.sweep().await, 0, "ninety days have not passed");
    assert_eq!(
        rig.store.month(&pseudonym, october()).await.unwrap().tasks,
        1
    );
    rig.clock.advance(Duration::from_secs(24 * 3600));
    assert_eq!(sweep.sweep().await, 1);
    assert_eq!(
        rig.store.month(&pseudonym, october()).await.unwrap().tasks,
        0
    );
    assert_eq!(rig.app.usage_stats().tasks_swept, 1);
}

// ---- partial failure and the retry ----------------------------------------------------------------

#[tokio::test]
async fn a_provider_that_cannot_be_reached_stops_the_erase_before_any_content_goes() {
    let github = Github::linked();
    github.down(true);
    let rig = rig(Some(&github), true);
    let id = thread(
        &rig.store,
        &UserId::new(ANA),
        ThreadState::Done,
        vec![usage("t1", 1)],
    )
    .await;
    let err = rig.app.erase_account(&ana(), ANA, ANA).await.unwrap_err();
    assert!(
        matches!(err, AppError::Link(LinkFlowError::ProviderUnavailable)),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Transient);
    assert!(alive(&rig.store, id).await, "no thread was erased");
    assert!(github.linked_now(), "the link stays");
    assert_eq!(
        rig.store
            .month(&UserId::new(ANA), october())
            .await
            .unwrap()
            .tasks,
        1,
        "the usage is still the person's"
    );
    // the retry, with GitHub back, finishes it
    github.down(false);
    let done = rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
    assert_eq!(done.threads_erased, 1);
    assert!(!alive(&rig.store, id).await);
    assert!(!github.linked_now());
}

#[tokio::test]
async fn a_second_call_is_a_404_and_so_is_an_account_that_never_held_anything() {
    let rig = rig(None, true);
    thread(&rig.store, &UserId::new(ANA), ThreadState::Done, vec![]).await;
    rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
    for _ in 0..2 {
        let err = rig.app.erase_account(&ana(), ANA, ANA).await.unwrap_err();
        assert!(matches!(err, AppError::NotFound), "{err:?}");
    }
    assert_eq!(rig.app.accounts_erased(), 1, "counted once");
    let err = rig
        .app
        .erase_account(&ben(), "ben@example.test", "ben@example.test")
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound), "{err:?}");
}

#[tokio::test]
async fn a_person_who_signs_in_again_starts_with_an_empty_account_and_can_erase_it_again() {
    let rig = rig(None, true);
    let me = UserId::new(ANA);
    thread(&rig.store, &me, ThreadState::Done, vec![usage("t1", 1)]).await;
    rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
    let fresh = thread(&rig.store, &me, ThreadState::Done, vec![usage("t9", 4)]).await;
    assert_eq!(
        rig.store.month(&me, october()).await.unwrap().tasks,
        1,
        "only the new one"
    );
    let done = rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
    assert_eq!(done.threads_erased, 1);
    assert!(!alive(&rig.store, fresh).await);
}

// ---- late results ---------------------------------------------------------------------------------

#[tokio::test]
async fn a_late_row_for_a_thread_of_an_erased_account_is_dropped_and_counted_never_retried() {
    let rig = rig(None, true);
    let id = thread(&rig.store, &UserId::new(ANA), ThreadState::Done, vec![]).await;
    rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
    // a timer that was claimed before the erase and is worked after it
    let row = NewInbox {
        id: InboxId(uuid::Uuid::now_v7()),
        source: orch_ports::TIMER_SOURCE.to_owned(),
        idempotency_key: format!("late-{id}"),
        payload: InboxPayload::Timer {
            thread: id,
            timer: Timer::CiDeadline {
                attempt: 1,
                verification: 1,
            },
        },
        correlation: None,
    };
    let row_id = row.id;
    rig.store.receive(row, at(NOW)).await.unwrap();
    let worker = InboxWorker::new(Arc::clone(&rig.app), InboxConfig::default(), "i1");
    assert_eq!(worker.tick().await, 1);
    let row = rig.store.get_inbox(row_id).await.unwrap().unwrap();
    assert_eq!(row.status, InboxStatus::Applied, "finished, not retried");
    assert_eq!(
        rig.app.delete_stats().late_input_dropped[1],
        (LateSource::Inbox, 1)
    );
    assert_eq!(worker.tick().await, 0, "never claimed again");
}

// ---- no secret, no key ----------------------------------------------------------------------------

#[tokio::test]
async fn no_answer_and_no_error_holds_the_pseudonym_key() {
    let github = Github::linked();
    let rig = rig(Some(&github), true);
    thread(
        &rig.store,
        &UserId::new(ANA),
        ThreadState::Done,
        vec![usage("t1", 1)],
    )
    .await;
    let mut shown = String::new();
    for confirm in ["nope", ANA] {
        match rig.app.erase_account(&ana(), ANA, confirm).await {
            Ok(done) => shown.push_str(&format!("{done:?}")),
            Err(e) => shown.push_str(&format!("{e} {e:?}")),
        }
    }
    shown.push_str(&format!(
        "{:?}",
        rig.app.erase_account(&ana(), ANA, ANA).await
    ));
    assert!(
        !shown.contains("SENTINEL") && !shown.contains(KEY),
        "{shown}"
    );
}

/// The sealed address of a device goes with the account, before the rows that name it (ADR 0077).
#[tokio::test]
async fn erasing_an_account_erases_the_sealed_addresses_of_its_devices() {
    use orch_ports::memory::MemorySecretStore;
    use orch_ports::{Channel, NotificationStore, Platform};

    let secrets = MemorySecretStore::new();
    let devices = orch_app::DeviceSettings::new(
        Arc::new(orch_app::SealedByStore(secrets.clone())),
        b"test-only-address-digest-key-0123456789".to_vec(),
        orch_app::NotificationsPublic {
            channels: vec![Channel::WebPush],
            vapid_public_key: None,
        },
    );
    let rig = rig_with(None, true, Some(devices));
    let register = |path: &str| orch_app::DeviceRegistration {
        channel: Channel::WebPush,
        platform: Platform::Web,
        label: "Laptop".to_owned(),
        subscription: Some(orch_app::DeviceSubscription {
            endpoint: format!("https://push.example.test/{path}"),
            p256dh: "key".to_owned(),
            auth: "auth".to_owned(),
        }),
        token: None,
    };
    rig.app
        .register_device(&ana(), register("a"))
        .await
        .unwrap();
    rig.app
        .register_device(&ana(), register("b"))
        .await
        .unwrap();
    rig.app
        .register_device(&ben(), register("c"))
        .await
        .unwrap();
    assert_eq!(secrets.len(), 3);
    let erased = rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
    let _ = erased;
    assert_eq!(secrets.len(), 1, "ben's sealed address stays");
    assert!(
        rig.store
            .list_devices(&UserId::new(ANA))
            .await
            .unwrap()
            .is_empty()
    );
}

// ---- a person's own model keys go with the account ----------------------------------------------------

mod model_keys {
    use super::*;
    use orch_app::{ModelKeyService, ModelKeySettings};
    use orch_core::ProviderId;
    use orch_ports::memory::{MemoryModelKeyStore, MemoryModelKeys};
    use orch_ports::{ModelKeyStore, SecretMaterial};

    const KEY_TEXT: &str = "sk-SENTINEL-ERASE-0123456789";

    struct KeyRig {
        rig: Rig,
        keys: MemoryModelKeys,
        key_store: MemoryModelKeyStore,
        service: ModelKeyService,
    }

    fn key_rig() -> KeyRig {
        key_rig_with(true)
    }

    /// `section_on: false` is a deployment that turned `ownKeys` off while people still held keys: the app has no key
    /// service, only the reader of what the store holds.
    fn key_rig_with(section_on: bool) -> KeyRig {
        let keys = MemoryModelKeys::new();
        keys.accept(KEY_TEXT);
        keys.list_models("openai", &["gpt-5"]);
        let key_store = MemoryModelKeyStore::new();
        let service = ModelKeyService::new(
            key_store.clone(),
            keys.clone(),
            keys.clone(),
            ModelKeySettings::new([ProviderId::parse("openai").unwrap()].into()),
        );
        let store = MemoryStore::new();
        let files = MemoryArtifacts::new();
        let clock = FixedClock::new(NOW.parse().unwrap());
        let directory = directory();
        let app = Arc::new(
            App::new(
                PortSet {
                    artifacts: files.clone(),
                    store: store.clone(),
                    wakeup: MemoryWakeup::new(),
                    agents: ScriptedAgent::new(),
                    clock: clock.clone(),
                    ids: SeqIds::default(),
                    model: orch_ports::NoModel,
                    auth: RefuseAll,
                    registry: directory.fixed_registry(),
                    user_tools: orch_ports::NoUserTools::off(),
                    files: orch_ports::NoPersonFiles,
                },
                directory,
                AppConfig {
                    policy: policy(),
                    account_erase: Some(settings()),
                    model_keys: section_on.then(|| service.clone()),
                    erase_stores: Some(orch_app::EraseStores::new(
                        store.clone(),
                        orch_ports::memory::MemorySignupInvites::new(),
                        orch_ports::memory::MemorySignupProofs::new(),
                        orch_ports::memory::MemoryProfileAssignments::new(),
                        orch_ports::memory::MemoryPersonRoles::new(),
                        key_store.clone(),
                        orch_app::KombiSharing::new(
                            orch_ports::memory::MemoryCloudAgentStore::new(),
                        ),
                        orch_app::Projects::new(orch_ports::memory::MemoryProjectStore::new()),
                        orch_ports::memory::MemorySkillLibrary::new(),
                    )),
                    ..AppConfig::default()
                },
            )
            .expect("a valid configuration"),
        );
        KeyRig {
            rig: Rig {
                clock,
                store,
                files,
                app,
            },
            keys,
            key_store,
            service,
        }
    }

    async fn ana_sets_a_key(k: &KeyRig) {
        let key = SecretMaterial::new(KEY_TEXT.as_bytes()).unwrap();
        k.service
            .set(&ana(), "openai", &key, at(NOW), [3; 16])
            .await
            .unwrap();
        assert_eq!(k.keys.versions_held(), 1);
    }

    #[tokio::test]
    async fn erasing_an_account_erases_its_model_keys() {
        let k = key_rig();
        ana_sets_a_key(&k).await;
        k.rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
        assert_eq!(k.keys.versions_held(), 0, "the vault holds nothing of her");
        assert!(!k.keys.serves(&UserId::new(ANA), "openai"));
        assert!(
            k.key_store
                .list(&UserId::new(ANA))
                .await
                .unwrap()
                .is_empty()
        );
        assert!(
            k.key_store
                .events(&UserId::new(ANA))
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn a_vault_that_is_down_stops_the_erase_before_any_content_goes_and_a_retry_finishes() {
        let k = key_rig();
        ana_sets_a_key(&k).await;
        let id = thread(
            &k.rig.store,
            &UserId::new(ANA),
            ThreadState::Done,
            vec![usage("t1", 1)],
        )
        .await;
        k.keys.set_vault_down(true);
        let err = k.rig.app.erase_account(&ana(), ANA, ANA).await.unwrap_err();
        assert_eq!(err.class(), ErrorClass::Transient);
        assert!(alive(&k.rig.store, id).await, "no thread was erased");
        assert_eq!(
            k.key_store.list(&UserId::new(ANA)).await.unwrap().len(),
            1,
            "the row that names the key stays, so the retry finds it"
        );
        k.keys.set_vault_down(false);
        let done = k.rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
        assert_eq!(done.threads_erased, 1);
        assert_eq!(k.keys.versions_held(), 0);
        assert!(
            k.key_store
                .list(&UserId::new(ANA))
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn an_account_with_keys_is_not_erased_while_ownkeys_is_off_and_one_without_is() {
        // the deployment ran with `ownKeys`, a person set a key, and `ownKeys` was turned off since
        let on = key_rig();
        ana_sets_a_key(&on).await;
        let off = key_rig_with(false);
        // the same rows, as the store of the same deployment holds them
        off.key_store.copy_from(&on.key_store);
        let id = thread(
            &off.rig.store,
            &UserId::new(ANA),
            ThreadState::Done,
            vec![usage("t1", 1)],
        )
        .await;
        let err = off
            .rig
            .app
            .erase_account(&ana(), ANA, ANA)
            .await
            .unwrap_err();
        assert_eq!(err.class(), ErrorClass::Transient);
        assert!(
            alive(&off.rig.store, id).await,
            "nothing was erased: the rows that name the keys stay"
        );
        assert_eq!(
            off.key_store.list(&UserId::new(ANA)).await.unwrap().len(),
            1
        );
        // an unfinished clean-up of a version of a key is a trace too
        let none = key_rig_with(false);
        none.key_store
            .record(
                &UserId::new(ANA),
                &orch_ports::ModelKeyEvent {
                    provider: ProviderId::parse("openai").unwrap(),
                    kind: orch_ports::ModelKeyEventKind::CleanupFailed,
                    at: at(NOW),
                },
            )
            .await
            .unwrap();
        let id2 = thread(
            &none.rig.store,
            &UserId::new(ANA),
            ThreadState::Done,
            vec![usage("t2", 1)],
        )
        .await;
        assert!(none.rig.app.erase_account(&ana(), ANA, ANA).await.is_err());
        assert!(alive(&none.rig.store, id2).await);
        // a person with neither is erased as ever
        let clean = key_rig_with(false);
        let id3 = thread(
            &clean.rig.store,
            &UserId::new(ANA),
            ThreadState::Done,
            vec![usage("t3", 1)],
        )
        .await;
        let done = clean.rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
        assert_eq!(done.threads_erased, 1);
        assert!(!alive(&clean.rig.store, id3).await);
    }

    #[tokio::test]
    async fn a_person_who_never_had_a_key_is_erased_while_the_vault_and_the_gateway_are_down() {
        let k = key_rig();
        let id = thread(
            &k.rig.store,
            &UserId::new(ANA),
            ThreadState::Done,
            vec![usage("t1", 1)],
        )
        .await;
        k.keys.set_vault_down(true);
        k.keys.set_gateway_down(true);
        let done = k.rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
        assert_eq!(done.threads_erased, 1);
        assert!(!alive(&k.rig.store, id).await);
    }

    async fn record(k: &KeyRig, kind: orch_ports::ModelKeyEventKind) {
        k.key_store
            .record(
                &UserId::new(ANA),
                &orch_ports::ModelKeyEvent {
                    provider: ProviderId::parse("openai").unwrap(),
                    kind,
                    at: at(NOW),
                },
            )
            .await
            .unwrap();
    }

    /// A person whose only offer was refused never held a key: with `ownKeys` off their account is erased and nothing
    /// that names them is left in the key tables.
    #[tokio::test]
    async fn with_ownkeys_off_the_lines_of_a_person_who_never_held_a_key_go_with_the_account() {
        let off = key_rig_with(false);
        record(&off, orch_ports::ModelKeyEventKind::Offered).await;
        thread(
            &off.rig.store,
            &UserId::new(ANA),
            ThreadState::Done,
            vec![usage("t1", 1)],
        )
        .await;
        off.rig.app.erase_account(&ana(), ANA, ANA).await.unwrap();
        assert!(
            off.key_store
                .events(&UserId::new(ANA))
                .await
                .unwrap()
                .is_empty()
        );
    }

    /// A person who held a key and deleted it cleanly has nothing in the vault or in a row, and the gateway still keeps
    /// the token counts of their key, which only a `forget` of everything removes. With `ownKeys` off nothing can ask
    /// for that, so the erase stops, and finishes once the section is on again.
    #[tokio::test]
    async fn with_ownkeys_off_an_account_that_once_held_a_key_waits_for_the_section_to_come_back() {
        let off = key_rig_with(false);
        for kind in [
            orch_ports::ModelKeyEventKind::Offered,
            orch_ports::ModelKeyEventKind::Set,
            orch_ports::ModelKeyEventKind::Deleted,
        ] {
            record(&off, kind).await;
        }
        let id = thread(
            &off.rig.store,
            &UserId::new(ANA),
            ThreadState::Done,
            vec![usage("t1", 1)],
        )
        .await;
        let err = off
            .rig
            .app
            .erase_account(&ana(), ANA, ANA)
            .await
            .unwrap_err();
        assert_eq!(err.class(), ErrorClass::Transient);
        assert!(alive(&off.rig.store, id).await);
        assert_eq!(
            off.key_store.events(&UserId::new(ANA)).await.unwrap().len(),
            3
        );
    }
}

// ---- another service asks --------------------------------------------------------------------------

fn account(person: &Principal) -> AccountId {
    AccountId::of_user(&person.user).unwrap()
}

fn sub(name: &str) -> Principal {
    // no role: what a person may do is not what lets the service erase them
    who(name, &[])
}

#[tokio::test]
async fn a_service_erases_the_account_it_names_and_nobody_elses() {
    let github = Github::linked();
    let rig = rig(Some(&github), true);
    let (gone, stays) = (sub("sub-gone"), sub("sub-stays"));
    let mine = thread(&rig.store, &gone.user, ThreadState::Done, vec![]).await;
    let theirs = thread(&rig.store, &stays.user, ThreadState::Done, vec![]).await;

    let done = rig
        .app
        .erase_account_for_service(&account(&gone))
        .await
        .unwrap();
    assert_eq!(done.threads_erased, 1);
    assert!(
        !github.linked_now(),
        "the link is revoked, as for the person"
    );
    assert!(rig.store.get_thread(None, mine).await.unwrap().is_none());
    assert!(rig.store.get_thread(None, theirs).await.unwrap().is_some());
    assert_eq!(rig.app.accounts_erased(), 1);
}

/// The caller asks again until it is told the account is erased, so nothing left is that answer and no error.
#[tokio::test]
async fn a_service_may_ask_again_and_is_told_it_is_done() {
    let rig = rig(None, true);
    let gone = sub("sub-gone");
    thread(&rig.store, &gone.user, ThreadState::Done, vec![]).await;
    for threads in [1, 0, 0] {
        let done = rig
            .app
            .erase_account_for_service(&account(&gone))
            .await
            .unwrap();
        assert_eq!(done.threads_erased, threads);
    }
    assert_eq!(rig.app.accounts_erased(), 1, "one account, counted once");
}

/// A deployment that erases no accounts never says it did.
#[tokio::test]
async fn a_service_is_refused_where_no_account_is_erased() {
    let rig = rig(None, false);
    let gone = sub("sub-gone");
    let id = thread(&rig.store, &gone.user, ThreadState::Done, vec![]).await;
    let err = rig
        .app
        .erase_account_for_service(&account(&gone))
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound), "{err:?}");
    assert!(rig.store.get_thread(None, id).await.unwrap().is_some());
}

#[tokio::test]
async fn a_service_is_refused_while_a_thread_works_and_when_a_provider_is_down() {
    let github = Github::linked();
    let rig = rig(Some(&github), true);
    let gone = sub("sub-gone");
    let id = thread(&rig.store, &gone.user, ThreadState::Done, vec![]).await;
    github.down(true);
    let err = rig
        .app
        .erase_account_for_service(&account(&gone))
        .await
        .unwrap_err();
    assert_eq!(err.class(), ErrorClass::Transient, "{err:?}");
    assert!(rig.store.get_thread(None, id).await.unwrap().is_some());

    let working = thread(&rig.store, &gone.user, ThreadState::Working, vec![]).await;
    let err = rig
        .app
        .erase_account_for_service(&account(&gone))
        .await
        .unwrap_err();
    assert!(
        matches!(err, AppError::Account(AccountRefusal::Busy { running: 1 })),
        "{err:?}"
    );
    for id in [id, working] {
        assert!(rig.store.get_thread(None, id).await.unwrap().is_some());
    }
}
