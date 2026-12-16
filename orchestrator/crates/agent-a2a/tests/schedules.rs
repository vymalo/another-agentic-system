//! `schedules/v1` (ADR 0008, `docs/api/schedules-v1.md`) against the in-process A2A agent over real
//! HTTP: the operations, the card that decides on each call, the refusals, and the firings.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::time::Duration;

use jiff::Timestamp;
use orch_agent_a2a::{A2aAgentClient, A2aConfig};
use orch_core::{AgentTaskState, SCHEDULES_EXTENSION};
use orch_ports::{
    AgentClient, AgentEndpoint, AgentScheduleError, AgentWhen, ScheduleAnswer, ScheduleCall,
};
use orch_testsupport::{FakeAgent, FakeAgentOptions, FakeSchedules, eventually};

fn client() -> A2aAgentClient {
    A2aAgentClient::new(A2aConfig {
        use_system_proxy: false,
        ..A2aConfig::default()
    })
    .unwrap()
}

async fn agent(listed: bool, schedules: FakeSchedules) -> FakeAgent {
    FakeAgent::spawn(FakeAgentOptions {
        extensions: if listed {
            vec![SCHEDULES_EXTENSION.to_owned()]
        } else {
            Vec::new()
        },
        schedules: Some(schedules),
        ..FakeAgentOptions::default()
    })
    .await
}

fn create(prompt: &str) -> ScheduleCall {
    ScheduleCall::Create {
        when: AgentWhen::Cron {
            expr: "0 9 * * *".to_owned(),
            zone: "UTC".to_owned(),
        },
        prompt: prompt.to_owned(),
    }
}

#[tokio::test]
async fn create_list_and_delete_round_trip() {
    let fake = agent(true, FakeSchedules::default()).await;
    let ep: AgentEndpoint = fake.endpoint("coder", None);
    let c = client();
    let ScheduleAnswer::Created(made) = c.schedule_call(&ep, create("news")).await.unwrap() else {
        panic!("a create answers the schedule");
    };
    let ScheduleAnswer::Listed(all) = c.schedule_call(&ep, ScheduleCall::List).await.unwrap()
    else {
        panic!("a list answers the schedules");
    };
    assert_eq!(
        all.iter().map(|r| r.id.clone()).collect::<Vec<_>>(),
        vec![made.id.clone()]
    );
    // the request activated the extension
    assert!(
        fake.rpc_extensions("send_message")
            .iter()
            .all(|h| h.iter().any(|e| e.contains(SCHEDULES_EXTENSION)))
    );
    let gone = c
        .schedule_call(
            &ep,
            ScheduleCall::Delete {
                id: made.id.clone(),
            },
        )
        .await
        .unwrap();
    assert_eq!(gone, ScheduleAnswer::Deleted(made.id.clone()));
    // another delete is the agent's refusal
    assert!(matches!(
        c.schedule_call(&ep, ScheduleCall::Delete { id: made.id })
            .await,
        Err(AgentScheduleError::Refused(_))
    ));
}

#[tokio::test]
async fn a_card_without_the_extension_is_not_offered_and_nothing_is_sent() {
    let fake = agent(false, FakeSchedules::default()).await;
    let ep = fake.endpoint("coder", None);
    let c = client();
    assert!(matches!(
        c.schedule_call(&ep, create("news")).await,
        Err(AgentScheduleError::NotOffered)
    ));
    assert!(matches!(
        c.scheduled_firings(&ep, Timestamp::UNIX_EPOCH).await,
        Err(AgentScheduleError::NotOffered)
    ));
    assert_eq!(fake.rpc_count("send_message"), 0);
    assert_eq!(fake.rpc_count("list_tasks"), 0);
    // the card is read on each call: the extension comes and goes
    fake.set_extensions(&[SCHEDULES_EXTENSION]);
    assert!(c.schedule_call(&ep, create("news")).await.is_ok());
    fake.set_extensions(&[]);
    assert!(matches!(
        c.schedule_call(&ep, ScheduleCall::List).await,
        Err(AgentScheduleError::NotOffered)
    ));
}

#[tokio::test]
async fn the_agents_refusals_are_typed() {
    let fake = agent(
        true,
        FakeSchedules {
            cap: Some(1),
            fire_after: None,
            pause: false,
        },
    )
    .await;
    let ep = fake.endpoint("coder", None);
    let c = client();
    assert!(matches!(
        c.schedule_call(&ep, create("   ")).await,
        Err(AgentScheduleError::Refused(_))
    ));
    c.schedule_call(&ep, create("one")).await.unwrap();
    assert!(matches!(
        c.schedule_call(&ep, create("two")).await,
        Err(AgentScheduleError::AtCap(_))
    ));
}

