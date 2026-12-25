//! The hook over a real socket: the signature, the body, every way to fail closed, and what the client will
//! not do (follow a redirect, speak plain HTTP, read a long answer).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use orch_signup_hook::{
    FirstRun, FirstRunHook, HookError, HookSettings, HttpHook, MAX_ANSWER_BYTES, NONCE_HEADER,
    Person, SIGNATURE_HEADER, SettingsError, SignupHook, TIMESTAMP_HEADER, Verdict, parse_answer,
    sign,
};
use secrecy::SecretString;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const SECRET: &str = "test-only-signup-hook-secret-0123456789";

fn secret() -> SecretString {
    SecretString::from(SECRET)
}

fn person() -> Person {
    Person {
        email: "ada@example.com".into(),
        subject: Some("sub-1".into()),
    }
}

/// One request a mock hook saw: the raw head and the body.
type Exchange = (String, Vec<u8>);

/// What a mock hook saw.
#[derive(Clone, Default)]
struct Seen(Arc<orch_cell::Cell<Vec<Exchange>>>);

/// A mock hook that answers every request with `response` (a whole HTTP response) after `delay`.
async fn mock(response: String, delay: Duration) -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/hook", listener.local_addr().unwrap());
    let seen = Seen::default();
    let kept = seen.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            let response = response.clone();
            let kept = kept.clone();
            tokio::spawn(async move {
                let mut buffer = Vec::new();
                let mut chunk = [0_u8; 2048];
                let (head, body) = loop {
                    let Ok(n) = stream.read(&mut chunk).await else {
                        return;
                    };
                    if n == 0 {
                        return;
                    }
                    buffer.extend_from_slice(&chunk[..n]);
                    if let Some(at) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buffer[..at]).to_string();
                        let length = head
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .and_then(|v| v.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if buffer.len() >= at + 4 + length {
                            break (head, buffer[at + 4..at + 4 + length].to_vec());
                        }
                    }
                };
                kept.0.with(|all| all.push((head, body)));
                tokio::time::sleep(delay).await;
                let _ = stream.write_all(response.as_bytes()).await;
                let _ = stream.shutdown().await;
            });
        }
    });
    (url, seen)
}

