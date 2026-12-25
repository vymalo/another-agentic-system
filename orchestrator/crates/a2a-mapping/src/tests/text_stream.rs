use super::a2ui::ok;
use super::steps::{step_entry, step_message};
use super::*;

// ---- streamed text (ADR 0027) --------------------------------------------------------

/// A chunk of stream `id`: one text part, the entry under the URI.
pub(super) fn chunk(id: &str, offset: u64, text: &str, append: bool, last: bool) -> StreamResponse {
    let mut a = art(id, Some("reply"), vec![Part::text(text)]);
    a.extensions = Some(vec![TEXT_STREAM_EXTENSION.to_owned()]);
    a.metadata = Some(HashMap::from([(
        TEXT_STREAM_EXTENSION.to_owned(),
        json!({"offset": offset}),
    )]));
    artifact_update(a, Some(append), Some(last))
}

/// A status message that states the whole text of stream `id`.
fn marked(message_id: &str, stream: Value, text: &str) -> Message {
    let mut m = msg(message_id, Role::Agent, text);
    m.metadata = Some(HashMap::from([(
        TEXT_STREAM_EXTENSION.to_owned(),
        json!({"streamId": stream}),
    )]));
    m
}

pub(super) fn live_of(env: &AgentEnvelope) -> &LiveChunk {
    env.live
        .as_ref()
        .unwrap_or_else(|| panic!("not a live chunk: {env:?}"))
}

#[test]
fn a_chunk_is_a_live_piece_that_is_never_applied_and_never_an_artifact() {
    let mut mapper = StreamMapper::default();
    let first = only(mapper.map(chunk("S", 0, "Fib", false, false)));
    assert_eq!(
        live_of(&first),
        &LiveChunk {
            message_id: "S".into(),
            offset: 0,
            text: "Fib".into(),
            end: LiveEnd::Open,
            kind: orch_core::LiveKind::Reply,
        }
    );
    assert_eq!(first.update, None, "nothing of it is applied");
    assert_eq!(first.task_state, None);
    assert_eq!((first.task_id.as_str(), first.context_id.as_str()), (T, C));
    assert_eq!(first.key, IdemKey::Turn("task-1:live:S:0".into()));
    // The next chunk is its own piece at once, not held back to be assembled.
    let second = only(mapper.map(chunk("S", 3, "onacci ", true, false)));
    assert_eq!(live_of(&second).offset, 3);
    assert_eq!(second.key, IdemKey::Turn("task-1:live:S:3".into()));
    let last = only(mapper.map(chunk("S", 10, "in Rust.", true, true)));
    assert_eq!(live_of(&last).end, LiveEnd::Last);
    // Nothing is left to assemble: the next event brings no artifact.
    let status = only(mapper.map(status_update(TaskState::Completed, None)));
    assert!(matches!(status.update, Some(AgentUpdate::Status { .. })));
}

#[test]
fn a_whole_offset_may_be_written_as_a_float_as_the_a2a_sdk_does() {
    // metadata is a protobuf Struct: `10` comes back as `10.0`
    for (written, want) in [(json!(10), 10), (json!(10.0), 10), (json!(0.0), 0)] {
        let mut event = chunk("S", 0, "x", true, false);
        if let StreamResponse::ArtifactUpdate(u) = &mut event {
            u.artifact.metadata = Some(HashMap::from([(
                TEXT_STREAM_EXTENSION.to_owned(),
                json!({"offset": written}),
            )]));
        }
        let env = only(StreamMapper::default().map(event));
        assert_eq!(live_of(&env).offset, want);
    }
}

#[test]
fn the_end_of_a_chunk_is_the_last_one_or_the_agent_giving_up() {
    let end_of = |event: StreamResponse| live_of(&only(StreamMapper::default().map(event))).end;
    assert_eq!(end_of(chunk("S", 0, "a", false, false)), LiveEnd::Open);
    assert_eq!(end_of(chunk("S", 0, "a", false, true)), LiveEnd::Last);
    let abandoned = |last: bool| {
        let mut event = chunk("S", 5, "", true, last);
        if let StreamResponse::ArtifactUpdate(u) = &mut event {
            u.artifact.metadata = Some(HashMap::from([(
                TEXT_STREAM_EXTENSION.to_owned(),
                json!({"offset": 5, "abandoned": true}),
            )]));
        }
        event
    };
    assert_eq!(end_of(abandoned(true)), LiveEnd::Abandoned);
    // Said without `lastChunk`, giving up ends the stream too.
    assert_eq!(end_of(abandoned(false)), LiveEnd::Abandoned);
}

