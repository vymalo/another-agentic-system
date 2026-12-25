//! The proof before a first run (issue #295, `signup.mode: verify`): off, it changes nothing; on, an agent that
//! only talks is open to everybody, and the operator's hook is asked once before the first run on any other
//! agent. A refusal writes nothing, sends nothing and makes no agent, and an agent that only talks is no way
//! around it.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use orch_app::{
    AgentScope, AppConfig, AppError, Creation, GateLayer, Inbound, KillSwitchSettings, NewThread,
    Permission, Policy, ProofSettings, Provisioning, Requester, RoleGrant, SignupRefusal,
};
use orch_core::{
    Actor, AgentId, AgentTaskState, AgentUpdate, AskLimits, AskOutcome, Caller, Classify,
    ErrorClass, EventBody, Input, Mention, SandboxDeclaration, SandboxSize, ThreadId, ThreadState,
    Unproven, UserId,
};
use orch_ports::memory::{Call, MemoryPersonBlocks, MemoryProvisioner, MemorySignupProofs};
use orch_ports::{
    AgentKind, AgentProvisioner as _, Principal, Role, SignupProofs as _, ThreadStore as _,
};
use orch_signup_hook::{FirstRun, FirstRunHook, HookError, Verdict};
use support::*;
use uuid::Uuid;

/// A hook that answers what it was told and keeps what it was asked.
struct ScriptedHook {
    answer: orch_cell::Cell<Result<Verdict, HookError>>,
    asked: orch_cell::Cell<Vec<FirstRun>>,
}

impl FirstRunHook for ScriptedHook {
    fn check_first_run<'a>(
        &'a self,
        who: &'a FirstRun,
    ) -> Pin<Box<dyn Future<Output = Result<Verdict, HookError>> + Send + 'a>> {
        self.asked.with(|asked| asked.push(who.clone()));
        let answer = self.answer.get();
        Box::pin(async move { answer })
    }
}

fn no() -> Result<Verdict, HookError> {
    Ok(Verdict::Deny {
        reason: Some("no_plan".to_owned()),
    })
}

/// The parts of the mode, and what a test looks at.
struct Mode {
    store: MemorySignupProofs,
    hook: Arc<ScriptedHook>,
}

impl Mode {
    fn new(answer: Result<Verdict, HookError>) -> Self {
        Mode {
            store: MemorySignupProofs::new(),
            hook: Arc::new(ScriptedHook {
                answer: orch_cell::Cell::new(answer),
                asked: orch_cell::Cell::default(),
            }),
        }
    }

    fn asked(&self) -> Vec<FirstRun> {
        self.hook.asked.get()
    }

    fn config(&self) -> AppConfig {
        let hook: Arc<dyn FirstRunHook> = self.hook.clone();
        let everything = |extra: &[Permission]| RoleGrant {
            max_network_tier: None,
            permissions: BTreeSet::from([
                Permission::AgentRead,
                Permission::AgentInvoke,
                Permission::ThreadRead,
                Permission::ThreadWrite,
            ])
            .into_iter()
            .chain(extra.iter().copied())
            .collect(),
            agents: AgentScope::All,
            max_tier: None,
            models: None,
        };
        AppConfig {
            policy: Policy::new(
                BTreeMap::from([
                    (Role::new("member"), everything(&[])),
                    (Role::new("operator"), everything(&[Permission::Admin])),
                ]),
                Some(Role::new("member")),
            )
            .unwrap(),
            proof: Some(ProofSettings::new(self.store.clone(), hook)),
            stream_poll: Duration::from_millis(100),
            ..AppConfig::default()
        }
    }
}

/// `plain` only talks; `coder` runs commands in a sandbox.
fn world() -> World {
    let w = World::new();
    w.agent.set_sandbox("plain", Some(SandboxDeclaration::None));
    w.agent.set_sandbox(
        "coder",
        Some(SandboxDeclaration::Kubernetes(SandboxSize {
            cpu_millis: None,
            memory_bytes: None,
        })),
    );
    w
}

async fn start_with(
    app: &TestApp,
    who: &impl Requester,
    agent: &str,
    text: &str,
    mentions: Vec<Mention>,
) -> Result<ThreadId, AppError> {
    let id = ThreadId(Uuid::now_v7());
    let made = app
        .create_thread_as(
            who,
            id,
            NewThread {
                title: None,
                target: target(agent),
                text: text.to_owned(),
            },
            Inbound {
                mentions,
                ..Inbound::default()
            },
        )
        .await?;
    assert!(matches!(made, Creation::Created { .. }));
    Ok(id)
}

