//! The intake check: an envelope of the profile, `p` against the request, `iat` against the clock.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use orch_prompt_envelope::{
    Binding, MAX_AGE_SECS, MAX_AHEAD_SECS, PresenceError, Received, check_presence,
    requires_signature,
};
use serde_json::json;

const NOW: u64 = 1_800_000_000;

fn head(out: &mut Vec<u8>, major: u8, argument: u64) {
    let m = major << 5;
    match argument {
        0..=23 => out.push(m | u8::try_from(argument).unwrap()),
        24..=0xff => out.extend([m | 24, u8::try_from(argument).unwrap()]),
        0x100..=0xffff => {
            out.push(m | 25);
            out.extend(u16::try_from(argument).unwrap().to_be_bytes());
        }
        _ => {
            out.push(m | 26);
            out.extend(u32::try_from(argument).unwrap().to_be_bytes());
        }
    }
}

fn bstr(out: &mut Vec<u8>, bytes: &[u8]) {
    head(out, 2, bytes.len() as u64);
    out.extend(bytes);
}

/// `[h'{4: kid, 15: {6: iat, 7: nonce}}', {}, p, sig]`, as base64url.
fn envelope(iat: u64, p: [u8; 32]) -> String {
    let mut protected = Vec::new();
    head(&mut protected, 5, 2);
    head(&mut protected, 0, 4);
    bstr(&mut protected, &[7; 8]);
    head(&mut protected, 0, 15);
    head(&mut protected, 5, 2);
    head(&mut protected, 0, 6);
    head(&mut protected, 0, iat);
    head(&mut protected, 0, 7);
    bstr(&mut protected, &[9; 8]);
    let mut v = Vec::new();
    head(&mut v, 4, 4);
    bstr(&mut v, &protected);
    head(&mut v, 5, 0);
    bstr(&mut v, &p);
    bstr(&mut v, &[2; 64]);
    URL_SAFE_NO_PAD.encode(v)
}

fn received(content: &serde_json::Value) -> Received<'_> {
    Received {
        thread: "t-1",
        agent: "adam",
        msg: "m-1",
        content,
        forwarded_props: None,
    }
}

#[test]
fn an_envelope_over_this_request_passes_and_the_binding_is_the_preimage_of_p() {
    let content = json!("hello");
    let r = received(&content);
    let p = Binding::of(&r).p();
    let e = envelope(NOW, p);
    let checked = check_presence(Some(&e), &r, NOW).unwrap();
    assert!(
        std::ptr::eq(checked.envelope, e.as_str()),
        "returned as received"
    );
    assert_eq!(checked.binding, Binding::of(&r));
}

#[test]
fn a_changed_request_is_a_mismatch() {
    let content = json!("hello");
    let e = envelope(NOW, Binding::of(&received(&content)).p());
    let other = json!("hellp");
    assert_eq!(
        check_presence(Some(&e), &received(&other), NOW).unwrap_err(),
        PresenceError::Mismatch
    );
}

#[test]
fn the_window_is_300_seconds_back_and_60_ahead() {
    let content = json!("hello");
    let r = received(&content);
    let p = Binding::of(&r).p();
    let at = |iat: u64| check_presence(Some(&envelope(iat, p)), &r, NOW).map(|_| ());
    assert_eq!(at(NOW - MAX_AGE_SECS), Ok(()));
    assert_eq!(at(NOW - MAX_AGE_SECS - 1), Err(PresenceError::Expired));
    assert_eq!(at(NOW + MAX_AHEAD_SECS), Ok(()));
    assert_eq!(at(NOW + MAX_AHEAD_SECS + 1), Err(PresenceError::Ahead));
}

#[test]
fn debug_of_a_checked_envelope_shows_lengths_and_never_a_value() {
    let content = json!("hello");
    let r = received(&content);
    let e = envelope(NOW, Binding::of(&r).p());
    let checked = check_presence(Some(&e), &r, NOW).unwrap();
    let shown = format!("{checked:?}");
    assert!(shown.contains(&format!("<{} bytes>", e.len())), "{shown}");
    assert!(!shown.contains(&e), "{shown}");
    assert!(!shown.contains(&Binding::of(&r).to_b64u()), "{shown}");
}

#[test]
fn a_compact_jws_and_other_shapes_are_malformed_and_nothing_is_missing() {
    let content = json!("hello");
    let r = received(&content);
    for bad in ["eyJhbGciOiJFUzI1NiJ9..c2ln-_x", "aa.bb.cc", "abc", "AAAA"] {
        assert_eq!(
            check_presence(Some(bad), &r, NOW),
            Err(PresenceError::Malformed),
            "{bad}"
        );
    }
    let long = "A".repeat(orch_prompt_envelope::MAX_ENVELOPE_LEN + 1);
    assert_eq!(
        check_presence(Some(&long), &r, NOW),
        Err(PresenceError::Malformed)
    );
    assert_eq!(check_presence(None, &r, NOW), Err(PresenceError::Missing));
    assert_eq!(
        check_presence(Some(""), &r, NOW),
        Err(PresenceError::Missing)
    );
}

#[test]
fn the_refusals_are_the_contracts() {
    for e in [
        PresenceError::Missing,
        PresenceError::Malformed,
        PresenceError::Mismatch,
        PresenceError::Ahead,
    ] {
        assert_eq!(e.code(), "prompt_signature_invalid");
        assert_eq!(e.client_reason(), "invalid");
    }
    assert_eq!(PresenceError::Expired.code(), "prompt_signature_expired");
    assert_eq!(PresenceError::Expired.client_reason(), "expired");
    assert_eq!(PresenceError::Mismatch.log_reason(), "mismatch");
}

#[test]
fn a_signing_client_is_the_tokens_client_and_an_empty_list_asks_nobody() {
    let list = vec!["desktop".to_owned(), "ios".to_owned()];
    assert!(!requires_signature(&[], Some("desktop")));
    assert!(!requires_signature(&[], Some("")));
    assert!(requires_signature(&list, Some("desktop")));
    assert!(requires_signature(&list, Some("ios")));
    assert!(!requires_signature(&list, Some("web-client")));
    assert!(!requires_signature(&list, None));
    assert!(requires_signature(&list, Some("")));
    for other in ["Desktop", "deskto", " desktop", "desktop ", "desktop,ios"] {
        assert!(!requires_signature(&list, Some(other)), "{other:?}");
    }
}
