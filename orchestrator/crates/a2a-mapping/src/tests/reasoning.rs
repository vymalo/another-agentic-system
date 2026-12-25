use super::a2ui::ok;
use super::text_stream::{chunk, live_of};
use super::*;

// ---- reasoning (ADR 0044) ---------------------------------------------------------------

/// A chunk of the reasoning stream `id`: the entry says `kind: "reasoning"`.
fn thought(id: &str, offset: u64, text: &str, last: bool) -> StreamResponse {
    let mut a = art(id, Some("reasoning"), vec![Part::text(text)]);
    a.extensions = Some(vec![TEXT_STREAM_EXTENSION.to_owned()]);
    a.metadata = Some(HashMap::from([(
        TEXT_STREAM_EXTENSION.to_owned(),
        json!({"offset": offset, "kind": "reasoning"}),
    )]));
    artifact_update(a, Some(offset > 0), Some(last))
}

fn abandoned_thought(id: &str, offset: u64, text: &str) -> StreamResponse {
    let mut event = thought(id, offset, text, true);
    if let StreamResponse::ArtifactUpdate(u) = &mut event {
        u.artifact.metadata = Some(HashMap::from([(
            TEXT_STREAM_EXTENSION.to_owned(),
            json!({"offset": offset, "kind": "reasoning", "abandoned": true}),
        )]));
    }
    event
}

/// What the reasoning an update logs says, if the envelope is one.
fn logged(env: &AgentEnvelope) -> Option<(&str, &str, bool)> {
    match &env.update {
        Some(AgentUpdate::Reasoning {
            message_id,
            text,
            truncated,
        }) => Some((message_id.as_str(), text.as_str(), *truncated)),
        _ => None,
    }
}

#[test]
fn a_reasoning_chunk_is_a_live_piece_of_its_own_kind_and_never_applied() {
    let mut mapper = StreamMapper::default();
    let first = only(mapper.map(thought("R", 0, "The user ", false)));
    assert_eq!(
        live_of(&first),
        &LiveChunk {
            message_id: "R".into(),
            offset: 0,
            text: "The user ".into(),
            end: LiveEnd::Open,
            kind: orch_core::LiveKind::Reasoning,
        }
    );
    assert_eq!(first.update, None);
    assert_eq!(first.key, IdemKey::Turn("task-1:live:R:0".into()));
    // A reply's chunk says it is a reply.
    let reply = only(StreamMapper::default().map(chunk("S", 0, "Hi", false, false)));
    assert_eq!(live_of(&reply).kind, orch_core::LiveKind::Reply);
}

#[test]
fn the_last_chunk_of_a_reasoning_logs_it_whole_once_under_its_own_key() {
    let mut mapper = StreamMapper::default();
    let a = ok(mapper.map(thought("R", 0, "The user wants ", false)));
    assert_eq!(a.len(), 1, "a piece alone logs nothing");
    let b = ok(mapper.map(thought("R", 15, "Fibonacci.", false)));
    assert_eq!(b.len(), 1);
    let end = ok(mapper.map(thought("R", 25, "", true)));
    // the live piece that ends the stream, then the reasoning, whole
    assert_eq!(end.len(), 2, "{end:?}");
    assert_eq!(live_of(&end[0]).end, LiveEnd::Last);
    assert_eq!(
        logged(&end[1]),
        Some(("R", "The user wants Fibonacci.", false))
    );
    assert_eq!(end[1].key, IdemKey::Task("a2a:task-1:reasoning:R".into()));
    assert_eq!(end[1].live, None);
    // The stream is forgotten: a second stream of the same id, from the start, is logged again under the same key
    // (the dispatcher stores it once).
    let again = ok(mapper.map(thought("R", 0, "x", true)));
    assert_eq!(logged(&again[1]), Some(("R", "x", false)));
}

#[test]
fn a_reply_logs_no_reasoning() {
    let mut mapper = StreamMapper::default();
    let envs = ok(mapper.map(chunk("S", 0, "Fib", false, true)));
    assert_eq!(envs.len(), 1);
    assert!(envs.iter().all(|e| logged(e).is_none()));
}

#[test]
fn a_reasoning_whose_beginning_was_not_seen_is_relayed_and_not_logged() {
    // a resubscribe joined it mid-way: the whole is not held
    let mut mapper = StreamMapper::default();
    let envs = ok(mapper.map(thought("R", 9, "wants Fibonacci.", true)));
    assert_eq!(envs.len(), 1);
    assert!(envs[0].live.is_some());
}