#[tokio::test]
async fn a_firing_is_a_task_in_the_schedules_context() {
    let fake = agent(
        true,
        FakeSchedules {
            cap: None,
            fire_after: Some(Duration::from_millis(50)),
            pause: false,
        },
    )
    .await;
    let ep = fake.endpoint("coder", None);
    let c = client();
    let ScheduleAnswer::Created(made) = c.schedule_call(&ep, create("news")).await.unwrap() else {
        panic!("created");
    };
    let since = Timestamp::UNIX_EPOCH;
    let firings = eventually("the schedule fires", || async {
        let f = c.scheduled_firings(&ep, since).await.unwrap();
        (!f.is_empty()).then_some(f)
    })
    .await;
    assert_eq!(firings[0].remote_id, made.id);
    assert_eq!(firings[0].state, AgentTaskState::Completed);
    assert_eq!(firings[0].answer, "scheduled: news");
    assert!(!firings[0].due.is_empty());
}

#[tokio::test]
async fn pause_and_resume_work_on_a_card_that_declares_pause_and_say_so_in_the_list() {
    let fake = agent(
        true,
        FakeSchedules {
            pause: true,
            ..FakeSchedules::default()
        },
    )
    .await;
    let ep: AgentEndpoint = fake.endpoint("coder", None);
    let c = client();
    assert!(c.read_card(&ep).await.unwrap().schedules_pause);
    let ScheduleAnswer::Created(made) = c.schedule_call(&ep, create("news")).await.unwrap() else {
        panic!("a create answers the schedule");
    };
    assert!(!made.paused);
    let paused = |all: ScheduleAnswer| match all {
        ScheduleAnswer::Listed(all) => all[0].paused,
        other => panic!("a list answers the schedules, not {other:?}"),
    };
    assert_eq!(
        c.schedule_call(
            &ep,
            ScheduleCall::Pause {
                id: made.id.clone()
            }
        )
        .await
        .unwrap(),
        ScheduleAnswer::Paused(made.id.clone())
    );
    assert!(paused(
        c.schedule_call(&ep, ScheduleCall::List).await.unwrap()
    ));
    // idempotent
    c.schedule_call(
        &ep,
        ScheduleCall::Pause {
            id: made.id.clone(),
        },
    )
    .await
    .unwrap();
    assert_eq!(
        c.schedule_call(
            &ep,
            ScheduleCall::Resume {
                id: made.id.clone()
            }
        )
        .await
        .unwrap(),
        ScheduleAnswer::Resumed(made.id.clone())
    );
    assert!(!paused(
        c.schedule_call(&ep, ScheduleCall::List).await.unwrap()
    ));
    // an id that is not the caller's is refused, as for a delete
    assert!(matches!(
        c.schedule_call(&ep, ScheduleCall::Pause { id: "nope".into() })
            .await,
        Err(AgentScheduleError::Refused(_))
    ));
}

#[tokio::test]
async fn a_card_that_does_not_declare_pause_is_sent_neither_operation() {
    let fake = agent(true, FakeSchedules::default()).await;
    let ep: AgentEndpoint = fake.endpoint("coder", None);
    let c = client();
    assert!(!c.read_card(&ep).await.unwrap().schedules_pause);
    let ScheduleAnswer::Created(made) = c.schedule_call(&ep, create("news")).await.unwrap() else {
        panic!("a create answers the schedule");
    };
    for call in [
        ScheduleCall::Pause {
            id: made.id.clone(),
        },
        ScheduleCall::Resume {
            id: made.id.clone(),
        },
    ] {
        assert!(matches!(
            c.schedule_call(&ep, call).await,
            Err(AgentScheduleError::PauseNotOffered)
        ));
    }
}

#[tokio::test]
async fn a_paused_schedule_does_not_fire() {
    let fake = agent(
        true,
        FakeSchedules {
            pause: true,
            fire_after: Some(Duration::from_millis(300)),
            ..FakeSchedules::default()
        },
    )
    .await;
    let ep: AgentEndpoint = fake.endpoint("coder", None);
    let c = client();
    let ScheduleAnswer::Created(made) = c.schedule_call(&ep, create("news")).await.unwrap() else {
        panic!("a create answers the schedule");
    };
    c.schedule_call(
        &ep,
        ScheduleCall::Pause {
            id: made.id.clone(),
        },
    )
    .await
    .unwrap();
    tokio::time::sleep(Duration::from_millis(900)).await;
    let since = Timestamp::now() - jiff::SignedDuration::from_hours(1);
    assert!(c.scheduled_firings(&ep, since).await.unwrap().is_empty());
}
