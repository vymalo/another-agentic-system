//! A person's message parts (ADR 0128): what the core keeps of them and what `check_parts` holds.
//! The core does no I/O, so a file here is a reference: a hash, a size and a type.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::*;
use serde_json::json;

use ThreadState::{Blocked, Done, Queued, Working};

fn user() -> UserId {
    UserId::new("me@example.com")
}

fn hash(c: char) -> String {
    c.to_string().repeat(64)
}

fn file(c: char, size: u64) -> MessagePart {
    MessagePart::File {
        sha256: hash(c),
        size,
        media_type: "image/png".into(),
        filename: Some("shot.png".into()),
    }
}

fn data(value: serde_json::Value) -> MessagePart {
    MessagePart::Data {
        media_type: "application/json".into(),
        data: value,
    }
}

fn said(text: &str, parts: Vec<MessagePart>) -> Input {
    Input::UserMessage {
        user: user(),
        text: text.into(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        parts,
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
        edge: None,
    }
}

fn stop(text: &str) -> Input {
    Input::StopAndSend {
        user: user(),
        text: text.into(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
        edge: None,
    }
}

fn logged(cmds: &[Command]) -> &UserMessageData {
    cmds.iter()
        .find_map(|c| match c {
            Command::Append(EventDraft {
                body: EventBody::UserMessage(m),
                ..
            }) => Some(m),
            _ => None,
        })
        .expect("a user_message event")
}

fn delegated(cmds: &[Command]) -> Option<&Vec<MessagePart>> {
    cmds.iter().find_map(|c| match c {
        Command::Delegate { parts, .. } | Command::Steer { parts, .. } => Some(parts),
        _ => None,
    })
}

// ---- the types

#[test]
fn every_variant_round_trips_in_camel_case() {
    let parts = vec![
        data(json!({"pages": [1, 2]})),
        file('a', 12),
        MessagePart::File {
            sha256: hash('b'),
            size: 1,
            media_type: "text/plain".into(),
            filename: None,
        },
    ];
    let json = serde_json::to_value(&parts).unwrap();
    assert_eq!(
        json[0],
        json!({"kind": "data", "mediaType": "application/json", "data": {"pages": [1, 2]}})
    );
    assert_eq!(
        json[1],
        json!({"kind": "file", "sha256": hash('a'), "size": 12, "mediaType": "image/png", "filename": "shot.png"})
    );
    // an absent name is absent, never null
    assert!(json[2].get("filename").is_none());
    let back: Vec<MessagePart> = serde_json::from_value(json).unwrap();
    assert_eq!(back, parts);
}

#[test]
fn an_unknown_kind_does_not_read() {
    let read = serde_json::from_value::<MessagePart>(json!({"kind": "video", "uri": "x"}));
    assert!(read.is_err());
}

#[test]
fn an_old_event_reads_as_no_parts_and_none_is_written() {
    let old: UserMessageData = serde_json::from_value(json!({"text": "hello"})).unwrap();
    assert!(old.parts.is_empty());
    let written = serde_json::to_value(&old).unwrap();
    assert!(written.get("parts").is_none());

    let mut with = UserMessageData::new("hello");
    with.parts = vec![file('c', 5)];
    let written = serde_json::to_value(&with).unwrap();
    assert_eq!(written["parts"][0]["kind"], "file");
    assert_eq!(
        serde_json::from_value::<UserMessageData>(written).unwrap(),
        with
    );
}

// ---- the transition

#[test]
fn a_first_message_logs_its_parts_and_delegates_them_with_the_text_untouched() {
    let parts = vec![data(json!({"pages": []})), file('a', 9)];
    let (snap, cmds) =
        start_thread(GatePolicy::default(), &said("what is this?", parts.clone())).unwrap();
    assert_eq!(snap.state, Queued);
    let event = logged(&cmds);
    assert_eq!(event.text, "what is this?");
    assert_eq!(event.parts, parts);
    assert_eq!(delegated(&cmds), Some(&parts));
}

#[test]
fn a_message_without_parts_logs_and_delegates_none() {
    let (_, cmds) = start_thread(GatePolicy::default(), &said("hi", Vec::new())).unwrap();
    assert!(logged(&cmds).parts.is_empty());
    assert_eq!(delegated(&cmds), Some(&Vec::new()));
}

#[test]
fn a_message_to_a_blocked_or_finished_thread_delegates_its_parts() {
    for state in [Blocked, Done] {
        let (_, cmds) =
            transition(&Snapshot::new(state), &said("again", vec![file('d', 2)])).unwrap();
        assert_eq!(logged(&cmds).parts, [file('d', 2)], "{state:?}");
        assert!(
            cmds.iter()
                .any(|c| matches!(c, Command::Delegate { parts, .. } if parts == &[file('d', 2)])),
            "{state:?}"
        );
    }
}

#[test]
fn a_message_while_a_job_runs_steers_with_its_parts() {
    let (_, cmds) = transition(
        &Snapshot::new(Working),
        &said("and this", vec![file('e', 2)]),
    )
    .unwrap();
    assert_eq!(logged(&cmds).delivery, Some(Delivery::Steer));
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Command::Steer { parts, .. } if parts == &[file('e', 2)]))
    );
}