fn ok(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn hook(url: &str, timeout_ms: u64) -> HttpHook {
    HttpHook::new(HookSettings::plain_http_for_tests(url, secret(), timeout_ms).unwrap()).unwrap()
}

#[test]
fn the_signature_is_the_hmac_of_the_version_time_nonce_and_body() {
    // computed outside this crate: HMAC-SHA256 over "v1\n<ts>\n<nonce>\n" + body
    let body = br#"{"version":1,"event":"signup","email":"ada@example.com","subject":"sub-1"}"#;
    let signature = sign(
        &secret(),
        "1700000000",
        "00112233445566778899aabbccddeeff",
        body,
    );
    assert_eq!(
        signature,
        "v1=fdac10676afce5811df0ab9f5b3d6aed3c6d1dd1e0847692c44916df070917da"
    );
    // every part is bound
    for (ts, nonce, body) in [
        ("1700000001", "00112233445566778899aabbccddeeff", &body[..]),
        ("1700000000", "00112233445566778899aabbccddeef0", &body[..]),
        ("1700000000", "00112233445566778899aabbccddeeff", &body[1..]),
    ] {
        assert_ne!(sign(&secret(), ts, nonce, body), signature);
    }
    assert_ne!(
        sign(
            &SecretString::from("another-secret-another-secret-0000"),
            "1700000000",
            "00112233445566778899aabbccddeeff",
            body
        ),
        signature
    );
}

#[tokio::test]
async fn the_request_is_signed_and_carries_only_the_address_and_the_subject() {
    let (url, seen) = mock(ok(r#"{"decision":"allow"}"#), Duration::ZERO).await;
    let verdict = hook(&url, 2000).check(&person()).await.unwrap();
    assert_eq!(verdict, Verdict::Allow);
    let (head, body) = seen.0.get()[0].clone();
    assert!(head.starts_with("POST /hook HTTP/1.1"), "{head}");
    assert_eq!(
        String::from_utf8(body.clone()).unwrap(),
        r#"{"version":1,"event":"signup","email":"ada@example.com","subject":"sub-1"}"#
    );
    let header = |name: &str| {
        head.lines()
            .find_map(|l| {
                let (key, value) = l.split_once(':')?;
                key.eq_ignore_ascii_case(name)
                    .then(|| value.trim().to_owned())
            })
            .unwrap_or_else(|| panic!("no {name} in {head}"))
    };
    let (timestamp, nonce, signature) = (
        header(TIMESTAMP_HEADER),
        header(NONCE_HEADER),
        header(SIGNATURE_HEADER),
    );
    assert_eq!(nonce.len(), 32);
    assert!(nonce.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(signature, sign(&secret(), &timestamp, &nonce, &body));
    let now = jiff::Timestamp::now().as_second();
    assert!((now - timestamp.parse::<i64>().unwrap()).abs() < 30);
    assert_eq!(header("content-type"), "application/json");
    // nothing else of the person or the request: no bearer, no cookie
    let lower = head.to_ascii_lowercase();
    assert!(!lower.contains("authorization") && !lower.contains("cookie"));
}

#[tokio::test]
async fn a_subject_that_is_absent_is_left_out_and_each_request_has_its_own_nonce() {
    let (url, seen) = mock(ok(r#"{"decision":"allow"}"#), Duration::ZERO).await;
    let h = hook(&url, 2000);
    let no_sub = Person {
        email: "ada@example.com".into(),
        subject: None,
    };
    h.check(&no_sub).await.unwrap();
    h.check(&no_sub).await.unwrap();
    let seen = seen.0.get();
    assert_eq!(
        String::from_utf8(seen[0].1.clone()).unwrap(),
        r#"{"version":1,"event":"signup","email":"ada@example.com"}"#
    );
    let nonce = |head: &str| {
        head.lines()
            .find(|l| l.to_ascii_lowercase().starts_with("signup-hook-nonce"))
            .unwrap()
            .to_owned()
    };
    assert_ne!(nonce(&seen[0].0), nonce(&seen[1].0));
}

#[tokio::test]
async fn deny_is_a_verdict_with_the_reason_when_there_is_one() {
    let (url, _) = mock(
        ok(r#"{"decision":"deny","reason":"duplicate.phone"}"#),
        Duration::ZERO,
    )
    .await;
    assert_eq!(
        hook(&url, 2000).check(&person()).await.unwrap(),
        Verdict::Deny {
            reason: Some("duplicate.phone".into())
        }
    );
    let (url, _) = mock(ok(r#"{"decision":"deny"}"#), Duration::ZERO).await;
    assert_eq!(
        hook(&url, 2000).check(&person()).await.unwrap(),
        Verdict::Deny { reason: None }
    );
}

#[tokio::test]
async fn a_hook_that_is_slow_fails_closed_with_a_timeout() {
    let (url, _) = mock(ok(r#"{"decision":"allow"}"#), Duration::from_millis(1500)).await;
    let started = std::time::Instant::now();
    let error = hook(&url, 200).check(&person()).await.unwrap_err();
    assert_eq!(error, HookError::Timeout);
    assert!(started.elapsed() < Duration::from_millis(1200));
}

#[tokio::test]
async fn a_hook_that_cannot_be_reached_fails_closed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/hook", listener.local_addr().unwrap());
    drop(listener);
    assert_eq!(
        hook(&url, 1000).check(&person()).await.unwrap_err(),
        HookError::Unreachable
    );
}

#[tokio::test]
async fn any_status_but_200_fails_closed_whatever_the_body_says() {
    for status in [
        "201 Created",
        "204 No Content",
        "400 Bad Request",
        "403 Forbidden",
        "500 Internal Server Error",
        "503 Service Unavailable",
    ] {
        let body = r#"{"decision":"allow"}"#;
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let (url, _) = mock(response, Duration::ZERO).await;
        assert_eq!(
            hook(&url, 2000).check(&person()).await.unwrap_err(),
            HookError::Status,
            "{status}"
        );
    }
}

#[tokio::test]
async fn a_redirect_is_not_followed() {
    // the target would say allow; it must never be asked
    let (target, target_seen) = mock(ok(r#"{"decision":"allow"}"#), Duration::ZERO).await;
    for status in [
        "301 Moved Permanently",
        "302 Found",
        "307 Temporary Redirect",
        "308 Permanent Redirect",
    ] {
        let response = format!(
            "HTTP/1.1 {status}\r\nLocation: {target}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let (url, _) = mock(response, Duration::ZERO).await;
        assert_eq!(
            hook(&url, 2000).check(&person()).await.unwrap_err(),
            HookError::Status,
            "{status}"
        );
    }
    assert!(target_seen.0.get().is_empty());
}

#[tokio::test]
async fn an_answer_that_is_too_long_or_not_the_shape_fails_closed() {
    let long = format!(
        r#"{{"decision":"allow","reason":"{}"}}"#,
        "a".repeat(MAX_ANSWER_BYTES)
    );
    for body in [
        long.as_str(),
        "",
        "allow",
        "[]",
        r#"{"decision":"maybe"}"#,
        r#"{"decision":"ALLOW"}"#,
        r#"{"decision":"allow","extra":1}"#,
        r#"{"decision":"deny","reason":"Has Space"}"#,
        r#"{"decision":"deny","reason":""}"#,
        r#"{"allow":true}"#,
        r#"{"decision":"allow"} trailing"#,
    ] {
        let (url, _) = mock(ok(body), Duration::ZERO).await;
        assert_eq!(
            hook(&url, 2000).check(&person()).await.unwrap_err(),
            HookError::BadAnswer,
            "{body:.60}"
        );
    }
}

#[tokio::test]
async fn an_answer_with_no_length_is_cut_off_at_the_limit() {
    // chunked and endless: the client stops reading at the limit and fails
    let response = format!(
        "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{}",
        "x".repeat(MAX_ANSWER_BYTES * 4)
    );
    let (url, _) = mock(response, Duration::ZERO).await;
    assert_eq!(
        hook(&url, 2000).check(&person()).await.unwrap_err(),
        HookError::BadAnswer
    );
}

#[test]
fn the_answer_reader_is_strict() {
    assert_eq!(
        parse_answer(br#"{"decision":"allow"}"#).unwrap(),
        Verdict::Allow
    );
    // a reason on an allow is read and dropped
    assert_eq!(
        parse_answer(br#"{"decision":"allow","reason":"ok"}"#).unwrap(),
        Verdict::Allow
    );
    assert_eq!(
        parse_answer(&vec![b' '; MAX_ANSWER_BYTES + 1]).unwrap_err(),
        HookError::BadAnswer
    );
}

#[test]
fn the_settings_refuse_what_would_widen_the_reach() {
    let new = |url: &str, ms: u64| HookSettings::new(url, secret(), ms);
    assert!(new("https://hook.example.com/verify", 3000).is_ok());
    assert!(new("https://hook.example.com:8443/verify?tenant=a", 3000).is_ok());
    for url in [
        "http://hook.example.com/verify",
        "ftp://hook.example.com/",
        "https://user:pw@hook.example.com/",
        "https://user@hook.example.com/",
        "https://hook.example.com/#frag",
        "hook.example.com/verify",
        "",
    ] {
        assert_eq!(new(url, 3000).unwrap_err(), SettingsError::Url, "{url}");
    }
    for ms in [0, 99, 10_001] {
        assert_eq!(
            new("https://hook.example.com/", ms).unwrap_err(),
            SettingsError::Timeout
        );
    }
    assert!(new("https://hook.example.com/", 100).is_ok());
    assert!(new("https://hook.example.com/", 10_000).is_ok());
    assert_eq!(
        HookSettings::new("https://hook.example.com/", SecretString::from(""), 3000).unwrap_err(),
        SettingsError::Secret
    );
}

#[test]
fn debug_shows_no_address_url_or_secret() {
    let settings = HookSettings::new("https://hook.example.com/verify", secret(), 3000).unwrap();
    let hook = HttpHook::new(settings.clone()).unwrap();
    let shown = format!("{settings:?} {hook:?} {:?}", person());
    for word in ["hook.example.com", SECRET, "ada@example.com", "sub-1"] {
        assert!(!shown.contains(word), "{word} in {shown}");
    }
}

#[tokio::test]
async fn a_first_run_is_version_2_and_leaves_out_what_is_not_known() {
    let (url, seen) = mock(ok(r#"{"decision":"allow"}"#), Duration::ZERO).await;
    let hook = hook(&url, 2000);
    let mut who = FirstRun {
        person: "idp|42".into(),
        subject: Some("IdP|42".into()),
        email: Some("ada@example.com".into()),
    };
    assert_eq!(hook.check_first_run(&who).await.unwrap(), Verdict::Allow);
    (who.subject, who.email) = (None, None);
    assert_eq!(hook.check_first_run(&who).await.unwrap(), Verdict::Allow);
    let bodies: Vec<_> = seen
        .0
        .get()
        .into_iter()
        .map(|(_, body)| String::from_utf8(body).unwrap())
        .collect();
    assert_eq!(
        bodies,
        [
            r#"{"version":2,"event":"first_run","person":"idp|42","subject":"IdP|42","email":"ada@example.com"}"#,
            r#"{"version":2,"event":"first_run","person":"idp|42"}"#,
        ]
    );
    assert!(!format!("{who:?}").contains("42"));
    // the same signature scheme, over this body
    let signed = hook.sign_first_run(&who, 1_700_000_000, "00112233445566778899aabbccddeeff");
    assert_eq!(
        signed.signature,
        sign(&secret(), "1700000000", &signed.nonce, bodies[1].as_bytes())
    );
}

#[tokio::test]
async fn a_first_run_fails_closed_as_a_sign_up_does() {
    let who = FirstRun {
        person: "p".into(),
        subject: None,
        email: None,
    };
    let (url, _) = mock(ok(r#"{"decision":"allow"}"#), Duration::from_secs(5)).await;
    assert_eq!(
        hook(&url, 100).check_first_run(&who).await,
        Err(HookError::Timeout)
    );
    let (url, _) = mock(
        "HTTP/1.1 500 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
        Duration::ZERO,
    )
    .await;
    assert_eq!(
        hook(&url, 2000).check_first_run(&who).await,
        Err(HookError::Status)
    );
}
