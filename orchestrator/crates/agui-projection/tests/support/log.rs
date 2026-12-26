//! Legal logs, made by the core's own `transition`: whatever sequence of inputs, the events it
//! appends are a log the orchestrator could have written.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::{
    Actor, AgentId, AgentTarget, AgentTaskState, AgentUpdate, CheckSource, CiConclusion,
    CiProvider, CiReport, Command, DescriptionLedger, Event, EventBody, ForkKind, ForkPoint,
    ForkSource, GatePolicy, Input, ModelTokens, StepKind, StepReport, StepState, ThreadForkedData,
    ThreadId, ThreadState, Timestamp, TitleLedger, TokenCounts, TrustedComponent, TrustedHints,
    TrustedRequestData, UiActionData, UiCatalogData, UiVersion, UsageCall, UsageTotals,
    UsageUpdate, UserId, fork_cut, forked_snapshot,
};
use proptest::prelude::*;
use serde_json::json;

pub const THREAD: &str = "00000000-0000-7000-8000-000000000001";

pub fn thread_id() -> ThreadId {
    THREAD.parse().unwrap()
}

pub fn meta() -> orch_agui_projection::ThreadMeta {
    meta_under(GatePolicy::default())
}

/// The thread of [`meta`], its job running under `gate`.
pub fn meta_under(gate: GatePolicy) -> orch_agui_projection::ThreadMeta {
    orch_agui_projection::ThreadMeta {
        thread_id: thread_id(),
        title: "a thread".to_owned(),
        description: None,
        target: AgentTarget {
            agent_id: AgentId::new("plain"),
            release: None,
        },
        gate,
        child: None,
        hook: None,
        project: false,
        line: false,
    }
}

/// A gate that requires the agent's own checks, three attempts.
pub fn gate() -> GatePolicy {
    GatePolicy::requiring([CheckSource::AgentChecks])
}

/// A gate that requires a verifier agent (`reviewer`), three attempts.
pub fn verifier_gate() -> GatePolicy {
    let mut gate = GatePolicy::requiring([CheckSource::Verifier]);
    gate.verifier = Some(AgentId::new("reviewer"));
    gate
}

/// A gate that requires both the agent's own checks and the verifier.
pub fn both_gate() -> GatePolicy {
    let mut gate = GatePolicy::requiring([CheckSource::AgentChecks, CheckSource::Verifier]);
    gate.verifier = Some(AgentId::new("reviewer"));
    gate
}

/// A gate that requires the CI check `ci/build` on the pushed commit, three attempts.
pub fn ci_gate() -> GatePolicy {
    ci_gate_of(["ci/build"])
}

/// A gate that requires the CI checks `names` on the pushed commit, three attempts.
pub fn ci_gate_of<'a>(names: impl IntoIterator<Item = &'a str>) -> GatePolicy {
    let mut gate = GatePolicy::requiring([CheckSource::Ci]);
    gate.ci.required = names.into_iter().map(str::to_owned).collect();
    gate
}

/// The events a legal log of `actions` makes, and the thread they belong to, under the gate
/// `gating` names: 0 none, 1 the agent's own checks, 2 those and a verifier.
pub fn world(gating: u8, actions: &[Action]) -> (Vec<Event>, orch_agui_projection::ThreadMeta) {
    let gate = match gating {
        0 => GatePolicy::default(),
        1 => gate(),
        _ => both_gate(),
    };
    (build_under(actions, &gate), meta_under(gate))
}