#[test]
fn a_message_with_parts_is_refused_while_a_stop_is_pending() {
    let (snap, _) = transition(&Snapshot::new(Working), &stop("wait")).unwrap();
    let refused = transition(&snap, &said("and this", vec![file('f', 2)])).unwrap_err();
    assert_eq!(refused, TransitionError::PartsWhileStopping);
    assert_eq!(refused.class(), ErrorClass::Rejected);
    // words alone are still joined to what is held
    assert!(transition(&snap, &said("and more", Vec::new())).is_ok());
}

fn redelivered(text: &str, parts: Vec<MessagePart>, sent: bool) -> Input {
    Input::Redeliver {
        text: text.into(),
        parts,
        sent,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
    }
}

#[test]
fn a_redelivery_delegates_the_parts_its_message_was_written_with() {
    let parts = vec![data(json!({"pages": []})), file('a', 9)];
    // an open job, a blocked one, and the ones that ended: the message is the next job's
    for state in [Queued, Working, Blocked, Done, ThreadState::Failed] {
        let (_, cmds) = transition(
            &Snapshot::new(state),
            &redelivered("lost", parts.clone(), false),
        )
        .unwrap();
        assert_eq!(delegated(&cmds), Some(&parts), "{state:?}");
        // the event is in the log already: a redelivery writes no second user_message
        assert!(
            !cmds.iter().any(|c| matches!(
                c,
                Command::Append(EventDraft {
                    body: EventBody::UserMessage(_),
                    ..
                })
            )),
            "{state:?}"
        );
    }
}

#[test]
fn a_redelivery_of_a_message_sent_already_delegates_nothing() {
    let (_, cmds) = transition(
        &Snapshot::new(Working),
        &redelivered("sent", vec![file('a', 9)], true),
    )
    .unwrap();
    assert_eq!(delegated(&cmds), None);
}

#[test]
fn a_stop_and_send_carries_no_parts() {
    let (_, cmds) = transition(&Snapshot::new(Working), &stop("wait")).unwrap();
    assert!(logged(&cmds).parts.is_empty());
}

// ---- check_parts

#[test]
fn no_parts_and_a_plain_mix_pass() {
    assert_eq!(check_parts(&[]), Ok(()));
    assert_eq!(
        check_parts(&[
            data(json!({"a": 1})),
            file('a', 1),
            file('b', MAX_FILE_BYTES)
        ]),
        Ok(())
    );
}

#[test]
fn the_part_count_holds_at_its_edge() {
    let many = |n: usize| -> Vec<MessagePart> { (0..n).map(|i| data(json!({ "i": i }))).collect() };
    assert_eq!(check_parts(&many(MAX_PARTS)), Ok(()));
    assert_eq!(
        check_parts(&many(MAX_PARTS + 1)),
        Err(PartsRefusal::TooMany { max: 16 })
    );
}

#[test]
fn the_file_count_holds_at_its_edge() {
    let files = |n: usize| -> Vec<MessagePart> {
        (0..n)
            .map(|i| MessagePart::File {
                sha256: format!("{i:064x}"),
                size: 1,
                media_type: "text/plain".into(),
                filename: None,
            })
            .collect()
    };
    assert_eq!(check_parts(&files(MAX_FILE_PARTS)), Ok(()));
    assert_eq!(
        check_parts(&files(MAX_FILE_PARTS + 1)),
        Err(PartsRefusal::TooManyFiles { max: 10 })
    );
}

/// A data object of exactly `size` bytes in its compact form.
fn object_of(size: usize) -> serde_json::Value {
    // {"k":"..."} is 8 bytes around the filler
    json!({ "k": "x".repeat(size - 8) })
}

#[test]
fn a_data_part_holds_at_8_kib() {
    assert_eq!(serde_json::to_string(&object_of(8192)).unwrap().len(), 8192);
    assert_eq!(check_parts(&[data(object_of(8192))]), Ok(()));
    assert_eq!(
        check_parts(&[data(object_of(8193))]),
        Err(PartsRefusal::DataTooLarge {
            max: MAX_DATA_PART_BYTES
        })
    );
}

#[test]
fn the_data_of_a_message_holds_at_32_kib_together() {
    let four: Vec<_> = (0..4).map(|_| data(object_of(8192))).collect();
    assert_eq!(check_parts(&four), Ok(()));
    let mut five = four;
    five.push(data(json!({})));
    assert_eq!(
        check_parts(&five),
        Err(PartsRefusal::DataTooLarge {
            max: MAX_DATA_BYTES
        })
    );
}