#[test]
fn offsets_are_utf8_bytes_as_sent_and_the_text_is_kept_whole() {
    let env = only(StreamMapper::default().map(chunk("S", 6, "\u{4e2d}x\u{1f980}", true, false)));
    let live = live_of(&env);
    assert_eq!(live.offset, 6);
    assert_eq!(live.text, "\u{4e2d}x\u{1f980}");
    // The last chunk may say nothing.
    let empty = only(StreamMapper::default().map(chunk("S", 8, "", true, true)));
    assert_eq!(live_of(&empty).text, "");
}

#[test]
fn a_live_chunk_ends_an_artifact_that_was_held_back() {
    let mut mapper = StreamMapper::default();
    // A plain chunked artifact is held until the next event shows nothing more follows.
    assert!(
        mapper
            .map(artifact_update(
                art("a-1", Some("log"), vec![Part::text("x")]),
                None,
                Some(false)
            ))
            .is_empty()
    );
    let out = ok(mapper.map(chunk("S", 0, "Fib", false, false)));
    assert_eq!(out.len(), 2, "{out:?}");
    assert_eq!(out[0].key, IdemKey::Task("a2a:task-1:artifact:a-1".into()));
    assert!(matches!(out[0].update, Some(AgentUpdate::Artifact { .. })));
    assert!(out[1].live.is_some());
}

#[test]
fn an_entry_that_does_not_validate_is_the_plain_artifact_chunk_it_was() {
    let entry_of = |entry: Value| {
        let mut event = chunk("S", 0, "Fib", false, false);
        if let StreamResponse::ArtifactUpdate(u) = &mut event {
            u.artifact.metadata = Some(HashMap::from([(TEXT_STREAM_EXTENSION.to_owned(), entry)]));
        }
        event
    };
    let with_id = |id: &str| {
        let mut event = chunk("S", 0, "Fib", false, false);
        if let StreamResponse::ArtifactUpdate(u) = &mut event {
            u.artifact.artifact_id = id.to_owned();
        }
        event
    };
    let with_parts = |parts: Vec<Part>| {
        let mut event = chunk("S", 0, "Fib", false, false);
        if let StreamResponse::ArtifactUpdate(u) = &mut event {
            u.artifact.parts = parts;
        }
        event
    };
    let broken = [
        ("no offset", entry_of(json!({}))),
        ("a negative offset", entry_of(json!({"offset": -1}))),
        ("a fractional offset", entry_of(json!({"offset": 1.5}))),
        ("a negative whole offset", entry_of(json!({"offset": -2.0}))),
        (
            "an offset too large to be exact",
            entry_of(json!({"offset": 1.0e19})),
        ),
        ("a text offset", entry_of(json!({"offset": "0"}))),
        ("an entry that is not an object", entry_of(json!(7))),
        ("an empty stream id", with_id("")),
        ("a stream id over 128 bytes", with_id(&"s".repeat(129))),
        ("a control character in the id", with_id("a\nb")),
        ("no part", with_parts(vec![])),
        (
            "two parts",
            with_parts(vec![Part::text("a"), Part::text("b")]),
        ),
        ("a data part", with_parts(vec![Part::data(json!({"a": 1}))])),
        (
            "a url part",
            with_parts(vec![Part::url("https://example.com/x")]),
        ),
    ];
    for (what, event) in broken {
        let mut mapper = StreamMapper::default();
        // Held back like any artifact chunk, then emitted once by the event that follows.
        assert!(
            mapper.map(event).is_empty(),
            "{what}: a chunk was made of it"
        );
        let out = ok(mapper.map(status_update(TaskState::Working, None)));
        assert!(
            matches!(out[0].update, Some(AgentUpdate::Artifact { .. })) && out[0].live.is_none(),
            "{what}: {out:?}"
        );
    }
    // The stream id of exactly 128 bytes passes.
    let env = only(StreamMapper::default().map(with_id(&"s".repeat(128))));
    assert_eq!(live_of(&env).message_id.len(), 128);
}

