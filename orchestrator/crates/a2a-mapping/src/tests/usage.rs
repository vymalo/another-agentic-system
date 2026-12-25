use super::a2ui::ok;
use super::*;

// ---- usage/v1 (ADR 0056) ------------------------------------------------------------------

fn usage_update(state: TaskState, message: Option<Message>, entry: Value) -> StreamResponse {
    StreamResponse::StatusUpdate(TaskStatusUpdateEvent {
        task_id: T.into(),
        context_id: C.into(),
        status: status(state, message),
        metadata: Some(HashMap::from([(USAGE_EXTENSION.to_owned(), entry)])),
    })
}

fn call_report() -> Value {
    json!({"call": "c7", "stepId": "tool:call_2", "provider": "openai", "model": "glm-5.3",
           "inputTokens": 41250, "outputTokens": 812, "totalTokens": 42062,
           "contextWindow": 131072})
}

fn totals_entry() -> Value {
    json!({"totals": [{"provider": "openai", "model": "glm-5.3", "inputTokens": 512000,
                       "outputTokens": 9100, "totalTokens": 521100}]})
}

/// adam-rs ADR 0098: a call that asked for more than the stream carries an `urgency` member
/// (`asked`, `mechanism`, `note?`). The orchestrator does not keep it (usage/v1, section 3); the
/// report must read as it did without it, so one that carries it is not dropped as invalid.
#[test]
fn a_report_with_an_urgency_member_is_read_and_the_member_is_ignored() {
    let mut with = call_report();
    with["urgency"] = json!({"asked": "bulk", "mechanism": "background",
                             "note": {"served": "deferred", "cause": "ceiling"}});
    let read =
        |entry| only(StreamMapper::default().map(usage_update(TaskState::Working, None, entry)));
    let (plain, urgent) = (read(call_report()), read(with));
    assert_eq!(plain.key, urgent.key);
    assert_eq!(plain.update, urgent.update, "the member changes nothing");
    assert!(matches!(
        urgent.update,
        Some(AgentUpdate::Usage(UsageUpdate::Call(_)))
    ));
}

#[test]
fn a_working_update_with_a_report_and_no_message_is_the_report_and_nothing_else() {
    let env =
        only(StreamMapper::default().map(usage_update(TaskState::Working, None, call_report())));
    assert_eq!(env.task_state, Some(AgentTaskState::Working));
    assert_eq!(env.key, IdemKey::Task("a2a:task-1:usage:c7".into()));
    let Some(AgentUpdate::Usage(UsageUpdate::Call(call))) = &env.update else {
        panic!("{env:?}")
    };
    assert_eq!(call.task, T);
    assert_eq!(call.step.as_deref(), Some("task-1/tool:call_2"));
    assert_eq!(call.tokens.total_tokens, 42062);
    assert_eq!(call.context_window, Some(131_072));
}

#[test]
fn a_report_beside_a_message_keeps_the_status_it_came_on() {
    let envs = ok(StreamMapper::default().map(usage_update(
        TaskState::Working,
        Some(msg("m1", Role::Agent, "Reading the code")),
        call_report(),
    )));
    assert_eq!(envs.len(), 2, "{envs:?}");
    assert!(matches!(envs[0].update, Some(AgentUpdate::Usage(_))));
    assert!(matches!(
        &envs[1].update,
        Some(AgentUpdate::Status { state: AgentTaskState::Working, detail: Some(d), tier: None, network_tier: None }) if d == "Reading the code"
    ));
}

#[test]
fn a_report_that_breaks_the_contract_is_rejected_and_is_no_status_either() {
    let mut bad = call_report();
    bad["totalTokens"] = json!(1);
    let env = only(StreamMapper::default().map(usage_update(TaskState::Working, None, bad)));
    assert_eq!(
        env.update,
        Some(AgentUpdate::UsageRejected(
            orch_core::UsageInvalid::TotalNotSum
        ))
    );
}

#[test]
fn totals_on_a_status_update_are_not_read_there_they_are_the_tasks() {
    for state in [
        TaskState::Completed,
        TaskState::Failed,
        TaskState::Canceled,
        TaskState::Rejected,
        TaskState::InputRequired,
        TaskState::AuthRequired,
    ] {
        let env = only(StreamMapper::default().map(usage_update(state, None, totals_entry())));
        assert!(
            matches!(env.update, Some(AgentUpdate::Status { .. })),
            "{env:?}"
        );
    }
}

#[test]
fn an_entry_on_another_state_or_under_a_near_miss_uri_is_a_plain_status() {
    let env =
        only(StreamMapper::default().map(usage_update(TaskState::Submitted, None, call_report())));
    assert_eq!(env.update, None);
    for near in [
        "https://agents.vymalo.com/a2a/extensions/usage/v2",
        "https://agents.vymalo.com/a2a/extensions/usage/v1/",
    ] {
        let env = only(StreamMapper::default().map(StreamResponse::StatusUpdate(
            TaskStatusUpdateEvent {
                task_id: T.into(),
                context_id: C.into(),
                status: status(TaskState::Working, None),
                metadata: Some(HashMap::from([(near.to_owned(), call_report())])),
            },
        )));
        assert!(
            matches!(env.update, Some(AgentUpdate::Status { .. })),
            "{near}"
        );
    }
}