/// One thing that happens to a thread.
#[derive(Debug, Clone)]
pub enum Action {
    /// A user message (with the surface's ids when `ids`).
    User {
        text: String,
        ids: bool,
    },
    /// A user message that stops the job (Stop & send, ADR 0036), with the surface's ids when
    /// `ids`.
    StopAndSend {
        text: String,
        ids: bool,
    },
    /// A user message that carries UI catalog `which` of [`catalog`] (the screen sends it with
    /// the run).
    Catalog {
        which: u8,
    },
    Cancel,
    Status(AgentTaskState, Option<String>),
    Artifact,
    /// The agent says `more` in message slot `slot`, and finishes it when `fin`.
    Say {
        slot: u8,
        more: String,
        fin: bool,
    },
    /// The agent rewrites the message in `slot` with text that does not extend it.
    Rewrite {
        slot: u8,
    },
    Delivery {
        retryable: bool,
    },
    CancelledBeforeStart,
    CancelRejected {
        retryable: bool,
    },
    /// The agent sends one A2UI operation for surface `s<surface>`: `op` 0 creates, 1 updates
    /// components, 2 updates data, 3 deletes.
    Surface {
        surface: u8,
        op: u8,
    },
    /// The agent's A2UI payload failed the envelope check.
    SurfaceRefused,
    /// The user acts on surface `s0`.
    UiAct {
        ids: bool,
    },
    /// The agent asks the client to draw a trusted `McpCredential` card (`trusted-components/v1`,
    /// ADR 0083).
    Trusted,
    /// The agent reports the branch it pushed (a commit named by `commit`).
    Branch {
        commit: u8,
    },
    /// The agent reports the result of its own checks on the commit named by `commit`.
    Checks {
        passed: bool,
        commit: u8,
    },
    /// The verifier answers the verification in progress.
    Verdict {
        passed: bool,
    },
    /// The verifier answers a verification that is not the one in progress (a late one).
    StaleVerdict,
    /// The verifier cannot be used (for the verification in progress).
    VerifierDown,
    /// The verifier's deadline (of the verification in progress) comes due.
    VerifierDeadline,
    /// A CI provider reports check `name` on the commit named by `commit`.
    Ci {
        name: &'static str,
        commit: u8,
        conclusion: CiConclusion,
    },
    /// The agent reports step `s<id>` (under `s<parent>` when it has one), of kind
    /// [`step_kind`]`(kind)` in state [`step_state`]`(state)`; `by_orchestrator` makes the report
    /// the orchestrator's own (`Input::Step`, attributed to the agent).
    Step {
        id: u8,
        parent: Option<u8>,
        kind: u8,
        state: u8,
        by_orchestrator: bool,
    },
    /// The agent asks `to` (one of three agents the person mentioned: `to % 3`); the asker is the
    /// addressed agent, or, when `by % 3` is not 0 and an ask runs, the `by`-th running ask.
    Ask {
        by: u8,
        to: u8,
    },
    /// A running ask (the `n`-th of those that run) ends: `how` 0 completed, 1 asks a question
    /// back, 2 failed, 3 canceled by its own agent, 4 could not be had, 5 its deadline.
    AskEnd {
        n: u8,
        how: u8,
    },
    /// The asked agent (the `n`-th running ask) reports a step of a tool it called: under its ask.
    AskStep {
        n: u8,
    },
    /// The agent reports a model call's tokens (`usage/v1`, ADR 0056), of task `t<task % 2>`, under
    /// step `s<step>` when it names one; with `total`, the task's totals instead.
    Usage {
        task: u8,
        step: Option<u8>,
        total: bool,
    },
    /// The asked agent (the `n`-th running ask) reports a call's tokens, or with `total` its task's
    /// totals: under its ask.
    AskUsage {
        n: u8,
        total: bool,
    },
    /// The user renames the thread to `title <n>`, in any state.
    Rename {
        n: u8,
    },
    /// The user writes the description `description <n>` (cleared when `n` is 0), in any state.
    Describe {
        n: u8,
    },
    /// The agent reports session `s<session % 3>` (its own child thread) in round `round` (0 for
    /// none yet) ended as `how` (0 still working, 1 completed, 2 failed, 3 canceled, 4 asks for
    /// input), the session closed when `closed` (ADR 0072). The core writes the events owed.
    Session {
        session: u8,
        round: u8,
        how: u8,
        closed: bool,
    },
    /// The log so far is a **parent**: what follows is a fork of it, cut after the turn that holds
    /// event number `at` (modulo the log's length) as `fork_cut` allows, so the log becomes the
    /// copy up to the cut, a `thread_forked` and the fork's own life (ADR 0029). A cut that is
    /// not allowed (the turn is still open) does nothing.
    Fork {
        at: u8,
        edit: bool,
    },
}