#[test]
fn only_the_exact_uri_is_a_chunk() {
    for near in [
        "https://agents.vymalo.com/a2a/extensions/text-stream/v2",
        "https://agents.vymalo.com/a2a/extensions/text-stream/v1/",
        "https://agents.vymalo.com/a2a/extensions/steps/v1",
    ] {
        let mut event = chunk("S", 0, "Fib", false, false);
        if let StreamResponse::ArtifactUpdate(u) = &mut event {
            u.artifact.metadata = Some(HashMap::from([(near.to_owned(), json!({"offset": 0}))]));
        }
        assert!(StreamMapper::default().map(event).is_empty(), "{near}");
    }
}

#[test]
fn a_task_never_shows_a_chunk_as_an_artifact() {
    let kept = match chunk("S", 0, "Fib", false, true) {
        StreamResponse::ArtifactUpdate(u) => u.artifact,
        other => panic!("{other:?}"),
    };
    let plain = art("a-1", Some("log"), vec![Part::text("x")]);
    let snap = snapshot(&task(TaskState::Working, vec![kept, plain], None)).unwrap();
    let artifacts: Vec<&IdemKey> = snap
        .envelopes
        .iter()
        .filter(|e| matches!(e.update, Some(AgentUpdate::Artifact { .. })))
        .map(|e| &e.key)
        .collect();
    assert_eq!(
        artifacts,
        [&IdemKey::Task("a2a:task-1:artifact:a-1".into())]
    );
}

