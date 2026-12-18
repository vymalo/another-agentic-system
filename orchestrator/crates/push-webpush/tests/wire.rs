//! What the sender puts on the wire and how it reads the answers, against the mock push service.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use std::time::Duration;

use common::{AUTH, Behaviour, UA_PUBLIC, fixture};
use orch_core::{NotifyClass, ThreadId};
use orch_ports::testkit::notifications::PushOutcome;
use orch_ports::{
    Channel, DeviceAddress, DeviceKeys, EgressPolicy, NotificationId, Push, PushError, PushKind,
    PushSender,
};
use orch_push_webpush::{Vapid, VapidError, WebPushSender, payload};
use uuid::Uuid;

fn address(text: &str) -> DeviceAddress {
    DeviceAddress::new(
        &format!("https://push.example.test/wpush/{text}/{}", Uuid::now_v7()),
        Some(DeviceKeys::new(UA_PUBLIC, AUTH).unwrap()),
    )
    .unwrap()
}

fn push(kind: PushKind, thread: ThreadId) -> Push {
    Push {
        id: NotificationId(Uuid::now_v7()),
        kind,
        thread: Some(thread),
        count: 3,
        collapse: Some(NotifyClass::NeedsYou),
        ttl: Duration::from_secs(900),
    }
}

#[tokio::test]
async fn it_serves_web_push_and_unifiedpush_and_no_other_channel() {
    let f = fixture().await;
    assert!(f.sender.serves(Channel::WebPush));
    assert!(f.sender.serves(Channel::UnifiedPush));
    assert!(!f.sender.serves(Channel::Ntfy));
    assert!(!f.sender.serves(Channel::Apns));
}

#[tokio::test]
async fn an_idle_push_is_normal_urgency_and_a_needs_you_push_is_high() {
    let f = fixture().await;
    let to = address("idle-urgency");
    f.mock.behave(&to, Behaviour::Outcome(PushOutcome::Accepts));
    let thread = ThreadId(Uuid::now_v7());
    for kind in [PushKind::Idle, PushKind::NeedsYou] {
        f.sender.send(&to, &push(kind, thread)).await.unwrap();
    }
    let seen = f.mock.accepted(&to);
    assert_eq!(seen[0].plaintext["kind"], "idle");
    assert_eq!(seen[0].headers["urgency"], "normal");
    assert_eq!(seen[1].headers["urgency"], "high");
}

#[tokio::test]
async fn the_headers_and_the_payload_are_the_ones_of_the_contract() {
    let f = fixture().await;
    let to = address("headers");
    f.mock.behave(&to, Behaviour::Outcome(PushOutcome::Accepts));
    let thread = ThreadId(Uuid::now_v7());
    f.sender
        .send(&to, &push(PushKind::NeedsYou, thread))
        .await
        .unwrap();
    f.sender
        .send(&to, &push(PushKind::Done, thread))
        .await
        .unwrap();
    let seen = f.mock.accepted(&to);
    assert_eq!(seen.len(), 2);
    let first = &seen[0];
    assert_eq!(first.headers["ttl"], "900");
    assert_eq!(first.headers["urgency"], "high");
    assert_eq!(first.headers["content-encoding"], "aes128gcm");
    assert_eq!(seen[1].headers["urgency"], "normal");
    // RFC 8030 section 5.4: at most 32 characters of the URL-safe base64 alphabet
    let topic = &first.headers["topic"];
    assert_eq!(topic.len(), 32);
    assert!(
        topic
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    );
    assert!(!topic.contains(&thread.0.to_string()));
    let members: Vec<_> = first
        .plaintext
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let mut members = members;
    members.sort();
    assert_eq!(members, ["count", "id", "kind", "thread", "v"]);
    assert_eq!(first.plaintext["v"], 1);
    assert_eq!(first.plaintext["kind"], "needs_you");
    assert_eq!(first.plaintext["count"], 3);
    assert_eq!(first.plaintext["thread"], thread.0.to_string());
}

#[tokio::test]
async fn the_payload_of_a_test_push_has_no_thread_member() {
    let test = Push {
        id: NotificationId(Uuid::now_v7()),
        kind: PushKind::Test,
        thread: None,
        count: 1,
        collapse: None,
        ttl: Duration::from_secs(60),
    };
    let json: serde_json::Value = serde_json::from_slice(&payload(&test)).unwrap();
    assert_eq!(json.as_object().unwrap().len(), 4);
    assert_eq!(json["kind"], "test");
}