/// A call of `task` (the `n`-th action, so the ids differ) under `step`, or the task's totals.
pub fn usage_update(task: &str, n: usize, step: Option<String>, total: bool) -> UsageUpdate {
    let n = u64::try_from(n).unwrap();
    let tokens = TokenCounts {
        input_tokens: 100 + n,
        output_tokens: 10,
        total_tokens: 110 + n,
        ..TokenCounts::default()
    };
    if total {
        UsageUpdate::Total(UsageTotals {
            task: task.to_owned(),
            totals: vec![ModelTokens {
                provider: Some("openai".to_owned()),
                model: "m".to_owned(),
                tokens,
            }],
            sandbox: None,
            sandbox_rejected: None,
        })
    } else {
        UsageUpdate::Call(UsageCall {
            task: task.to_owned(),
            call: format!("c{n}"),
            step,
            provider: Some("openai".to_owned()),
            model: "m".to_owned(),
            tokens,
            context_window: Some(1000),
            billing_id: None,
            response_id: None,
            tools_bytes: None,
            tools_tokens: None,
        })
    }
}

/// Step kind `n % 4`; sub-agent steps are the interesting ones.
pub fn step_kind(n: u8) -> StepKind {
    match n % 4 {
        0 | 1 => StepKind::Subagent,
        2 => StepKind::Command,
        _ => StepKind::Tool,
    }
}

/// Step state `n % 5`.
pub fn step_state(n: u8) -> StepState {
    match n % 5 {
        0 | 1 => StepState::Running,
        2 => StepState::Waiting,
        3 => StepState::Completed,
        _ => StepState::Failed,
    }
}

/// UI catalog `which % 4`, with its real digest: versions 1, 2, 2 (another digest) and 3.
pub fn catalog(which: u8) -> UiCatalogData {
    let (version, tag) = match which % 4 {
        0 => (1, "a"),
        1 => (2, "b"),
        2 => (2, "c"),
        _ => (3, "d"),
    };
    let id = "https://agents.vymalo.com/a2ui/catalogs/chat";
    let catalog =
        json!({"catalogId": id, "components": {"Note": {"type": "object", "title": tag}}});
    UiCatalogData {
        catalog_id: id.to_owned(),
        version,
        digest: orch_core::catalog_digest(&catalog).unwrap(),
        catalog,
    }
}

/// A CI report about commit `commit` (see [`Action::Branch`]), as a surface normalises it.
pub fn ci_report(name: &str, commit: u8, conclusion: CiConclusion) -> CiReport {
    CiReport {
        provider: CiProvider::Generic,
        repository: "github.com/acme/demo".to_owned(),
        sha: format!("{commit:040x}"),
        branch: Some("agent/x".to_owned()),
        name: name.to_owned(),
        conclusion,
        url: Some("https://ci.example.com/runs/1".to_owned()),
        summary: Some("2 tests failed".to_owned()),
    }
}

/// One operation of surface `s<surface>`, in the shapes of the A2UI spec.
pub fn surface_op(surface: u8, op: u8) -> serde_json::Value {
    let id = format!("s{surface}");
    match op % 4 {
        0 => json!({"version": "1.0", "createSurface": {"surfaceId": id, "catalogId": "c"}}),
        1 => json!({"version": "1.0", "updateComponents": {"surfaceId": id, "components": [
            {"id": "root", "component": "Text", "text": "hi"}]}}),
        2 => json!({"version": "1.0", "updateDataModel": {"surfaceId": id, "value": {"n": op}}}),
        _ => json!({"version": "1.0", "deleteSurface": {"surfaceId": id}}),
    }
}