#[test]
fn a_marked_working_status_is_the_message_then_a_status_without_words() {
    let m = marked("sm-1", json!("S"), "Let me look at the repository.");
    let envs = ok(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    assert_eq!(envs.len(), 2, "{envs:?}");
    assert_eq!(envs[0].key, IdemKey::Task("a2a:msg:S".into()));
    assert_eq!(envs[0].task_state, None);
    assert_eq!(
        envs[0].update,
        Some(AgentUpdate::Message {
            message_id: "S".into(),
            text: "Let me look at the repository.".into(),
            is_final: true,
            purpose: Some(MessagePurpose::Working)
        })
    );
    assert_eq!(
        envs[1].key,
        IdemKey::Task("a2a:task-1:status-msg:sm-1".into())
    );
    assert_eq!(
        envs[1].update,
        Some(AgentUpdate::Status {
            network_tier: None,
            state: AgentTaskState::Working,
            detail: None,
            tier: None,
        }),
        "its words are the message"
    );
    assert!(envs.iter().all(|e| e.live.is_none()));
}

#[test]
fn a_marked_status_that_ends_the_turn_keeps_its_words() {
    for (state, want) in [
        (TaskState::Completed, AgentTaskState::Completed),
        (TaskState::InputRequired, AgentTaskState::InputRequired),
        (TaskState::AuthRequired, AgentTaskState::AuthRequired),
    ] {
        let m = marked("sm-2", json!("S"), "Fibonacci in Rust.");
        let envs = ok(StreamMapper::default().map(status_update(state, Some(m))));
        assert_eq!(envs.len(), 2);
        assert!(matches!(
            &envs[0].update,
            Some(AgentUpdate::Message { message_id, purpose, .. })
                if message_id == "S" && *purpose == Some(MessagePurpose::Answer)
        ));
        assert_eq!(
            envs[1].update,
            Some(AgentUpdate::Status {
                network_tier: None,
                state: want,
                detail: Some("Fibonacci in Rust.".into()),
                tier: None,
            }),
            "the interrupt and the verifier's summary read it"
        );
    }
}

#[test]
fn stated_words_are_marked_by_the_status_they_came_on() {
    let purpose = |state| {
        let m = marked("sm-4", json!("S"), "Some words.");
        let envs = ok(StreamMapper::default().map(status_update(state, Some(m))));
        match &envs[0].update {
            Some(AgentUpdate::Message { purpose, .. }) => *purpose,
            other => panic!("not a message: {other:?}"),
        }
    };
    // a `working` status: said while the agent goes on; a status that ends the turn: the answer
    assert_eq!(purpose(TaskState::Working), Some(MessagePurpose::Working));
    assert_eq!(purpose(TaskState::Completed), Some(MessagePurpose::Answer));
    assert_eq!(
        purpose(TaskState::InputRequired),
        Some(MessagePurpose::Answer)
    );
    assert_eq!(
        purpose(TaskState::AuthRequired),
        Some(MessagePurpose::Answer)
    );
    // the words of a failure are its error, not an answer; nothing is said about them
    assert_eq!(purpose(TaskState::Failed), None);
    assert_eq!(purpose(TaskState::Canceled), None);
    assert_eq!(purpose(TaskState::Rejected), None);
}

#[test]
fn a_plain_message_is_not_marked_whatever_the_task_is_doing() {
    // an agent `Message` has no status to read a purpose from, and one that carries the
    // stream marker in its metadata is still only a message
    let mut m = StreamMapper::default();
    let mut message = msg("m-10", Role::Agent, "hello");
    message.task_id = Some(T.into());
    message.context_id = Some(C.into());
    message.metadata = Some(HashMap::from([(
        TEXT_STREAM_EXTENSION.to_owned(),
        json!({"streamId": "S"}),
    )]));
    let env = only(m.map(StreamResponse::Message(message)));
    assert!(matches!(
        env.update,
        Some(AgentUpdate::Message { purpose: None, .. })
    ));
}

#[test]
fn a_marker_that_does_not_validate_is_a_plain_status() {
    let long = "s".repeat(129);
    let cases = [
        ("no id", json!(null)),
        ("an empty id", json!("")),
        ("an id that is a number", json!(7)),
        ("an id over 128 bytes", json!(long)),
        ("a control character", json!("a\tb")),
    ];
    for (what, stream) in cases {
        let m = marked("sm-3", stream, "Fibonacci");
        let envs = ok(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
        assert_eq!(envs.len(), 1, "{what}: {envs:?}");
        assert_eq!(
            envs[0].update,
            Some(AgentUpdate::Status {
                network_tier: None,
                state: AgentTaskState::Working,
                detail: Some("Fibonacci".into()),
                tier: None,
            }),
            "{what}"
        );
    }
    // No text to state, and a marker on another URI.
    let blank = marked("sm-3", json!("S"), "   ");
    let envs = ok(StreamMapper::default().map(status_update(TaskState::Working, Some(blank))));
    assert_eq!(envs.len(), 1);
    let mut near = marked("sm-3", json!("S"), "Fib");
    near.metadata = Some(HashMap::from([(
        "https://agents.vymalo.com/a2a/extensions/text-stream/v2".to_owned(),
        json!({"streamId": "S"}),
    )]));
    let envs = ok(StreamMapper::default().map(status_update(TaskState::Working, Some(near))));
    assert_eq!(envs.len(), 1);
}

#[test]
fn a_step_is_a_step_and_its_text_is_a_label_not_a_stream() {
    let mut m = step_message("sm-1", step_entry());
    m.metadata
        .as_mut()
        .unwrap()
        .insert(TEXT_STREAM_EXTENSION.to_owned(), json!({"streamId": "S"}));
    let envs = ok(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    assert_eq!(envs.len(), 1, "{envs:?}");
    assert!(matches!(envs[0].update, Some(AgentUpdate::Step(_))));
}

#[test]
fn a_poll_and_the_stream_say_the_whole_text_under_the_same_keys() {
    let m = marked("sm-2", json!("S"), "Fibonacci in Rust.");
    let live: Vec<AgentEnvelope> =
        ok(StreamMapper::default().map(status_update(TaskState::Completed, Some(m.clone()))));
    let snap = snapshot(&task(TaskState::Completed, vec![], Some(m))).unwrap();
    let tail = &snap.envelopes[snap.envelopes.len() - 2..];
    for (a, b) in live.iter().zip(tail) {
        assert_eq!(a.key, b.key);
        assert_eq!(a.update, b.update);
    }
    assert_eq!(live[0].key, IdemKey::Task("a2a:msg:S".into()));
}

#[test]
fn the_same_stream_stated_twice_is_one_key() {
    let a = marked("sm-1", json!("S"), "Fibonacci in Rust.");
    let b = marked("sm-2", json!("S"), "Fibonacci in Rust.");
    let first = ok(StreamMapper::default().map(status_update(TaskState::Working, Some(a))));
    let second = ok(StreamMapper::default().map(status_update(TaskState::Completed, Some(b))));
    assert_eq!(first[0].key, second[0].key, "the dispatcher stores it once");
}