async fn start(app: &TestApp, who: &impl Requester, agent: &str) -> Result<ThreadId, AppError> {
    start_with(app, who, agent, "echo hello", Vec::new()).await
}

fn sent_to(w: &World, agent: &str) -> usize {
    w.agent
        .sends()
        .iter()
        .filter(|c| matches!(c, Call::Send(s) if s.agent.as_str() == agent))
        .count()
}

fn unproven(err: &AppError) {
    assert!(
        matches!(err, AppError::Signup(SignupRefusal::Unproven)),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Forbidden);
    assert_eq!(
        err.to_string(),
        "this account must be verified before it can use this agent"
    );
}

#[tokio::test]
async fn an_agent_that_only_talks_is_open_and_nobody_is_asked() {
    let w = world();
    let mode = Mode::new(no());
    let app = w.app_with(mode.config());
    assert!(!app.signup_gated(), "there is no invitation to redeem");
    let id = start(&app, &alice(), "plain").await.unwrap();
    app.post_message(&alice(), id, "again".into(), None)
        .await
        .unwrap();
    assert!(mode.asked().is_empty());
    assert_eq!(
        app.get_thread(&alice(), id).await.unwrap().job.unproven,
        Some(Unproven::default()),
        "the job says what holds the agents it starts"
    );
    let error = app
        .create_invitation(&alice(), "x@example.com")
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::Signup(SignupRefusal::Disabled)));
}

#[tokio::test]
async fn a_deny_writes_and_sends_nothing_and_the_next_attempt_asks_again() {
    let w = world();
    let mode = Mode::new(no());
    let app = w.app_with(mode.config());
    unproven(&start(&app, &alice(), "coder").await.unwrap_err());
    assert_eq!(w.store.count_threads(&alice()).await.unwrap(), 0);
    assert!(w.agent.sends().is_empty());

    mode.hook.answer.set(Ok(Verdict::Allow));
    let id = start(&app, &alice(), "coder").await.unwrap();
    assert_eq!(mode.asked().len(), 2);
    let thread = app.get_thread(&alice(), id).await.unwrap();
    assert_eq!(thread.job.unproven, None);
}

#[tokio::test]
async fn an_allow_is_kept_and_the_hook_is_told_only_what_is_known() {
    let w = world();
    let mode = Mode::new(Ok(Verdict::Allow));
    let app = w.app_with(mode.config());
    // named by the provider's subject, with no address, as behind an edge that stamps only the subject
    let by_sub = Principal {
        subject: Some("IdP|42".into()),
        ..Principal::of(UserId::new("IdP|42"))
    };
    let id = start(&app, &by_sub, "coder").await.unwrap();
    app.post_message(&by_sub, id, "again".into(), None)
        .await
        .unwrap();
    start(&app, &by_sub, "coder").await.unwrap();
    assert_eq!(
        mode.asked(),
        vec![FirstRun {
            person: "idp|42".into(),
            subject: Some("IdP|42".into()),
            email: None,
        }],
        "asked once"
    );
    let by_address = Principal {
        email: Some("bob@example.com".into()),
        ..Principal::of(bob())
    };
    start(&app, &by_address, "coder").await.unwrap();
    assert_eq!(mode.asked()[1].email.as_deref(), Some("bob@example.com"));
}

#[tokio::test]
async fn an_agent_that_declares_nothing_needs_a_proof_until_the_operator_states_it() {
    let w = World::new();
    let mode = Mode::new(no());
    let app = w.app_with(mode.config());
    unproven(&start(&app, &alice(), "plain").await.unwrap_err());
    let stated =
        directory().with_sandboxes(vec![(AgentId::new("plain"), SandboxDeclaration::None)]);
    let app = w.app_with_directory(mode.config(), stated);
    start(&app, &alice(), "plain").await.unwrap();
    assert_eq!(mode.asked().len(), 1);
}