pub fn arb_action() -> impl Strategy<Value = Action> {
    let task_state = prop_oneof![
        4 => Just(AgentTaskState::Working),
        3 => Just(AgentTaskState::InputRequired),
        1 => Just(AgentTaskState::AuthRequired),
        2 => Just(AgentTaskState::Completed),
        1 => Just(AgentTaskState::Failed),
        1 => Just(AgentTaskState::Canceled),
        1 => Just(AgentTaskState::Rejected),
        1 => Just(AgentTaskState::Submitted),
    ];
    let detail = proptest::option::of("[a-z ]{1,8}");
    prop_oneof![
        5 => ("[a-z]{1,8}", any::<bool>()).prop_map(|(text, ids)| Action::User { text, ids }),
        3 => ("[a-z]{1,8}", any::<bool>()).prop_map(|(text, ids)| Action::StopAndSend { text, ids }),
        2 => (0u8..4).prop_map(|which| Action::Catalog { which }),
        1 => Just(Action::Cancel),
        8 => (task_state, detail).prop_map(|(s, d)| Action::Status(s, d)),
        3 => Just(Action::Artifact),
        5 => (0u8..2, "[a-z]{1,4}", any::<bool>())
            .prop_map(|(slot, more, fin)| Action::Say { slot, more, fin }),
        1 => (0u8..2).prop_map(|slot| Action::Rewrite { slot }),
        2 => any::<bool>().prop_map(|retryable| Action::Delivery { retryable }),
        1 => Just(Action::CancelledBeforeStart),
        2 => any::<bool>().prop_map(|retryable| Action::CancelRejected { retryable }),
        4 => (0u8..2, 0u8..4).prop_map(|(surface, op)| Action::Surface { surface, op }),
        1 => Just(Action::SurfaceRefused),
        2 => any::<bool>().prop_map(|ids| Action::UiAct { ids }),
        3 => (0u8..3).prop_map(|commit| Action::Branch { commit }),
        3 => (any::<bool>(), 0u8..3).prop_map(|(passed, commit)| Action::Checks { passed, commit }),
        3 => any::<bool>().prop_map(|passed| Action::Verdict { passed }),
        1 => Just(Action::StaleVerdict),
        1 => Just(Action::VerifierDown),
        1 => Just(Action::VerifierDeadline),
        3 => (0u8..3, prop_oneof![Just("build"), Just("lint")], any::<bool>()).prop_map(
            |(commit, name, ok)| Action::Ci {
                name,
                commit,
                conclusion: if ok { CiConclusion::Success } else { CiConclusion::Failure },
            }
        ),
        6 => (any::<u8>(), any::<u8>()).prop_map(|(by, to)| Action::Ask { by, to }),
        4 => (any::<u8>(), 0u8..6).prop_map(|(n, how)| Action::AskEnd { n, how }),
        3 => any::<u8>().prop_map(|n| Action::AskStep { n }),
        4 => (0u8..2, proptest::option::of(0u8..5), any::<bool>())
            .prop_map(|(task, step, total)| Action::Usage { task, step, total }),
        2 => (any::<u8>(), any::<bool>()).prop_map(|(n, total)| Action::AskUsage { n, total }),
        2 => (0u8..4).prop_map(|n| Action::Rename { n }),
        2 => (0u8..3).prop_map(|n| Action::Describe { n }),
        2 => (any::<u8>(), any::<bool>()).prop_map(|(at, edit)| Action::Fork { at, edit }),
        6 => (0u8..3, 0u8..4, 0u8..5, any::<bool>()).prop_map(|(session, round, how, closed)| {
            Action::Session { session, round, how, closed }
        }),
        10 => (0u8..5, proptest::option::of(0u8..5), 0u8..4, 0u8..5, any::<bool>()).prop_map(
            |(id, parent, kind, state, by_orchestrator)| Action::Step {
                id,
                parent,
                kind,
                state,
                by_orchestrator,
            }
        ),
    ]
}

/// A log that mostly starts the way a real one does, with the user speaking.
pub fn arb_actions() -> impl Strategy<Value = Vec<Action>> {
    (
        proptest::bool::weighted(0.9),
        proptest::collection::vec(arb_action(), 0..40),
    )
        .prop_map(|(lead, mut actions)| {
            if lead {
                actions.insert(
                    0,
                    Action::User {
                        text: "go".to_owned(),
                        ids: false,
                    },
                );
            }
            actions
        })
}