#[test]
fn data_must_be_an_object_of_a_json_type() {
    for value in [json!([1]), json!("x"), json!(1), json!(null)] {
        assert_eq!(
            check_parts(&[data(value)]),
            Err(PartsRefusal::DataNotObject)
        );
    }
    for ok in [
        "application/json",
        "application/vnd.pages+json",
        "application/a+json",
    ] {
        let part = MessagePart::Data {
            media_type: ok.into(),
            data: json!({}),
        };
        assert_eq!(check_parts(&[part]), Ok(()), "{ok}");
    }
    for bad in [
        "text/plain",
        "application/xml",
        "application/+json",
        "application/json; charset=utf-8",
        "Application/JSON",
        "",
    ] {
        let part = MessagePart::Data {
            media_type: bad.into(),
            data: json!({}),
        };
        assert_eq!(
            check_parts(&[part]),
            Err(PartsRefusal::DataMediaType),
            "{bad:?}"
        );
    }
}

#[test]
fn a_file_hash_is_64_lowercase_hex_digits() {
    for bad in ["", "abc", &"A".repeat(64), &"g".repeat(64), &"a".repeat(65)] {
        let part = MessagePart::File {
            sha256: bad.to_owned(),
            size: 1,
            media_type: "image/png".into(),
            filename: None,
        };
        assert_eq!(check_parts(&[part]), Err(PartsRefusal::BadHash), "{bad:?}");
    }
}

#[test]
fn a_file_media_type_is_type_slash_subtype_in_lower_case() {
    for bad in [
        "",
        "png",
        "image/",
        "/png",
        "Image/PNG",
        "image/png; q=1",
        "a b/c",
        "a/b/c",
    ] {
        let part = MessagePart::File {
            sha256: hash('a'),
            size: 1,
            media_type: bad.into(),
            filename: None,
        };
        assert_eq!(
            check_parts(&[part]),
            Err(PartsRefusal::BadMediaType),
            "{bad:?}"
        );
    }
    for ok in [
        "image/png",
        "text/plain",
        "application/pdf",
        "image/svg+xml",
    ] {
        let part = MessagePart::File {
            sha256: hash('a'),
            size: 1,
            media_type: ok.into(),
            filename: None,
        };
        assert_eq!(check_parts(&[part]), Ok(()), "{ok}");
    }
}

#[test]
fn a_file_name_is_one_plain_name() {
    let named = |name: &str| MessagePart::File {
        sha256: hash('a'),
        size: 1,
        media_type: "text/plain".into(),
        filename: Some(name.to_owned()),
    };
    for bad in [
        "",
        "a/b.txt",
        "..\\x.txt",
        ".hidden.",
        " lead",
        "tab\t.txt",
        "rtl\u{202e}txt.exe",
        &"n".repeat(256),
    ] {
        assert_eq!(
            check_parts(&[named(bad)]),
            Err(PartsRefusal::BadFilename),
            "{bad:?}"
        );
    }
    assert_eq!(check_parts(&[named("report (final).txt")]), Ok(()));
    assert_eq!(check_parts(&[named(&"n".repeat(255))]), Ok(()));
}

#[test]
fn a_file_over_10_mib_is_refused() {
    assert_eq!(check_parts(&[file('a', MAX_FILE_BYTES)]), Ok(()));
    assert_eq!(
        check_parts(&[file('a', MAX_FILE_BYTES + 1)]),
        Err(PartsRefusal::FileTooLarge {
            max: MAX_FILE_BYTES
        })
    );
}

#[test]
fn ten_files_of_10_mib_are_exactly_the_100_mib_a_message_may_hold() {
    // the two limits meet: the file count and the file size already keep a message under the total
    assert_eq!(MAX_FILES_BYTES, MAX_FILE_PARTS as u64 * MAX_FILE_BYTES);
    let ten: Vec<_> = "0123456789"
        .chars()
        .map(|c| file(c, MAX_FILE_BYTES))
        .collect();
    assert_eq!(check_parts(&ten), Ok(()));
}

#[test]
fn naming_the_same_file_twice_is_refused() {
    assert_eq!(
        check_parts(&[file('a', 1), file('a', 1)]),
        Err(PartsRefusal::SameFileTwice)
    );
}

#[test]
fn every_refusal_is_invalid() {
    let all = [
        PartsRefusal::TooMany { max: 1 },
        PartsRefusal::TooManyFiles { max: 1 },
        PartsRefusal::DataNotObject,
        PartsRefusal::DataMediaType,
        PartsRefusal::DataTooLarge { max: 1 },
        PartsRefusal::BadHash,
        PartsRefusal::BadMediaType,
        PartsRefusal::BadFilename,
        PartsRefusal::SameFileTwice,
        PartsRefusal::FileTooLarge { max: 1 },
        PartsRefusal::FilesTooLarge { max: 1 },
    ];
    for refusal in all {
        assert_eq!(refusal.class(), ErrorClass::Invalid, "{refusal}");
        assert!(!refusal.is_retryable());
    }
}