#[tokio::test]
async fn a_topic_is_per_device_and_per_class() {
    let f = fixture().await;
    let thread = ThreadId(Uuid::now_v7());
    let to = address("topic");
    f.mock.behave(&to, Behaviour::Outcome(PushOutcome::Accepts));
    let mut done = push(PushKind::Done, thread);
    done.collapse = Some(NotifyClass::Done);
    f.sender
        .send(&to, &push(PushKind::NeedsYou, thread))
        .await
        .unwrap();
    f.sender.send(&to, &done).await.unwrap();
    f.sender
        .send(&to, &push(PushKind::NeedsYou, thread))
        .await
        .unwrap();
    let seen = f.mock.accepted(&to);
    assert_ne!(seen[0].headers["topic"], seen[1].headers["topic"]);
    assert_eq!(seen[0].headers["topic"], seen[2].headers["topic"]);
    // another device's secret gives another topic for the same thread and class
    let mut other_auth = common::b64(AUTH);
    other_auth[0] ^= 1;
    let other = orch_push_webpush::topic(
        &other_auth.try_into().unwrap(),
        thread,
        NotifyClass::NeedsYou,
    )
    .unwrap();
    assert_ne!(other, seen[0].headers["topic"]);
}

#[tokio::test]
async fn statuses_become_the_ports_errors() {
    let f = fixture().await;
    let thread = ThreadId(Uuid::now_v7());
    let cases: [(u16, Option<&'static str>, Result<(), PushError>); 12] = [
        (200, None, Ok(())),
        (201, None, Ok(())),
        (404, None, Err(PushError::Gone)),
        (410, None, Err(PushError::Gone)),
        (
            429,
            Some("30"),
            Err(PushError::Retry {
                retry_after: Some(Duration::from_secs(30)),
            }),
        ),
        (
            429,
            Some("Wed, 21 Oct 2026 07:28:00 GMT"),
            Err(PushError::Retry { retry_after: None }),
        ),
        (500, None, Err(PushError::Retry { retry_after: None })),
        (
            503,
            Some("120"),
            Err(PushError::Retry {
                retry_after: Some(Duration::from_secs(120)),
            }),
        ),
        (400, None, Err(PushError::Refused)),
        (401, None, Err(PushError::Refused)),
        (413, None, Err(PushError::Refused)),
        (302, Some("1"), Err(PushError::Refused)),
    ];
    for (status, retry, want) in cases {
        let to = address("status");
        f.mock.behave(&to, Behaviour::Status(status, retry));
        let got = f.sender.send(&to, &push(PushKind::Done, thread)).await;
        assert_eq!(got, want, "status {status}");
    }
}

#[tokio::test]
async fn an_endpoint_the_guard_refuses_is_refused_and_nothing_is_sent() {
    let f = fixture().await;
    let thread = ThreadId(Uuid::now_v7());
    for endpoint in [
        "http://push.example.test/x",
        "https://127.0.0.1/x",
        "https://localhost/x",
        "https://169.254.169.254/latest",
        "https://[::1]/x",
        "https://10.0.0.5/x",
        "https://user:pass@push.example.test/x",
        "https://push.example.test/x?token=1",
    ] {
        let to =
            DeviceAddress::new(endpoint, Some(DeviceKeys::new(UA_PUBLIC, AUTH).unwrap())).unwrap();
        let got = f.sender.send(&to, &push(PushKind::Done, thread)).await;
        assert_eq!(got, Err(PushError::Refused), "{endpoint}");
    }
    assert_eq!(f.mock.requests(), 0);
}

#[tokio::test]
async fn a_name_that_resolves_to_a_private_address_is_refused_at_the_connection() {
    // no test origin: the real connector and its resolver, to a name that is always loopback
    let vapid = Vapid::generate(common::SUBJECT).unwrap();
    let sender = WebPushSender::new(vapid, EgressPolicy::new()).unwrap();
    let to = DeviceAddress::new(
        "https://localhost.localdomain/x",
        Some(DeviceKeys::new(UA_PUBLIC, AUTH).unwrap()),
    )
    .unwrap();
    let got = sender
        .send(&to, &push(PushKind::Done, ThreadId(Uuid::now_v7())))
        .await;
    // refused by the guard when the name resolves to loopback, or a failed lookup (a retry) where
    // the name does not resolve; never a send
    assert!(
        matches!(got, Err(PushError::Refused | PushError::Retry { .. })),
        "{got:?}"
    );
}

#[tokio::test]
async fn an_address_without_keys_or_with_bad_keys_is_refused() {
    let f = fixture().await;
    let thread = ThreadId(Uuid::now_v7());
    let no_keys = DeviceAddress::new("https://push.example.test/x", None).unwrap();
    assert_eq!(
        f.sender.send(&no_keys, &push(PushKind::Done, thread)).await,
        Err(PushError::Refused)
    );
    let bad = DeviceAddress::new(
        "https://push.example.test/x",
        Some(DeviceKeys::new("AAAA", "AAAA").unwrap()),
    )
    .unwrap();
    assert_eq!(
        f.sender.send(&bad, &push(PushKind::Done, thread)).await,
        Err(PushError::Refused)
    );
    assert_eq!(f.mock.requests(), 0);
}

#[tokio::test]
async fn nothing_printed_holds_a_key_an_endpoint_or_a_payload() {
    let f = fixture().await;
    let vapid = Vapid::generate(common::SUBJECT).unwrap();
    let private = vapid.private_key();
    let printed = format!("{vapid:?} {:?}", f.sender);
    assert!(!printed.contains(&*private));
    assert!(!printed.contains(vapid.public_key()));
    // an error after a send with valid keys, to an endpoint with a marker in it
    let to = DeviceAddress::new(
        "https://push.example.test/wpush/marker-6c1f0d2e-never-printed",
        Some(DeviceKeys::new(UA_PUBLIC, AUTH).unwrap()),
    )
    .unwrap();
    f.mock.behave(&to, Behaviour::Outcome(PushOutcome::Gone));
    let error = f
        .sender
        .send(&to, &push(PushKind::Done, ThreadId(Uuid::now_v7())))
        .await
        .unwrap_err();
    let printed = format!("{error} {error:?}");
    assert!(!printed.contains("marker-6c1f0d2e"));
    assert!(!printed.contains("push.example.test"));
}

#[test]
fn a_vapid_key_and_subject_are_checked() {
    let made = Vapid::generate("mailto:ops@example.test").unwrap();
    let again =
        Vapid::from_private_key(&made.private_key(), "https://example.test/contact").unwrap();
    assert_eq!(made.public_key(), again.public_key());
    // a public key is 65 octets, base64url: 87 characters
    assert_eq!(made.public_key().len(), 87);
    assert_eq!(
        Vapid::from_private_key("not a key", "mailto:a@b.test").unwrap_err(),
        VapidError::BadKey
    );
    assert_eq!(
        Vapid::from_private_key("AAAA", "mailto:a@b.test").unwrap_err(),
        VapidError::BadKey
    );
    assert_eq!(
        Vapid::generate("http://example.test").unwrap_err(),
        VapidError::BadSubject
    );
    assert_eq!(
        Vapid::generate("ops@example.test").unwrap_err(),
        VapidError::BadSubject
    );
}

#[tokio::test]
async fn the_test_only_allowance_names_one_host_and_the_guard_still_refuses_every_other() {
    // ADR 0046 (draft amendment): `push.webPush.testOnlyEgressAllow` becomes an allow entry for the exact
    // host name, and nothing else of the guard moves.
    let thread = ThreadId(Uuid::now_v7());
    let to = |endpoint: &str| {
        DeviceAddress::new(endpoint, Some(DeviceKeys::new(UA_PUBLIC, AUTH).unwrap())).unwrap()
    };
    // without the allowance a host that is loopback is refused, and nothing is connected to
    let plain = WebPushSender::new(
        Vapid::generate(common::SUBJECT).unwrap(),
        EgressPolicy::new(),
    )
    .unwrap();
    assert_eq!(
        plain
            .send(&to("https://localhost:1/x"), &push(PushKind::Done, thread))
            .await,
        Err(PushError::Refused)
    );
    // with it the named host passes the guard: the send is a refused connection (port 1), a retry, not
    // a refusal of the guard
    let allowing = EgressPolicy::from_lists(["localhost"], std::iter::empty::<&str>()).unwrap();
    let sender = WebPushSender::new(Vapid::generate(common::SUBJECT).unwrap(), allowing).unwrap();
    let got = sender
        .send(&to("https://localhost:1/x"), &push(PushKind::Done, thread))
        .await;
    assert!(matches!(got, Err(PushError::Retry { .. })), "{got:?}");
    // any other private host, an address, a plain `http` URL and a name that is not listed stay refused
    for endpoint in [
        "https://127.0.0.1:1/x",
        "https://10.0.0.5/x",
        "https://169.254.169.254/latest",
        "https://[::1]:1/x",
        "https://other.localhost:1/x",
        "http://localhost:1/x",
        "https://push.example.test/x",
    ] {
        assert_eq!(
            sender
                .send(&to(endpoint), &push(PushKind::Done, thread))
                .await,
            Err(PushError::Refused),
            "{endpoint}"
        );
    }
}
