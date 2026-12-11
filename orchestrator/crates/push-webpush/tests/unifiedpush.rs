//! N6 (ADR 0077): a UnifiedPush distributor's endpoint is a Web Push endpoint, so the sender of N4
//! speaks to it unchanged. These cases use endpoints shaped as distributors publish them (an
//! ntfy-style `up…` path, a self-hosted one on its own port) against the mock push service.
//! No real distributor is involved. The device's keys are the RFC 8291 example's (*test-only*).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use std::time::Duration;

use common::{AUTH, Behaviour, UA_PUBLIC, fixture};
use orch_core::{NotifyClass, ThreadId};
use orch_ports::testkit::notifications::PushOutcome;
use orch_ports::{
    Channel, DeviceAddress, DeviceKeys, NotificationId, Push, PushError, PushKind, PushSender,
};
use uuid::Uuid;

/// An endpoint on `origin`, with the path of an ntfy-style distributor: `/up` and a random topic.
fn distributor(origin: &str) -> DeviceAddress {
    DeviceAddress::new(
        &format!("{origin}/up{}", Uuid::now_v7().simple()),
        Some(DeviceKeys::new(UA_PUBLIC, AUTH).unwrap()),
    )
    .unwrap()
}

fn push(kind: PushKind, thread: Option<ThreadId>) -> Push {
    Push {
        id: NotificationId(Uuid::now_v7()),
        kind,
        thread,
        count: 1,
        collapse: thread.map(|_| NotifyClass::NeedsYou),
        ttl: Duration::from_secs(600),
    }
}

#[tokio::test]
async fn a_distributor_endpoint_gets_the_same_encrypted_push_as_a_browser_one() {
    let f = fixture().await;
    assert!(f.sender.serves(Channel::UnifiedPush));
    let to = distributor("https://ntfy.example.test");
    f.mock.expect_audience(&to, "https://ntfy.example.test");
    f.mock.behave(&to, Behaviour::Outcome(PushOutcome::Accepts));
    let thread = ThreadId(Uuid::now_v7());
    f.sender
        .send(&to, &push(PushKind::NeedsYou, Some(thread)))
        .await
        .unwrap();
    // the mock opened it as the device would, checked the VAPID claims and the headers
    let seen = f.mock.accepted(&to);
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].headers["content-encoding"], "aes128gcm");
    assert_eq!(seen[0].headers["urgency"], "high");
    assert_eq!(seen[0].plaintext["kind"], "needs_you");
    assert_eq!(seen[0].plaintext["thread"], thread.0.to_string());
}

#[tokio::test]
async fn the_vapid_audience_is_the_origin_of_the_distributor_with_its_port() {
    let f = fixture().await;
    let to = distributor("https://push.self-hosted.example.test:8443");
    // a mock that demands the origin without the port refuses the push
    f.mock
        .expect_audience(&to, "https://push.self-hosted.example.test");
    f.mock.behave(&to, Behaviour::Outcome(PushOutcome::Accepts));
    let refused = f.sender.send(&to, &push(PushKind::Done, None)).await;
    assert!(matches!(refused, Err(PushError::Refused)), "{refused:?}");
    assert!(f.mock.accepted(&to).is_empty());
    // with the port (RFC 6454, as `Origin` serializes it) it is accepted
    f.mock
        .expect_audience(&to, "https://push.self-hosted.example.test:8443");
    f.sender
        .send(&to, &push(PushKind::Done, None))
        .await
        .unwrap();
    assert_eq!(f.mock.accepted(&to).len(), 1);
}

#[tokio::test]
async fn a_distributor_that_forgot_the_device_drops_it() {
    let f = fixture().await;
    let gone = distributor("https://ntfy.example.test");
    f.mock.expect_audience(&gone, "https://ntfy.example.test");
    f.mock.behave(&gone, Behaviour::Status(404, None));
    assert!(matches!(
        f.sender.send(&gone, &push(PushKind::Done, None)).await,
        Err(PushError::Gone)
    ));
    let expired = distributor("https://ntfy.example.test");
    f.mock
        .expect_audience(&expired, "https://ntfy.example.test");
    f.mock
        .behave(&expired, Behaviour::Outcome(PushOutcome::Gone));
    assert!(matches!(
        f.sender.send(&expired, &push(PushKind::Done, None)).await,
        Err(PushError::Gone)
    ));
}

#[tokio::test]
async fn a_busy_distributor_is_retried_with_its_delay() {
    let f = fixture().await;
    let to = distributor("https://ntfy.example.test");
    f.mock.expect_audience(&to, "https://ntfy.example.test");
    f.mock.behave(&to, Behaviour::Status(429, Some("7")));
    match f.sender.send(&to, &push(PushKind::Done, None)).await {
        Err(PushError::Retry { retry_after }) => {
            assert_eq!(retry_after, Some(Duration::from_secs(7)));
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_distributor_on_a_private_address_is_refused_and_nothing_is_sent() {
    // a distributor on the person's own LAN is not reachable by the server (ADR 0046)
    let f = fixture().await;
    let to = distributor("https://192.168.1.20:8080");
    f.mock.behave(&to, Behaviour::Outcome(PushOutcome::Accepts));
    let sent = f.sender.send(&to, &push(PushKind::Done, None)).await;
    assert!(matches!(sent, Err(PushError::Refused)), "{sent:?}");
    assert_eq!(f.mock.requests(), 0);
}
