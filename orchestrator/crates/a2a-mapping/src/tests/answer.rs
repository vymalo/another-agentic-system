use super::a2ui::ok;
use super::*;

// ---- an agent that answers through artifacts (kagent, ADR 0031 amendment 2026-10-07) -----------

/// What kagent v0.10.3's Go runtime streams for one turn
/// (`go/adk/pkg/a2a/executor.go` `Execute`, read 2026-10-07): the submitted task, a `working`
/// status without words, one `working` status per model event whose agent message carries the
/// text (a streamed delta marked `adk_partial`, then the whole text), the last non-partial
/// event's text as ONE unnamed artifact (`NewArtifactEvent`: a fresh id, no name, no append)
/// with `lastChunk: true`, and `completed` with no message. Nothing says `text-stream/v1`.
fn kagent_turn(answer: &str) -> Vec<StreamResponse> {
    let partial = |id: &str, text: &str| {
        let mut m = msg(id, Role::Agent, text);
        m.metadata = Some(HashMap::from([("adk_partial".to_owned(), json!(true))]));
        status_update(TaskState::Working, Some(m))
    };
    vec![
        StreamResponse::Task(task(TaskState::Submitted, vec![], None)),
        status_update(
            TaskState::Submitted,
            Some(msg("u-1", Role::User, "Say hello")),
        ),
        status_update(TaskState::Working, None),
        partial("p-1", "kagent says "),
        partial("p-2", "hello"),
        status_update(TaskState::Working, Some(msg("w-1", Role::Agent, answer))),
        artifact_update(
            art("art-1", None, vec![Part::text(answer)]),
            None,
            Some(true),
        ),
        status_update(TaskState::Completed, None),
    ]
}

fn all(mapper: &mut StreamMapper, items: Vec<StreamResponse>) -> Vec<AgentEnvelope> {
    items.into_iter().flat_map(|i| ok(mapper.map(i))).collect()
}

fn answers(envs: &[AgentEnvelope]) -> Vec<&AgentEnvelope> {
    envs.iter()
        .filter(|e| matches!(e.update, Some(AgentUpdate::Message { .. })))
        .collect()
}

fn artifacts_of(envs: &[AgentEnvelope]) -> usize {
    envs.iter()
        .filter(|e| matches!(e.update, Some(AgentUpdate::Artifact { .. })))
        .count()
}

