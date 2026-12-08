//! The in-memory `CloudAgents` passes the conformance cases, and counts as the platform does.

#![allow(clippy::unwrap_used)]

use orch_ports::memory::MemoryCloudAgents;
use orch_ports::testkit::cloud_agents::{account, form, id, owner};
use orch_ports::{CloudAgents, CloudAgentsError};

orch_ports::cloud_agents_conformance!(MemoryCloudAgents::new);

#[tokio::test]
async fn the_lower_of_the_sent_limit_and_the_deployments_applies() {
    let c = MemoryCloudAgents::new().with_deployment_limit(1);
    c.create(
        &owner(1),
        &account(1),
        &id(1, "aaaaaa"),
        &form("a"),
        Some(5),
    )
    .await
    .unwrap();
    let err = c
        .create(
            &owner(1),
            &account(1),
            &id(1, "bbbbbb"),
            &form("b"),
            Some(5),
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        CloudAgentsError::Limit {
            limit: 1,
            in_use: 1
        }
    ));
    assert_eq!(c.limits_sent(), vec![Some(5), Some(5)]);
    assert_eq!(c.account_of(&owner(1), &id(1, "aaaaaa")), Some(account(1)));
}

#[tokio::test]
async fn a_platform_that_is_down_is_transient() {
    use orch_core::{Classify, ErrorClass};
    let c = MemoryCloudAgents::new();
    c.set_unavailable(true);
    let err = c.list(&owner(1)).await.unwrap_err();
    assert_eq!(err.class(), ErrorClass::Transient);
}