#[tokio::test]
async fn whatever_cannot_answer_refuses() {
    let w = world();
    let mode = Mode::new(Err(HookError::Timeout));
    let app = w.app_with(mode.config());
    let error = start(&app, &alice(), "coder").await.unwrap_err();
    assert!(matches!(
        error,
        AppError::Signup(SignupRefusal::HookUnavailable)
    ));
    assert_eq!(error.class(), ErrorClass::Transient);
    assert!(!mode.store.is_proven(&alice()).await.unwrap());

    w.agent.set_card_down("coder", true);
    let error = start(&app, &alice(), "coder").await.unwrap_err();
    assert!(
        matches!(error, AppError::CardUnavailable { .. }),
        "{error:?}"
    );

    mode.store.set_down(true);
    let error = start(&app, &alice(), "plain").await.unwrap_err();
    assert!(matches!(
        error,
        AppError::Signup(SignupRefusal::Unavailable)
    ));
    assert_eq!(w.store.count_threads(&alice()).await.unwrap(), 0);
}

#[tokio::test]
async fn an_operator_is_never_asked_about_and_a_blocked_person_is_refused_first() {
    let w = world();
    let mode = Mode::new(Ok(Verdict::Allow));
    let blocks = MemoryPersonBlocks::new();
    let app = w.app_with(AppConfig {
        kill_switch: Some(KillSwitchSettings::new(blocks)),
        ..mode.config()
    });
    let operator = Principal {
        roles: [Role::new("operator")].into(),
        ..Principal::of(UserId::new("operator@example.com"))
    };
    start(&app, &operator, "coder").await.unwrap();
    app.block_person(&operator, alice().as_str(), "mining")
        .await
        .unwrap();
    assert!(matches!(
        start(&app, &alice(), "coder").await.unwrap_err(),
        AppError::Block(_)
    ));
    assert!(mode.asked().is_empty());
}

#[tokio::test]
async fn a_message_a_fork_an_import_and_a_main_thread_are_held_to_it_too() {
    let w = world();
    let mode = Mode::new(no());
    // the thread is from before the mode was turned on
    let before = w.app();
    let id = start(&before, &alice(), "coder").await.unwrap();
    let run = spawn_dispatcher(&before, fast(), "d1");
    wait_state(&before, &alice(), id, ThreadState::Done).await;
    run.shutdown().await;
    let count = events(&before, &alice(), id).await.len();
    let app = w.app_with(mode.config());
    let coder = AgentId::new("coder");
    unproven(
        &app.post_message(&alice(), id, "again".into(), None)
            .await
            .unwrap_err(),
    );
    let fork = orch_app::ForkRequest {
        at: orch_app::ForkAt::AfterTurn {
            seq: 1,
            first: None,
        },
        target: None,
        id: None,
    };
    unproven(&app.fork_thread(&alice(), id, fork).await.unwrap_err());
    unproven(&app.open_main_thread(&alice(), &coder).await.unwrap_err());
    let file = serde_json::to_vec(&serde_json::json!({
        "format": "another-agentic-system/thread-export", "version": 1,
        "thread": {"id": "old", "title": "Old chat"},
        "events": [{"seq": 1, "kind": "user_message", "actor": {"type": "user", "name": "x"},
                    "data": {"text": "fix it"}}]
    }))
    .unwrap();
    unproven(
        &app.import_thread(&alice(), &coder, None, &file)
            .await
            .unwrap_err(),
    );
    assert_eq!(events(&app, &alice(), id).await.len(), count);
    assert_eq!(w.store.count_threads(&alice()).await.unwrap(), 1);
}

#[tokio::test]
async fn an_agent_of_ones_own_is_not_made_before_the_proof() {
    let w = world();
    // what its card says does not matter: it is the person's own
    w.agent.set_sandbox("coder", Some(SandboxDeclaration::None));
    let mode = Mode::new(no());
    let made = MemoryProvisioner::new();
    let app = w.app_with(AppConfig {
        provisioning: Some(Provisioning::new(
            made.clone(),
            [AgentKind::Coder],
            Duration::from_secs(30),
        )),
        ..mode.config()
    });
    let alice = alice_sub();
    let owner = Provisioning::owner_of(&alice);
    unproven(&start(&app, &alice, "coder").await.unwrap_err());
    assert_eq!(made.state(&owner, AgentKind::Coder).await.unwrap(), None);
    assert_eq!(mode.asked().len(), 1);
}

async fn apply(app: &TestApp, id: ThreadId, input: Input) {
    app.apply(id, input, None, None, None).await.unwrap();
}