#[test]
fn overlap_is_trimmed_and_a_gap_marks_the_text_cut() {
    let mut mapper = StreamMapper::default();
    ok(mapper.map(thought("R", 0, "abcdef", false)));
    // an overlap: "def" again, then "ghi"
    ok(mapper.map(thought("R", 3, "defghi", false)));
    let end = ok(mapper.map(thought("R", 9, "", true)));
    assert_eq!(logged(&end[1]), Some(("R", "abcdefghi", false)));

    // a gap: what is held is the beginning, and it says so
    let mut mapper = StreamMapper::default();
    ok(mapper.map(thought("R", 0, "abc", false)));
    ok(mapper.map(thought("R", 10, "xyz", false)));
    let end = ok(mapper.map(thought("R", 13, "", true)));
    assert_eq!(logged(&end[1]), Some(("R", "abc", true)));
}

#[test]
fn a_reasoning_the_agent_gave_up_is_logged_as_far_as_it_went_and_cut() {
    let mut mapper = StreamMapper::default();
    ok(mapper.map(thought("R", 0, "The user wants", false)));
    let end = ok(mapper.map(abandoned_thought("R", 14, "")));
    assert_eq!(live_of(&end[0]).end, LiveEnd::Abandoned);
    assert_eq!(logged(&end[1]), Some(("R", "The user wants", true)));
}

#[test]
fn a_blank_reasoning_is_not_logged() {
    let mut mapper = StreamMapper::default();
    ok(mapper.map(thought("R", 0, "\n\n", false)));
    let end = ok(mapper.map(thought("R", 2, "", true)));
    assert_eq!(end.len(), 1, "only the live piece: {end:?}");
}

#[test]
fn a_reasoning_is_collected_up_to_the_bound_and_says_it_was_cut() {
    let mut mapper = StreamMapper::default();
    let piece = "é".repeat(1024);
    let mut offset = 0u64;
    // far over the bound (32 KiB): 48 pieces of 2 KiB
    for _ in 0..48 {
        ok(mapper.map(thought("R", offset, &piece, false)));
        offset += piece.len() as u64;
    }
    let end = ok(mapper.map(thought("R", offset, "", true)));
    let (_, text, truncated) = logged(&end[1]).expect("logged");
    assert!(truncated);
    assert_eq!(text.len(), MAX_REASONING_BYTES);
    assert!(text.chars().all(|c| c == 'é'));
}

#[test]
fn a_kind_this_reader_does_not_know_is_neither_a_reply_nor_an_artifact() {
    for kind in [json!("summary"), json!(7), json!({"a": 1})] {
        let mut event = thought("R", 0, "x", false);
        if let StreamResponse::ArtifactUpdate(u) = &mut event {
            u.artifact.metadata = Some(HashMap::from([(
                TEXT_STREAM_EXTENSION.to_owned(),
                json!({"offset": 0, "kind": kind}),
            )]));
        }
        let envs = ok(StreamMapper::default().map(event));
        assert!(envs.is_empty(), "{kind}: {envs:?}");
    }
    // null is no kind: a reply
    let mut event = thought("R", 0, "x", false);
    if let StreamResponse::ArtifactUpdate(u) = &mut event {
        u.artifact.metadata = Some(HashMap::from([(
            TEXT_STREAM_EXTENSION.to_owned(),
            json!({"offset": 0, "kind": null}),
        )]));
    }
    let env = only(StreamMapper::default().map(event));
    assert_eq!(live_of(&env).kind, orch_core::LiveKind::Reply);
}

#[test]
fn a_snapshot_never_holds_a_reasoning_chunk() {
    let mut a = art("R", Some("reasoning"), vec![Part::text("x")]);
    a.metadata = Some(HashMap::from([(
        TEXT_STREAM_EXTENSION.to_owned(),
        json!({"offset": 0, "kind": "reasoning"}),
    )]));
    let snap = snapshot(&task(TaskState::Working, vec![a], None)).unwrap();
    assert!(
        snap.envelopes
            .iter()
            .all(|e| e.update.is_none() || !matches!(e.update, Some(AgentUpdate::Artifact { .. })))
    );
}

#[test]
fn a_drawing_chunk_is_a_live_piece_of_its_own_kind_and_logs_nothing() {
    let mut mapper = StreamMapper::default();
    let mut event = thought("d", 0, "{}\n", true);
    let StreamResponse::ArtifactUpdate(update) = &mut event else {
        panic!("an artifact update");
    };
    let entry = update
        .artifact
        .metadata
        .as_mut()
        .and_then(|m| m.values_mut().next())
        .expect("the entry");
    entry["kind"] = serde_json::json!("a2ui");
    let only = only(mapper.map(event));
    assert_eq!(live_of(&only).kind, orch_core::LiveKind::Surface);
    assert_eq!(live_of(&only).end, LiveEnd::Last);
    assert_eq!(only.update, None);
}