#[test]
fn kagents_unnamed_text_artifact_is_the_answer_said_once_before_the_completion() {
    let envs = all(
        &mut StreamMapper::default(),
        kagent_turn("kagent says hello"),
    );
    let said = answers(&envs);
    assert_eq!(said.len(), 1, "{envs:?}");
    assert_eq!(
        said[0].update,
        Some(AgentUpdate::Message {
            message_id: "task-1:artifact:art-1".into(),
            text: "kagent says hello".into(),
            is_final: true,
            purpose: Some(MessagePurpose::Answer),
        })
    );
    assert_eq!(
        said[0].key,
        IdemKey::Task("a2a:msg:task-1:artifact:art-1".into())
    );
    assert_eq!(said[0].task_state, None);
    assert_eq!(
        artifacts_of(&envs),
        0,
        "the text is the answer, not also an artifact"
    );
    // the answer comes first and the completion last
    let last = envs.last().unwrap();
    assert_eq!(last.task_state, Some(AgentTaskState::Completed));
    assert_eq!(envs[envs.len() - 2].update, said[0].update, "{envs:?}");
    // the working statuses are what they were: status words, never the answer
    let working_words: Vec<_> = envs
        .iter()
        .filter_map(|e| match &e.update {
            Some(AgentUpdate::Status {
                state: AgentTaskState::Working,
                detail: Some(d),
                tier: None,
                network_tier: None,
            }) => Some(d.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        working_words,
        vec!["kagent says ", "hello", "kagent says hello"]
    );
}

#[test]
fn a_text_artifact_sent_in_appended_chunks_is_one_answer_with_the_chunks_joined_as_written() {
    let mut m = StreamMapper::default();
    let mut envs = all(
        &mut m,
        vec![
            status_update(TaskState::Working, None),
            artifact_update(art("a", None, vec![Part::text("kagent says ")]), None, None),
            artifact_update(art("a", None, vec![Part::text("hel")]), Some(true), None),
            artifact_update(
                art("a", None, vec![Part::text("lo")]),
                Some(true),
                Some(true),
            ),
        ],
    );
    assert!(answers(&envs).is_empty(), "held until the turn ends");
    envs.extend(ok(m.map(status_update(TaskState::Completed, None))));
    let said = answers(&envs);
    assert_eq!(said.len(), 1, "{envs:?}");
    assert!(matches!(
        &said[0].update,
        Some(AgentUpdate::Message { text, .. }) if text == "kagent says hello"
    ));
    assert_eq!(artifacts_of(&envs), 0);
}

#[test]
fn two_unnamed_text_artifacts_are_one_answer_in_order() {
    let mut m = StreamMapper::default();
    let envs = all(
        &mut m,
        vec![
            artifact_update(art("a", None, vec![Part::text("one")]), None, Some(true)),
            artifact_update(art("b", None, vec![Part::text("two")]), None, Some(true)),
            status_update(TaskState::Completed, None),
        ],
    );
    let said = answers(&envs);
    assert_eq!(said.len(), 1, "{envs:?}");
    assert!(matches!(
        &said[0].update,
        Some(AgentUpdate::Message { message_id, text, .. })
            if text == "one\n\ntwo" && message_id == "task-1:artifact:a"
    ));
}

#[test]
fn a_stream_that_said_something_keeps_its_artifacts_as_artifacts() {
    // an agent that states messages (adam's text-stream, a plain A2A message) has its answer
    let mut m = StreamMapper::default();
    let mut said = msg("m-1", Role::Agent, "Here you go.");
    said.task_id = Some(T.into());
    let envs = all(
        &mut m,
        vec![
            StreamResponse::Message(said),
            artifact_update(art("a", None, vec![Part::text("notes")]), None, Some(true)),
            status_update(TaskState::Completed, None),
        ],
    );
    assert_eq!(answers(&envs).len(), 1, "only the message: {envs:?}");
    assert_eq!(artifacts_of(&envs), 1, "{envs:?}");
    let at = |f: &dyn Fn(&AgentEnvelope) -> bool| envs.iter().position(f).unwrap();
    assert!(
        at(&|e| matches!(e.update, Some(AgentUpdate::Artifact { .. })))
            < at(&|e| e.task_state == Some(AgentTaskState::Completed)),
        "the artifact is still before the completion"
    );
}

#[test]
fn a_completion_with_words_keeps_the_artifact_as_an_artifact() {
    let mut m = StreamMapper::default();
    let envs = all(
        &mut m,
        vec![
            artifact_update(art("a", None, vec![Part::text("notes")]), None, Some(true)),
            status_update(
                TaskState::Completed,
                Some(msg("s-1", Role::Agent, "All done.")),
            ),
        ],
    );
    assert!(
        answers(&envs).is_empty(),
        "the status words are the answer: {envs:?}"
    );
    assert_eq!(artifacts_of(&envs), 1);
}

#[test]
fn a_named_artifact_is_a_deliverable_and_never_the_answer() {
    let mut m = StreamMapper::default();
    let envs = all(
        &mut m,
        vec![
            artifact_update(
                art(
                    "a",
                    Some("pull_request"),
                    vec![Part::text("https://x/pull/1")],
                ),
                None,
                Some(true),
            ),
            status_update(TaskState::Completed, None),
        ],
    );
    assert!(answers(&envs).is_empty(), "{envs:?}");
    assert_eq!(artifacts_of(&envs), 1);
}

#[test]
fn data_files_and_links_are_never_the_answer_even_unnamed() {
    for part in [
        Part::data(json!({"passed": true})),
        Part::raw(b"bytes".to_vec()),
        Part::url("https://x/y"),
    ] {
        let mut m = StreamMapper::default();
        let envs = all(
            &mut m,
            vec![
                artifact_update(
                    art("a", None, vec![Part::text("see this"), part]),
                    None,
                    Some(true),
                ),
                status_update(TaskState::Completed, None),
            ],
        );
        assert!(answers(&envs).is_empty(), "{envs:?}");
    }
}

#[test]
fn a_turn_that_does_not_complete_gives_its_unnamed_text_back_as_an_artifact() {
    for state in [
        TaskState::Failed,
        TaskState::Canceled,
        TaskState::InputRequired,
        TaskState::Rejected,
    ] {
        let mut m = StreamMapper::default();
        let envs = all(
            &mut m,
            vec![
                artifact_update(
                    art("a", None, vec![Part::text("partial")]),
                    None,
                    Some(true),
                ),
                status_update(state.clone(), None),
            ],
        );
        assert!(answers(&envs).is_empty(), "{state:?}: {envs:?}");
        assert_eq!(artifacts_of(&envs), 1, "{state:?}");
        assert!(
            matches!(envs[0].update, Some(AgentUpdate::Artifact { .. })),
            "the artifact comes before the status that ends the turn"
        );
    }
}

#[test]
fn a_stream_that_ends_with_the_answer_held_says_nothing_and_the_poll_has_it() {
    let mut m = StreamMapper::default();
    let envs = all(
        &mut m,
        vec![
            status_update(TaskState::Working, None),
            artifact_update(
                art("art-1", None, vec![Part::text("hello")]),
                None,
                Some(true),
            ),
        ],
    );
    assert!(
        answers(&envs).is_empty() && artifacts_of(&envs) == 0,
        "{envs:?}"
    );
    // the poll: the same key as the stream would have said
    let snap = snapshot(&task(
        TaskState::Completed,
        vec![art("art-1", None, vec![Part::text("hello")])],
        None,
    ))
    .unwrap();
    let said = answers(&snap.envelopes);
    assert_eq!(said.len(), 1);
    assert_eq!(
        said[0].key,
        IdemKey::Task("a2a:msg:task-1:artifact:art-1".into())
    );
    assert_eq!(artifacts_of(&snap.envelopes), 0);
}

#[test]
fn a_poll_and_the_stream_say_the_same_answer_under_one_key() {
    let live = all(
        &mut StreamMapper::default(),
        kagent_turn("kagent says hello"),
    );
    let snap = snapshot(&task(
        TaskState::Completed,
        vec![art("art-1", None, vec![Part::text("kagent says hello")])],
        None,
    ))
    .unwrap();
    let (a, b) = (answers(&live), answers(&snap.envelopes));
    assert_eq!((a.len(), b.len()), (1, 1));
    assert_eq!((&a[0].key, &a[0].update), (&b[0].key, &b[0].update));
}

#[test]
fn a_poll_of_a_task_that_is_not_complete_or_that_has_words_keeps_the_artifact() {
    for (state, words) in [
        (TaskState::Working, None),
        (TaskState::Failed, None),
        (TaskState::Completed, Some(msg("s", Role::Agent, "Done."))),
    ] {
        let snap = snapshot(&task(
            state.clone(),
            vec![art("a", None, vec![Part::text("t")])],
            words,
        ))
        .unwrap();
        assert!(answers(&snap.envelopes).is_empty(), "{state:?}");
        assert_eq!(artifacts_of(&snap.envelopes), 1, "{state:?}");
    }
}

#[test]
fn a_blank_unnamed_text_artifact_is_not_an_answer() {
    let envs = all(
        &mut StreamMapper::default(),
        vec![
            artifact_update(art("a", None, vec![Part::text("  \n")]), None, Some(true)),
            status_update(TaskState::Completed, None),
        ],
    );
    assert!(answers(&envs).is_empty(), "{envs:?}");
}