#[test]
fn a_poll_says_the_tasks_totals_under_the_keys_of_the_stream() {
    let mut finished = task(TaskState::Completed, vec![], None);
    finished.metadata = Some(HashMap::from([(
        USAGE_EXTENSION.to_owned(),
        totals_entry(),
    )]));
    let snap = snapshot(&finished).unwrap();
    let read = usage_totals(&finished).unwrap();
    assert_eq!(snap.envelopes.len(), 2, "{:?}", snap.envelopes);
    assert_eq!(
        (&snap.envelopes[0].key, &snap.envelopes[0].update),
        (&read.key, &read.update)
    );
    assert_eq!(
        read.key,
        IdemKey::Turn("task-1:usage-total:completed".into())
    );
    assert_eq!(read.task_state, None, "the status says the state");
    let Some(AgentUpdate::Usage(UsageUpdate::Total(totals))) = &read.update else {
        panic!("{read:?}")
    };
    assert_eq!(totals.totals[0].tokens.total_tokens, 521_100);
    // a task that works holds no totals yet
    let mut working = finished.clone();
    working.status = status(TaskState::Working, None);
    assert_eq!(usage_totals(&working), None);
    assert!(
        snapshot(&working)
            .unwrap()
            .envelopes
            .iter()
            .all(|e| !matches!(e.update, Some(AgentUpdate::Usage(_))))
    );
}

#[test]
fn a_tasks_totals_carry_the_sandbox_beside_them_and_ignore_what_else_is_there() {
    // the shapes of usage/v1's `sandbox` (adam-rs ADR 0043), as a task's metadata holds them
    let read = |entry: Value| {
        let mut finished = task(TaskState::Completed, vec![], None);
        finished.metadata = Some(HashMap::from([(USAGE_EXTENSION.to_owned(), entry)]));
        let env = usage_totals(&finished).unwrap();
        let Some(AgentUpdate::Usage(UsageUpdate::Total(totals))) = env.update else {
            panic!("{env:?}")
        };
        totals
    };
    let measured = read(json!({
        "totals": [{"provider": "openai", "model": "glm-5.3", "inputTokens": 5,
                    "outputTokens": 2, "totalTokens": 7, "somethingNew": true}],
        "sandbox": {"environment": "kubernetes", "usage": [
            {"cpuMillis": 250, "memoryBytes": 536870912, "commands": 12, "milliseconds": 81234.0}]},
        "somethingNew": {"a": 1}
    }));
    assert_eq!(measured.totals[0].tokens.total_tokens, 7);
    let sandbox = measured.sandbox.unwrap();
    assert_eq!(
        sandbox.environment,
        orch_core::SandboxEnvironment::Kubernetes
    );
    assert_eq!(sandbox.usage.unwrap()[0].milliseconds, 81234);
    // a run that made no model call: `totals` is there and empty, the sandbox is the news
    let only = read(json!({"totals": [], "sandbox": {"environment": "local"}}));
    assert!(only.totals.is_empty());
    assert_eq!(only.sandbox.unwrap().usage, None, "not measured, not zero");
    // a sandbox that breaks the contract does not take the tokens with it
    let broken = read(json!({
        "totals": [{"model": "m", "inputTokens": 5, "outputTokens": 2, "totalTokens": 7}],
        "sandbox": {"environment": "kubernetes", "usage": [{"commands": 1.5, "milliseconds": 2}]}
    }));
    assert_eq!(broken.totals[0].tokens.total_tokens, 7);
    assert_eq!(broken.sandbox, None);
    assert_eq!(
        broken.sandbox_rejected,
        Some(orch_core::UsageInvalid::BadCount)
    );
    // while totals that are themselves broken are still refused as a whole
    let mut finished = task(TaskState::Completed, vec![], None);
    finished.metadata = Some(HashMap::from([(
        USAGE_EXTENSION.to_owned(),
        json!({"totals": [{"model": "m", "inputTokens": 5, "outputTokens": 2, "totalTokens": 9}],
               "sandbox": {"environment": "local"}}),
    )]));
    assert_eq!(
        usage_totals(&finished).unwrap().update,
        Some(AgentUpdate::UsageRejected(
            orch_core::UsageInvalid::TotalNotSum
        ))
    );
}

#[test]
fn an_end_without_totals_is_what_the_adapter_reads_the_task_for() {
    assert_eq!(
        wants_usage_totals(&status_update(TaskState::Completed, None)),
        Some(T)
    );
    assert_eq!(
        wants_usage_totals(&status_update(TaskState::InputRequired, None)),
        Some(T)
    );
    // an entry on the update is not the task's: the task is read all the same
    assert_eq!(
        wants_usage_totals(&usage_update(TaskState::Completed, None, totals_entry())),
        Some(T)
    );
    assert_eq!(
        wants_usage_totals(&status_update(TaskState::Working, None)),
        None
    );
    assert_eq!(
        wants_usage_totals(&StreamResponse::Task(task(
            TaskState::Completed,
            vec![],
            None
        ))),
        None
    );
}