#[derive(Default, Clone)]
struct Slot {
    generation: u32,
    text: String,
}

/// Runs `actions` through `transition` and collects the events it appends, numbered from 1.
/// Actions the state refuses (a message on a finished thread) are skipped, as the service does.
pub fn build(actions: &[Action]) -> Vec<Event> {
    build_under(actions, &GatePolicy::default())
}

/// [`build`] for a thread whose job runs under `gate`.
pub fn build_under(actions: &[Action], gate: &GatePolicy) -> Vec<Event> {
    let user = UserId::new("alice@example.com");
    let agent = AgentId::new("plain");
    let mut state = orch_core::Snapshot {
        state: ThreadState::Queued,
        job: orch_core::Job::with_gate(gate.clone()),
    };
    let mut events: Vec<Event> = Vec::new();
    let mut slots = [Slot::default(), Slot::default()];
    let mut users = 0u32;
    for (n, action) in actions.iter().enumerate() {
        let revision = (n % 3 == 0).then(|| "rev-1".to_owned());
        let agent_input = |update: AgentUpdate| Input::Agent {
            agent: agent.clone(),
            revision: revision.clone(),
            update,
        };
        let mut next_slots = slots.clone();
        if let Action::Fork { at, edit } = action {
            // The log becomes a fork of itself: the copy, the event that ends it, and the
            // snapshot a fork starts as (the parent's gate, no title ledger to speak of).
            let Some(seq) =
                (!events.is_empty()).then(|| events[usize::from(*at) % events.len()].seq)
            else {
                continue;
            };
            let Ok(cut) = fork_cut(&events, state.state, ForkPoint::AfterTurn(seq)) else {
                continue;
            };
            events.truncate(usize::try_from(cut).unwrap());
            state = forked_snapshot(
                &events,
                gate.clone(),
                TitleLedger::default(),
                DescriptionLedger::default(),
            );
            slots = [Slot::default(), Slot::default()];
            events.push(Event {
                seq: cut + 1,
                thread_id: thread_id(),
                at: Timestamp::from_second(1_800_000_000 + cut + 1).unwrap(),
                actor: Actor::user(&user),
                body: EventBody::ThreadForked(ThreadForkedData {
                    from: ForkSource {
                        thread_id: thread_id(),
                        seq: cut,
                    },
                    kind: if *edit {
                        ForkKind::Edit
                    } else {
                        ForkKind::Fork
                    },
                    title: "a parent".to_owned(),
                    description: None,
                    target: AgentTarget {
                        agent_id: agent.clone(),
                        release: None,
                    },
                }),
            });
            continue;
        }
        let input = match action {
            Action::User { text, ids } => {
                users += 1;
                Input::UserMessage {
                    parts: Vec::new(),
                    edge: None,
                    tier_cap: None,
                    network: orch_core::NetworkPin::default(),
                    locale: None,
                    pick: None,
                    signed_prompt: None,
                    client: None,
                    subject: None,
                    user: user.clone(),
                    text: text.clone(),
                    message_id: ids.then(|| format!("m-{users}")),
                    run_id: ids.then(|| format!("r-{users}")),
                    origin: orch_core::Origin::Agui,
                    catalog: None,
                    mentions: Vec::new(),
                    tier: None,
                }
            }
            Action::StopAndSend { text, ids } => {
                users += 1;
                Input::StopAndSend {
                    edge: None,
                    tier_cap: None,
                    network: orch_core::NetworkPin::default(),
                    locale: None,
                    pick: None,
                    signed_prompt: None,
                    client: None,
                    subject: None,
                    user: user.clone(),
                    text: text.clone(),
                    message_id: ids.then(|| format!("m-{users}")),
                    run_id: ids.then(|| format!("r-{users}")),
                    origin: orch_core::Origin::Agui,
                    catalog: None,
                    mentions: Vec::new(),
                    tier: None,
                }
            }
            Action::Catalog { which } => {
                users += 1;
                Input::UserMessage {
                    parts: Vec::new(),
                    edge: None,
                    tier_cap: None,
                    network: orch_core::NetworkPin::default(),
                    locale: None,
                    pick: None,
                    signed_prompt: None,
                    client: None,
                    subject: None,
                    user: user.clone(),
                    text: "with a catalog".to_owned(),
                    message_id: Some(format!("m-{users}")),
                    run_id: Some(format!("r-{users}")),
                    origin: orch_core::Origin::Agui,
                    catalog: Some(catalog(*which)),
                    mentions: Vec::new(),
                    tier: None,
                }
            }
            Action::Cancel => Input::Cancel { user: user.clone() },
            Action::Status(task, detail) => agent_input(AgentUpdate::Status {
                network_tier: None,
                state: *task,
                detail: detail.clone(),
                tier: None,
            }),
            Action::Artifact => agent_input(AgentUpdate::Artifact {
                name: "result".to_owned(),
                mime_type: None,
                uri: Some("https://example.com/pr/1".to_owned()),
                text: None,
            }),
            Action::Say { slot, more, fin } => {
                let s = &mut next_slots[usize::from(*slot)];
                s.text.push_str(more);
                let update = AgentUpdate::Message {
                    message_id: format!("a{slot}-{}", s.generation),
                    text: s.text.clone(),
                    is_final: *fin,
                    purpose: None,
                };
                if *fin {
                    s.generation += 1;
                    s.text.clear();
                }
                agent_input(update)
            }
            Action::Rewrite { slot } => {
                let s = &mut next_slots[usize::from(*slot)];
                s.text = "REWRITTEN".to_owned();
                agent_input(AgentUpdate::Message {
                    message_id: format!("a{slot}-{}", s.generation),
                    text: s.text.clone(),
                    is_final: false,
                    purpose: None,
                })
            }
            Action::Delivery { retryable } => Input::DeliveryFailed {
                reason: "delivery failed".to_owned(),
                retryable: *retryable,
            },
            Action::CancelledBeforeStart => Input::CancelledBeforeStart,
            Action::CancelRejected { retryable } => Input::CancelRejected {
                agent: AgentId::new("coder"),
                reason: "cancel refused".to_owned(),
                retryable: *retryable,
            },
            Action::Surface { surface, op } => agent_input(AgentUpdate::Ui {
                operations: vec![surface_op(*surface, *op)],
            }),
            Action::SurfaceRefused => agent_input(AgentUpdate::UiRejected {
                reason: "message 0: no version".to_owned(),
            }),
            Action::Trusted => agent_input(AgentUpdate::TrustedRequest(TrustedRequestData {
                component: TrustedComponent::McpCredential,
                hints: TrustedHints::default(),
            })),
            Action::Branch { commit } => agent_input(AgentUpdate::Artifact {
                name: "branch".to_owned(),
                mime_type: None,
                uri: None,
                text: Some(
                    json!({"repository": "https://github.com/acme/demo.git", "branch": "agent/x",
                           "commit": format!("{commit:040x}")})
                    .to_string(),
                ),
            }),
            Action::Checks { passed, commit } => agent_input(AgentUpdate::Artifact {
                name: "checks".to_owned(),
                mime_type: None,
                uri: None,
                text: Some(
                    json!({"passed": passed, "commit": format!("{commit:040x}"),
                           "findings": if *passed { json!([]) } else { json!(["it fails"]) }})
                    .to_string(),
                ),
            }),
            Action::Verdict { passed } => Input::VerifierReported {
                attempt: state.job.attempt,
                verification: state.job.verification,
                verdict: orch_core::Verdict {
                    passed: *passed,
                    findings: if *passed {
                        Vec::new()
                    } else {
                        vec!["it is wrong".to_owned()]
                    },
                },
            },
            Action::StaleVerdict => Input::VerifierReported {
                attempt: state.job.attempt,
                verification: state.job.verification + 1,
                verdict: orch_core::Verdict {
                    passed: true,
                    findings: Vec::new(),
                },
            },
            Action::VerifierDown => Input::VerifierFailed {
                attempt: state.job.attempt,
                verification: state.job.verification,
                reason: "the agent could not be reached".to_owned(),
            },
            Action::VerifierDeadline => Input::TimerFired(orch_core::Timer::VerifierDeadline {
                attempt: state.job.attempt,
                verification: state.job.verification,
            }),
            Action::Ci {
                name,
                commit,
                conclusion,
            } => Input::CiReported(ci_report(name, *commit, *conclusion)),
            Action::Step {
                id,
                parent,
                kind,
                state,
                by_orchestrator,
            } => {
                let report = StepReport {
                    id: format!("t/s{id}"),
                    parent: parent.map(|p| format!("t/s{p}")),
                    kind: step_kind(*kind),
                    label: format!("step {id}"),
                    state: step_state(*state),
                    icon: None,
                    detail: None,
                    input: None,
                    output: None,
                };
                if *by_orchestrator {
                    Input::Step {
                        actor: Actor::agent(&agent, revision.clone()),
                        report,
                    }
                } else {
                    agent_input(AgentUpdate::Step(report))
                }
            }
            Action::Ask { by, to } => {
                let to = AgentId::new(["coder", "reviewer", "browser"][usize::from(*to % 3)]);
                // the person mentioned it (the log of a thread whose messages did)
                state.job.mentioned.insert(to.clone());
                let running: Vec<&orch_core::Ask> =
                    state.job.asks.iter().filter(|a| a.is_running()).collect();
                let (caller, actor) = if *by % 3 == 0 || running.is_empty() {
                    (
                        orch_core::Caller::Main,
                        Actor::agent(&agent, revision.clone()),
                    )
                } else {
                    let asker = running[usize::from(*by) % running.len()];
                    (
                        orch_core::Caller::Ask(asker.n),
                        Actor::agent(&asker.agent, None),
                    )
                };
                Input::Ask {
                    actor,
                    caller,
                    agent: to,
                    text: format!("ask {n}"),
                    call_key: None,
                    parent_step: None,
                    limits: orch_core::AskLimits {
                        depth: 3,
                        per_job: 8,
                        running: 4,
                        ..orch_core::AskLimits::default()
                    },
                }
            }
            Action::AskEnd { n, how } => {
                let running: Vec<u32> = state
                    .job
                    .asks
                    .iter()
                    .filter(|a| a.is_running())
                    .map(|a| a.n)
                    .collect();
                // with none running, the end of an ask the job does not have: a late input
                let ask = if running.is_empty() {
                    99
                } else {
                    running[usize::from(*n) % running.len()]
                };
                let job = state.job.number;
                let finished = |outcome, text: Option<&str>| Input::AskFinished {
                    job,
                    ask,
                    revision: None,
                    result: orch_core::AskResult {
                        text: text.map(str::to_owned),
                        question: (outcome == orch_core::AskOutcome::InputRequired)
                            .then(|| "which one?".to_owned()),
                        error: (outcome == orch_core::AskOutcome::Failed)
                            .then(|| "it broke".to_owned()),
                        ..orch_core::AskResult::of(outcome)
                    },
                };
                match how % 6 {
                    0 => finished(orch_core::AskOutcome::Completed, Some("the data")),
                    1 => finished(orch_core::AskOutcome::InputRequired, None),
                    2 => finished(orch_core::AskOutcome::Failed, None),
                    3 => finished(orch_core::AskOutcome::Canceled, None),
                    4 => Input::AskFailed {
                        job,
                        ask,
                        reason: "the agent could not be reached".to_owned(),
                    },
                    _ => Input::TimerFired(orch_core::Timer::AskDeadline { job, ask }),
                }
            }
            Action::AskStep { n } => {
                let running: Vec<u32> = state
                    .job
                    .asks
                    .iter()
                    .filter(|a| a.is_running())
                    .map(|a| a.n)
                    .collect();
                let ask = if running.is_empty() {
                    1
                } else {
                    running[usize::from(*n) % running.len()]
                };
                Input::Step {
                    actor: Actor::agent(&AgentId::new("coder"), None),
                    report: StepReport {
                        id: format!("tool-ask-{ask}"),
                        parent: Some(format!("ask-{ask}")),
                        kind: StepKind::Tool,
                        label: "a tool".to_owned(),
                        state: step_state(*n),
                        icon: None,
                        detail: None,
                        input: None,
                        output: None,
                    },
                }
            }
            Action::Usage { task, step, total } => {
                let task = format!("t{}", task % 2);
                agent_input(AgentUpdate::Usage(usage_update(
                    &task,
                    n,
                    step.map(|s| format!("t/s{s}")),
                    *total,
                )))
            }
            Action::AskUsage { n: which, total } => {
                let running: Vec<u32> = state
                    .job
                    .asks
                    .iter()
                    .filter(|a| a.is_running())
                    .map(|a| a.n)
                    .collect();
                let ask = if running.is_empty() {
                    1
                } else {
                    running[usize::from(*which) % running.len()]
                };
                Input::AskUsage {
                    job: state.job.number,
                    ask,
                    revision: None,
                    usage: usage_update(&format!("ask-task-{ask}"), n, None, *total),
                }
            }
            Action::Fork { .. } => unreachable!("handled above"),
            Action::Session {
                session,
                round,
                how,
                closed,
            } => {
                let session = session % 3;
                let state = match how {
                    1 => Some(AgentTaskState::Completed),
                    2 => Some(AgentTaskState::Failed),
                    3 => Some(AgentTaskState::Canceled),
                    4 => Some(AgentTaskState::InputRequired),
                    _ => Some(AgentTaskState::Working),
                };
                Input::ChildSession {
                    actor: Actor::agent(&agent, revision.clone()),
                    report: orch_core::SessionReport {
                        session: format!("s{session}"),
                        context_id: format!("ctx-{session}"),
                        agent: "helper".to_owned(),
                        description: format!("work {session}"),
                        keep_open: true,
                        by: Some(orch_core::SessionBy::Agent),
                        state: if *closed {
                            orch_core::SessionState::Closed
                        } else if *round > 0
                            && *how <= 4
                            && matches!(state, Some(AgentTaskState::Working))
                        {
                            orch_core::SessionState::Working
                        } else {
                            orch_core::SessionState::Idle
                        },
                        closing: false,
                        round: (*round > 0).then(|| orch_core::RoundReport {
                            number: u32::from(*round),
                            task_id: None,
                            state,
                        }),
                        parent_context_id: None,
                    },
                    child: format!("00000000-0000-7000-8000-00000000010{session}")
                        .parse()
                        .unwrap(),
                }
            }
            Action::Rename { n } => Input::Rename {
                user: user.clone(),
                title: format!("title {n}"),
            },
            Action::Describe { n } => Input::SetDescription {
                user: user.clone(),
                description: if *n == 0 {
                    String::new()
                } else {
                    format!("description {n}")
                },
            },
            Action::UiAct { ids } => {
                users += 1;
                Input::UiAction {
                    tier_cap: None,
                    network: orch_core::NetworkPin::default(),
                    user: user.clone(),
                    action: UiActionData {
                        tier: None,
                        tier_cap: None,
                        network: orch_core::NetworkPin::default(),
                        surface_id: "s0".to_owned(),
                        name: "go".to_owned(),
                        source_component_id: "btn".to_owned(),
                        context: serde_json::Map::new(),
                        version: UiVersion::V1_0,
                        run_id: ids.then(|| format!("r-{users}")),
                    },
                    catalog: None,
                    tier: None,
                }
            }
        };
        let Ok((next, commands)) = orch_core::transition(&state, &input) else {
            continue;
        };
        state = next;
        slots = next_slots;
        for command in commands {
            if let Command::Append(draft) = command {
                let seq = i64::try_from(events.len()).unwrap() + 1;
                events.push(Event {
                    seq,
                    thread_id: thread_id(),
                    at: Timestamp::from_second(1_800_000_000 + seq).unwrap(),
                    actor: draft.actor,
                    body: draft.body,
                });
            }
        }
    }
    events
}
