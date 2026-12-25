//! The journal sweep (ADR 0094, slice R4): finished runs older than the age go, per agent kind,
//! with their journals; a run that is still open and a younger finished run stay.
//!
//! The Postgres variant skips without `ORCH_TEST_DATABASE_URL`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use orch_agent_adam::testkit::{LocalWorld, scripted_endpoint};
use orch_agent_adam::{JournalSweep, LocalKind};
use orch_core::{AgentId, AgentTaskState, Timestamp};
use orch_ports::{
    AgentClient as _, AgentEndpoint, AgentError, SendContent, SendRequest, TaskHandle,
};

const DAY: Duration = Duration::from_secs(86_400);

fn request(endpoint: AgentEndpoint, text: &str, id: &str) -> SendRequest {
    SendRequest {
        endpoint,
        message_id: id.to_owned(),
        context_id: Some(format!("ctx-{id}")),
        task_id: None,
        reference_task_ids: Vec::new(),
        content: SendContent::Text(text.to_owned()),
        attachments: Vec::new(),
        data: Vec::new(),
        files: Vec::new(),
        release: None,
        ui_catalog: None,
        thread_tools: None,
        history: None,
        steer: false,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        identity: None,
        person: None,
        model_relay: None,
    }
}

fn echo_endpoint() -> AgentEndpoint {
    AgentEndpoint::local(AgentId::new("echo"), LocalKind::Echo.name())
}

/// Sends `text` to `endpoint` and reads the stream until the task is `done` (a terminal state
/// when `finish`, `working` otherwise); returns its handle.
async fn start(
    client: &orch_agent_adam::LocalAgentClient,
    endpoint: AgentEndpoint,
    text: &str,
    id: &str,
    finish: bool,
) -> TaskHandle {
    let mut stream = client
        .send_stream(request(endpoint.clone(), text, id))
        .await
        .unwrap();
    let mut task = None;
    while let Some(env) = stream.next().await {
        let env = env.unwrap();
        task = Some(env.task_id.clone());
        let state = env.task_state;
        if finish {
            if state.is_some_and(AgentTaskState::is_terminal) {
                break;
            }
        } else if state == Some(AgentTaskState::Working) {
            break;
        }
    }
    TaskHandle {
        endpoint,
        task_id: task.expect("the stream carried a task"),
        person: None,
    }
}

async fn exists(client: &orch_agent_adam::LocalAgentClient, task: &TaskHandle) -> bool {
    match client.get_task(task).await {
        Ok(_) => true,
        Err(AgentError::TaskNotFound(_)) => false,
        Err(e) => panic!("get_task failed: {e}"),
    }
}

async fn worlds() -> Vec<(&'static str, LocalWorld)> {
    let mut all = vec![("memory", LocalWorld::memory())];
    match LocalWorld::postgres().await {
        Some(world) => all.push(("postgres", world)),
        None => eprintln!("skipping the Postgres variant: ORCH_TEST_DATABASE_URL is not set"),
    }
    all
}

#[tokio::test]
async fn finished_runs_of_every_kind_go_and_an_open_run_stays() {
    for (backend, world) in worlds().await {
        // The finished runs are made by a process that is stopped first: a stream shows a run's
        // end when its step commits, the worker releases the lease a moment later, and a sweep
        // that met the row in that moment would skip it (`SKIP LOCKED`).
        let writer = world.instance(LocalWorld::options("writer")).await;
        let echoed = start(&writer.client, echo_endpoint(), "hello", "m-echo", true).await;
        let scripted = start(
            &writer.client,
            scripted_endpoint("scripted"),
            "echo hi",
            "m-scr",
            true,
        )
        .await;
        writer.shutdown().await.unwrap();
        let instance = world.instance(LocalWorld::options("sweeper")).await;
        let client = &instance.client;
        let open = start(
            client,
            scripted_endpoint("scripted"),
            "slow forever",
            "m-open",
            false,
        )
        .await;
        let counted = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let sweep = JournalSweep::new(Arc::clone(&instance.agents), Some(30), DAY).on_removed({
            let counted = Arc::clone(&counted);
            move |runs| {
                counted.fetch_add(runs, std::sync::atomic::Ordering::Relaxed);
            }
        });

        // Now: a finished run of today is younger than 30 days, so nothing goes.
        assert_eq!(sweep.pass_at(Timestamp::now()).await, 0, "{backend}");
        assert!(
            exists(client, &echoed).await,
            "{backend}: a young run stays"
        );

        // Sixty days on: both finished runs are older than the age; the open run is not finished.
        let later = Timestamp::now() + jiff::SignedDuration::from_hours(24 * 60);
        assert_eq!(sweep.pass_at(later).await, 2, "{backend}");
        assert!(
            !exists(client, &echoed).await,
            "{backend}: the echo run goes"
        );
        assert!(
            !exists(client, &scripted).await,
            "{backend}: the scripted run goes"
        );
        assert!(exists(client, &open).await, "{backend}: an open run stays");
        let snapshot = client.get_task(&open).await.unwrap();
        assert_eq!(snapshot.state, AgentTaskState::Working, "{backend}");

        // Again: nothing is left to remove.
        assert_eq!(sweep.pass_at(later).await, 0, "{backend}");
        assert_eq!(
            counted.load(std::sync::atomic::Ordering::Relaxed),
            2,
            "{backend}: the counter hears of the runs removed, and of no pass that removed none"
        );
        instance.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn forever_removes_nothing() {
    let world = LocalWorld::memory();
    let instance = world.instance(LocalWorld::options("forever")).await;
    let done = start(
        &instance.client,
        echo_endpoint(),
        "hello",
        "m-forever",
        true,
    )
    .await;
    let sweep = JournalSweep::new(Arc::clone(&instance.agents), None, DAY);
    let later = Timestamp::now() + jiff::SignedDuration::from_hours(24 * 36_500);
    assert_eq!(sweep.pass_at(later).await, 0);
    assert!(exists(&instance.client, &done).await);
    instance.shutdown().await.unwrap();
}

#[tokio::test]
async fn two_sweeps_at_once_remove_each_run_once() {
    for (backend, world) in worlds().await {
        // The runs are made by a process that is stopped before the sweeps start. A stream shows a
        // run's end when the step commits, and the worker releases its lease a moment later; that
        // release locks the row, and the sweep skips a locked row (`SKIP LOCKED`), so a sweep that
        // began in that moment left the run to the next pass and the two together removed five.
        // `shutdown` returns once every step has committed and released.
        let writer = world.instance(LocalWorld::options("writer")).await;
        for i in 0..6 {
            start(
                &writer.client,
                echo_endpoint(),
                "hello",
                &format!("m-{i}"),
                true,
            )
            .await;
        }
        writer.shutdown().await.unwrap();
        let first = world.instance(LocalWorld::options("first")).await;
        let second = world.instance(LocalWorld::options("second")).await;
        let later = Timestamp::now() + jiff::SignedDuration::from_hours(24 * 60);
        let a = JournalSweep::new(Arc::clone(&first.agents), Some(30), DAY);
        let b = JournalSweep::new(Arc::clone(&second.agents), Some(30), DAY);
        let (x, y) = tokio::join!(a.pass_at(later), b.pass_at(later));
        assert_eq!(
            x + y,
            6,
            "{backend}: each run is removed once ({x} and {y})"
        );
        first.shutdown().await.unwrap();
        second.shutdown().await.unwrap();
    }
}