/// `plain` asks `coder`, whom the person mentioned; how the ask ended.
async fn ask_through_plain(
    w: &World,
    app: &Arc<TestApp>,
    who: &UserId,
) -> orch_core::AskFinishedData {
    let mention = Mention {
        tier_cap: None,
        agent_id: AgentId::new("coder"),
        label: "@coder".to_owned(),
        start: 4,
        end: 10,
        card_url: None,
    };
    let id = start_with(app, who, "plain", "ask @coder to help", vec![mention])
        .await
        .unwrap();
    w.store
        .skip_unsent_delegates(id, orch_ports::Clock::now(&orch_ports::SystemClock))
        .await
        .unwrap();
    let working = AgentUpdate::Status {
        network_tier: None,
        state: AgentTaskState::Working,
        detail: None,
        tier: None,
    };
    apply(
        app,
        id,
        Input::Agent {
            agent: AgentId::new("plain"),
            revision: None,
            update: working,
        },
    )
    .await;
    apply(
        app,
        id,
        Input::Ask {
            actor: Actor::agent(&AgentId::new("plain"), None),
            caller: Caller::Main,
            agent: AgentId::new("coder"),
            text: "echo help".to_owned(),
            call_key: Some("k1".to_owned()),
            parent_step: None,
            limits: AskLimits::default(),
        },
    )
    .await;
    let run = spawn_dispatcher(app, fast(), "d1");
    let done = eventually("the ask is finished", || async {
        events(app, who, id)
            .await
            .into_iter()
            .find_map(|e| match e.body {
                EventBody::AskFinished(d) => Some(d),
                _ => None,
            })
    })
    .await;
    run.shutdown().await;
    done
}

#[tokio::test]
async fn an_agent_that_only_talks_is_no_way_around_the_proof() {
    let w = world();
    let mode = Mode::new(no());
    let app = w.app_with(mode.config());
    let done = ask_through_plain(&w, &app, &alice()).await;
    assert_eq!(done.state, AskOutcome::Failed);
    let why = done.error.unwrap();
    assert!(why.contains("must be verified"), "{why}");
    assert!(!why.contains("no_plan"), "the hook's reason is not shown");
    assert_eq!(sent_to(&w, "coder"), 0);
}

#[tokio::test]
async fn the_dispatcher_asks_the_hook_itself_so_a_good_person_is_not_stopped() {
    let w = world();
    let mode = Mode::new(Ok(Verdict::Allow));
    let app = w.app_with(mode.config());
    let done = ask_through_plain(&w, &app, &alice()).await;
    assert_ne!(done.state, AskOutcome::Failed, "{done:?}");
    assert_eq!(sent_to(&w, "coder"), 1);
    assert_eq!(mode.asked().len(), 1);
    assert!(mode.store.is_proven(&alice()).await.unwrap());
}

#[tokio::test]
async fn a_verifier_is_held_to_it_too() {
    let w = world();
    let mode = Mode::new(no());
    let gate = GateLayer::from_json(&serde_json::json!({
        "require": ["verifier"], "verifier": "coder", "maxAttempts": 1,
    }))
    .unwrap()
    .unwrap();
    let app = w.app_with(AppConfig {
        target_gates: [(AgentId::new("plain"), gate)].into(),
        ..mode.config()
    });
    let id = start(&app, &alice(), "plain").await.unwrap();
    w.store
        .skip_unsent_delegates(id, orch_ports::Clock::now(&orch_ports::SystemClock))
        .await
        .unwrap();
    let branch = serde_json::json!({"repository": "https://github.com/acme/demo.git",
        "branch": "agent/fix", "commit": "a".repeat(40)});
    for update in [
        AgentUpdate::Artifact {
            name: "branch".into(),
            mime_type: None,
            uri: None,
            text: Some(branch.to_string()),
        },
        AgentUpdate::Status {
            network_tier: None,
            state: AgentTaskState::Completed,
            detail: None,
            tier: None,
        },
    ] {
        apply(
            &app,
            id,
            Input::Agent {
                agent: AgentId::new("plain"),
                revision: None,
                update,
            },
        )
        .await;
    }
    let run = spawn_dispatcher(&app, fast(), "d1");
    eventually("the verification is over", || async {
        let thread = app.get_thread(&alice(), id).await.unwrap();
        (thread.state != ThreadState::Verifying).then_some(())
    })
    .await;
    run.shutdown().await;
    let log = serde_json::to_string(&events(&app, &alice(), id).await).unwrap();
    assert!(log.contains("must be verified"), "{log}");
    assert_eq!(sent_to(&w, "coder"), 0);
}
