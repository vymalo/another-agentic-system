#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Tests of the mapping, by extension in `tests/`.

use std::collections::HashMap;

use a2a::{
    Message, Part, Role, StreamResponse, Task, TaskArtifactUpdateEvent, TaskState, TaskStatus,
};
use orch_core::{
    A2UI_MEDIA_TYPE, ACCESS_TIER_EXTENSION, AccessTier, AgentTaskState, AgentUpdate, LiveChunk,
    LiveEnd, MAX_REASONING_BYTES, MessagePurpose, STEPS_EXTENSION, StepKind, StepOutput,
    StepReport, StepState, TEXT_STREAM_EXTENSION, TRUSTED_COMPONENTS_EXTENSION, UPLOADS_EXTENSION,
    USAGE_EXTENSION, UsageUpdate,
};
use orch_ports::{AgentEnvelope, AgentError, IdemKey};
use serde_json::Value;

use crate::RELEASE_CHANNELS_URI;
use crate::artifacts::{snapshot, task_envelopes};
use crate::common::{Metadata, state_of};
use crate::mapper::StreamMapper;
use crate::parts::claims_a2ui;
use crate::sessions::sessions_news;
use crate::status::whole_doubles;
use crate::usage::{usage_totals, wants_task_read, wants_usage_totals};

mod a2ui;
mod answer;
mod busy;
mod reasoning;
mod safety_stop;
mod sessions;
mod steps;
mod text_stream;
mod tier;
mod usage;

use a2a::{Artifact, TaskStatusUpdateEvent};
use serde_json::json;

const T: &str = "task-1";
const C: &str = "ctx-1";

fn msg(id: &str, role: Role, text: &str) -> Message {
    let mut m = Message::new(role, vec![Part::text(text)]);
    m.message_id = id.to_owned();
    m
}

fn status(state: TaskState, message: Option<Message>) -> TaskStatus {
    TaskStatus {
        state,
        message,
        timestamp: None,
    }
}

fn status_update(state: TaskState, message: Option<Message>) -> StreamResponse {
    StreamResponse::StatusUpdate(TaskStatusUpdateEvent {
        task_id: T.into(),
        context_id: C.into(),
        status: status(state, message),
        metadata: None,
    })
}

fn art(id: &str, name: Option<&str>, parts: Vec<Part>) -> Artifact {
    Artifact {
        artifact_id: id.into(),
        name: name.map(str::to_owned),
        description: None,
        parts,
        metadata: None,
        extensions: None,
    }
}

fn artifact_update(a: Artifact, append: Option<bool>, last: Option<bool>) -> StreamResponse {
    StreamResponse::ArtifactUpdate(TaskArtifactUpdateEvent {
        task_id: T.into(),
        context_id: C.into(),
        artifact: a,
        append,
        last_chunk: last,
        metadata: None,
    })
}

fn task(state: TaskState, artifacts: Vec<Artifact>, message: Option<Message>) -> Task {
    Task {
        id: T.into(),
        context_id: C.into(),
        status: status(state, message),
        artifacts: Some(artifacts),
        history: Some(vec![msg("h1", Role::Agent, "history is not replayed")]),
        metadata: None,
    }
}

/// A part that names an upload (`uploads/v1`): an empty `data` part with the id in its
/// metadata and a type.
fn upload_part(id: &str) -> Part {
    let mut part = Part::data(json!({})).with_media_type("application/pdf");
    part.metadata = Some(HashMap::from([(
        UPLOADS_EXTENSION.to_owned(),
        json!({ "uploadId": id }),
    )]));
    part
}

fn only(mut v: Vec<Result<AgentEnvelope, AgentError>>) -> AgentEnvelope {
    assert_eq!(v.len(), 1, "{v:?}");
    v.remove(0).unwrap()
}

#[test]
fn status_without_message_uses_a_turn_scoped_key() {
    let env = only(StreamMapper::default().map(status_update(TaskState::Working, None)));
    assert_eq!(env.task_id, T);
    assert_eq!(env.context_id, C);
    assert_eq!(env.task_state, Some(AgentTaskState::Working));
    assert_eq!(env.key, IdemKey::Turn("task-1:status:working".into()));
    assert_eq!(
        env.update,
        Some(AgentUpdate::Status {
            network_tier: None,
            state: AgentTaskState::Working,
            detail: None,
            tier: None,
        })
    );
}

#[test]
fn status_with_message_uses_a_task_scoped_key_and_carries_the_text() {
    let m = msg("m-7", Role::Agent, "Which branch?");
    let env = only(StreamMapper::default().map(status_update(TaskState::InputRequired, Some(m))));
    assert_eq!(env.key, IdemKey::Task("a2a:task-1:status-msg:m-7".into()));
    assert_eq!(env.task_state, Some(AgentTaskState::InputRequired));
    assert_eq!(
        env.update,
        Some(AgentUpdate::Status {
            network_tier: None,
            state: AgentTaskState::InputRequired,
            detail: Some("Which branch?".into()),
            tier: None,
        })
    );
}

#[test]
fn every_state_maps() {
    let expect = [
        (TaskState::Submitted, AgentTaskState::Submitted),
        (TaskState::Working, AgentTaskState::Working),
        (TaskState::Completed, AgentTaskState::Completed),
        (TaskState::Failed, AgentTaskState::Failed),
        (TaskState::Canceled, AgentTaskState::Canceled),
        (TaskState::InputRequired, AgentTaskState::InputRequired),
        (TaskState::Rejected, AgentTaskState::Rejected),
        (TaskState::AuthRequired, AgentTaskState::AuthRequired),
    ];
    for (a2a_state, want) in expect {
        let env = only(StreamMapper::default().map(status_update(a2a_state, None)));
        assert_eq!(env.task_state, Some(want));
    }
    assert_eq!(state_of(&TaskState::Unspecified), None);
}

#[test]
fn submitted_and_unspecified_only_carry_the_task_id() {
    let env = only(StreamMapper::default().map(status_update(TaskState::Submitted, None)));
    assert_eq!(env.update, None);
    assert_eq!(env.task_id, T);
    assert_eq!(env.task_state, Some(AgentTaskState::Submitted));
    let env = only(StreamMapper::default().map(status_update(TaskState::Unspecified, None)));
    assert_eq!(env.update, None);
    assert_eq!(env.task_state, None);
}

#[test]
fn whole_artifact_maps_name_uri_text_and_key() {
    let a = art(
        "a-1",
        Some("result"),
        vec![
            Part::text("done"),
            Part::url("https://github.com/acme/demo/pull/1"),
        ],
    );
    let env = only(StreamMapper::default().map(artifact_update(a, None, Some(true))));
    assert_eq!(env.key, IdemKey::Task("a2a:task-1:artifact:a-1".into()));
    assert_eq!(env.task_state, None);
    assert_eq!(
        env.update,
        Some(AgentUpdate::Artifact {
            name: "result".into(),
            mime_type: None,
            uri: Some("https://github.com/acme/demo/pull/1".into()),
            text: Some("done".into()),
        })
    );
}

#[test]
fn an_artifact_not_marked_last_is_held_until_the_next_event() {
    let mut m = StreamMapper::default();
    let a = art("a-1", Some("result"), vec![Part::text("x")]);
    assert!(m.map(artifact_update(a, None, None)).is_empty());
    let out = m.map(status_update(TaskState::Completed, None));
    assert_eq!(out.len(), 2, "the artifact comes out before the status");
    let envs: Vec<_> = out.into_iter().map(Result::unwrap).collect();
    assert!(matches!(envs[0].update, Some(AgentUpdate::Artifact { .. })));
    assert_eq!(envs[1].task_state, Some(AgentTaskState::Completed));
}

#[test]
fn a_stream_that_ends_drops_a_held_back_artifact() {
    // The dispatcher then polls GetTask, whose snapshot has the artifact whole, same key.
    let mut m = StreamMapper::default();
    let a = art("a-1", None, vec![Part::text("partial")]);
    assert!(m.map(artifact_update(a, None, None)).is_empty());
    assert!(m.pending.is_some());
}

#[test]
fn artifact_without_name_falls_back_to_its_id_and_data_becomes_json_text() {
    let a = art("a-2", None, vec![Part::data(json!({"ok": true}))]);
    let env = only(StreamMapper::default().map(artifact_update(a, None, Some(true))));
    assert_eq!(
        env.update,
        Some(AgentUpdate::Artifact {
            name: "a-2".into(),
            mime_type: Some("application/json".into()),
            uri: None,
            text: Some(r#"{"ok":true}"#.into()),
        })
    );
}

/// ADR 0032: a `raw` part is a file, with what the agent said of it, under its own key.
#[test]
fn a_raw_part_is_a_file_and_nothing_else() {
    let a = art(
        "a-file",
        Some("chart"),
        vec![
            Part::raw(vec![1, 2, 3])
                .with_media_type("image/png")
                .with_filename("chart.png"),
        ],
    );
    let env = only(StreamMapper::default().map(artifact_update(a, None, Some(true))));
    assert_eq!(
        env.key,
        IdemKey::Task("a2a:task-1:artifact:a-file:file:0".into())
    );
    assert_eq!(
        env.update,
        Some(AgentUpdate::File {
            name: "chart".into(),
            media_type: Some("image/png".into()),
            filename: Some("chart.png".into()),
            bytes: vec![1, 2, 3],
        })
    );
}

#[test]
fn a_file_without_a_name_or_types_falls_back_and_blank_text_is_none() {
    let mut part = Part::raw(vec![9]).with_filename("  ");
    part.media_type = Some(String::new());
    let env = only(StreamMapper::default().map(artifact_update(
        art("a-bare", None, vec![part]),
        None,
        Some(true),
    )));
    assert_eq!(
        env.update,
        Some(AgentUpdate::File {
            name: "a-bare".into(),
            media_type: None,
            filename: None,
            bytes: vec![9],
        })
    );
}

/// An artifact of text and two files: the text is the artifact, each file is its own update
/// under the key of its position, so a replay and a poll collapse into the same keys.
#[test]
fn text_and_files_in_one_artifact_are_one_artifact_and_one_update_per_file() {
    let parts = vec![
        Part::text("see the files"),
        Part::raw(vec![1]).with_filename("a.txt"),
        Part::raw(vec![2]).with_filename("b.txt"),
    ];
    let live = StreamMapper::default()
        .map(artifact_update(
            art("a-mix", Some("report"), parts.clone()),
            None,
            Some(true),
        ))
        .into_iter()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    let polled = snapshot(&task(
        TaskState::Completed,
        vec![art("a-mix", Some("report"), parts)],
        None,
    ))
    .unwrap()
    .envelopes;
    let keys = |v: &[AgentEnvelope]| v.iter().map(|e| e.key.clone()).collect::<Vec<_>>();
    assert_eq!(
        keys(&live),
        [
            IdemKey::Task("a2a:task-1:artifact:a-mix".into()),
            IdemKey::Task("a2a:task-1:artifact:a-mix:file:1".into()),
            IdemKey::Task("a2a:task-1:artifact:a-mix:file:2".into()),
        ]
    );
    assert_eq!(keys(&live), keys(&polled[..3]));
    assert_eq!(
        live[0].update,
        Some(AgentUpdate::Artifact {
            name: "report".into(),
            mime_type: None,
            uri: None,
            text: Some("see the files".into()),
        })
    );
}

/// A `url` part stays a link here: this crate does no I/O, so fetching one from an allowed
/// host is the adapter's.
#[test]
fn a_url_part_stays_a_link() {
    let a = art(
        "a-url",
        Some("report"),
        vec![Part::url("https://files.example.com/r.pdf").with_media_type("application/pdf")],
    );
    let env = only(StreamMapper::default().map(artifact_update(a, None, Some(true))));
    assert_eq!(
        env.update,
        Some(AgentUpdate::Artifact {
            name: "report".into(),
            mime_type: Some("application/pdf".into()),
            uri: Some("https://files.example.com/r.pdf".into()),
            text: None,
        })
    );
}

/// A raw part that claims to be A2UI is refused as A2UI, never taken for a file.
#[test]
fn a_raw_part_that_claims_a2ui_is_refused_not_kept() {
    let a = art(
        "a-ui",
        Some("ui"),
        vec![Part::raw(vec![1]).with_media_type(A2UI_MEDIA_TYPE)],
    );
    let env = only(StreamMapper::default().map(artifact_update(a, None, Some(true))));
    assert!(matches!(env.update, Some(AgentUpdate::UiRejected { .. })));
}

/// ADR 0058: a `data` part whose metadata names an upload is a file the agent put in the bucket,
/// with what it said of itself, under its own key. The `data` is ignored.
#[test]
fn a_data_part_that_names_an_upload_is_a_file_the_agent_put_in_the_bucket() {
    let a = art(
        "a-up",
        Some("report"),
        vec![upload_part("6c86c6aac5fb24bc.payload.mac").with_filename("report.pdf")],
    );
    let env = only(StreamMapper::default().map(artifact_update(a, None, Some(true))));
    assert_eq!(
        env.key,
        IdemKey::Task("a2a:task-1:artifact:a-up:upload:0".into())
    );
    assert_eq!(
        env.update,
        Some(AgentUpdate::FileUploaded {
            name: "report".into(),
            media_type: Some("application/pdf".into()),
            filename: Some("report.pdf".into()),
            upload_id: "6c86c6aac5fb24bc.payload.mac".into(),
        })
    );
}

/// Text, a raw file, an upload and a link in one artifact: the text and the link are the
/// artifact, each file and each upload an update of its own under the key of its position, and
/// a stream and a poll agree.
#[test]
fn text_a_file_an_upload_and_a_link_in_one_artifact_keep_their_positions() {
    let parts = vec![
        Part::text("see the files"),
        Part::raw(vec![1]).with_filename("a.txt"),
        upload_part("kid.one.mac"),
        Part::url("https://files.example.com/r.pdf"),
        upload_part("kid.two.mac"),
    ];
    let live = StreamMapper::default()
        .map(artifact_update(
            art("a-mix", Some("report"), parts.clone()),
            None,
            Some(true),
        ))
        .into_iter()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    let polled = snapshot(&task(
        TaskState::Completed,
        vec![art("a-mix", Some("report"), parts)],
        None,
    ))
    .unwrap()
    .envelopes;
    let keys = |v: &[AgentEnvelope]| v.iter().map(|e| e.key.clone()).collect::<Vec<_>>();
    assert_eq!(
        keys(&live),
        [
            IdemKey::Task("a2a:task-1:artifact:a-mix".into()),
            IdemKey::Task("a2a:task-1:artifact:a-mix:file:1".into()),
            IdemKey::Task("a2a:task-1:artifact:a-mix:upload:2".into()),
            IdemKey::Task("a2a:task-1:artifact:a-mix:upload:4".into()),
        ]
    );
    assert_eq!(keys(&live), keys(&polled[..4]));
    let ids: Vec<_> = live
        .iter()
        .filter_map(|e| match &e.update {
            Some(AgentUpdate::FileUploaded { upload_id, .. }) => Some(upload_id.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(ids, ["kid.one.mac", "kid.two.mac"]);
    let Some(AgentUpdate::Artifact { uri, text, .. }) = &live[0].update else {
        panic!("{:?}", live[0].update);
    };
    assert_eq!(uri.as_deref(), Some("https://files.example.com/r.pdf"));
    assert_eq!(text.as_deref(), Some("see the files"));
}

/// Only a `data` part with a usable id names an upload: bytes win, a link stays a link, and an
/// id that is not a string or not usable leaves the part the data it was.
#[test]
fn nothing_else_names_an_upload() {
    let with_id = |part: Part, id: Value| {
        let mut part = part;
        part.metadata = Some(HashMap::from([(
            UPLOADS_EXTENSION.to_owned(),
            json!({ "uploadId": id }),
        )]));
        part
    };
    // bytes are bytes, whatever the metadata says
    let raw = with_id(Part::raw(vec![7]), json!("kid.payload.mac"));
    let env = only(StreamMapper::default().map(artifact_update(
        art("a-raw", None, vec![raw]),
        None,
        Some(true),
    )));
    assert!(matches!(env.update, Some(AgentUpdate::File { .. })));
    // a link stays a link
    let link = with_id(
        Part::url("https://x.example.com/f"),
        json!("kid.payload.mac"),
    );
    let env = only(StreamMapper::default().map(artifact_update(
        art("a-url", None, vec![link]),
        None,
        Some(true),
    )));
    assert!(matches!(
        env.update,
        Some(AgentUpdate::Artifact { uri: Some(_), .. })
    ));
    // an id that is not usable: the part is data, as before
    for bad in [
        json!(""),
        json!(7),
        json!(null),
        json!(["kid.payload.mac"]),
        json!("a".repeat(1025)),
        json!("has\ncontrol"),
    ] {
        let part = with_id(Part::data(json!({})), bad.clone());
        let env = only(StreamMapper::default().map(artifact_update(
            art("a-bad", None, vec![part]),
            None,
            Some(true),
        )));
        assert!(
            matches!(env.update, Some(AgentUpdate::Artifact { .. })),
            "{bad}: {:?}",
            env.update
        );
    }
    // the key of the extension is exact
    let mut part = Part::data(json!({}));
    part.metadata = Some(HashMap::from([(
        "https://agents.vymalo.com/a2a/extensions/uploads/v2".to_owned(),
        json!({ "uploadId": "kid.payload.mac" }),
    )]));
    let env = only(StreamMapper::default().map(artifact_update(
        art("a-v2", None, vec![part]),
        None,
        Some(true),
    )));
    assert!(matches!(env.update, Some(AgentUpdate::Artifact { .. })));
    // a part that claims A2UI is A2UI, whatever else its metadata says
    let ui = with_id(
        Part::data(json!({})).with_media_type(A2UI_MEDIA_TYPE),
        json!("kid.payload.mac"),
    );
    let env = only(StreamMapper::default().map(artifact_update(
        art("a-ui", None, vec![ui]),
        None,
        Some(true),
    )));
    assert!(matches!(
        env.update,
        Some(AgentUpdate::UiRejected { .. } | AgentUpdate::Ui { .. })
    ));
}

#[test]
fn media_type_of_the_first_part_wins() {
    let a = art(
        "a-3",
        Some("patch"),
        vec![Part::text("diff").with_media_type("text/x-diff")],
    );
    let env = only(StreamMapper::default().map(artifact_update(a, None, Some(true))));
    let Some(AgentUpdate::Artifact { mime_type, .. }) = env.update else {
        panic!("not an artifact");
    };
    assert_eq!(mime_type.as_deref(), Some("text/x-diff"));
}

#[test]
fn appended_chunks_are_emitted_once_on_the_last_chunk() {
    let mut m = StreamMapper::default();
    // On the wire the first chunk's `append: false, lastChunk: false` arrive as unset.
    let first = art("a-4", Some("log"), vec![Part::text("one ")]);
    assert!(m.map(artifact_update(first, None, None)).is_empty());
    let mid = art("a-4", None, vec![Part::text("two ")]);
    assert!(m.map(artifact_update(mid, Some(true), None)).is_empty());
    let last = art("a-4", None, vec![Part::text("three")]);
    let env = only(m.map(artifact_update(last, Some(true), Some(true))));
    assert_eq!(env.key, IdemKey::Task("a2a:task-1:artifact:a-4".into()));
    assert_eq!(
        env.update,
        Some(AgentUpdate::Artifact {
            name: "log".into(),
            mime_type: None,
            uri: None,
            text: Some("one \ntwo \nthree".into()),
        })
    );
    assert!(m.pending.is_none(), "nothing is left held back");
}

#[test]
fn another_artifact_ends_the_held_back_one() {
    let mut m = StreamMapper::default();
    let a = art("a-8", Some("first"), vec![Part::text("1")]);
    assert!(m.map(artifact_update(a, None, None)).is_empty());
    let b = art("a-9", Some("second"), vec![Part::text("2")]);
    let out = m.map(artifact_update(b, None, Some(true)));
    let names: Vec<_> = out
        .into_iter()
        .map(|e| match e.unwrap().update {
            Some(AgentUpdate::Artifact { name, .. }) => name,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(names, vec!["first", "second"]);
}

#[test]
fn the_same_artifact_sent_whole_again_replaces_the_held_back_one() {
    let mut m = StreamMapper::default();
    let v1 = art("a-8", Some("n"), vec![Part::text("old")]);
    assert!(m.map(artifact_update(v1, None, None)).is_empty());
    let v2 = art("a-8", Some("n"), vec![Part::text("new")]);
    let env = only(m.map(artifact_update(v2, None, Some(true))));
    let Some(AgentUpdate::Artifact { text, .. }) = env.update else {
        panic!("not an artifact");
    };
    assert_eq!(text.as_deref(), Some("new"));
}

#[test]
fn agent_message_maps_with_a_task_scoped_key_and_learns_the_task() {
    let mut m = StreamMapper::default();
    let mut message = msg("m-9", Role::Agent, "hello");
    message.task_id = Some(T.into());
    message.context_id = Some(C.into());
    let env = only(m.map(StreamResponse::Message(message)));
    assert_eq!(env.task_id, T);
    assert_eq!(env.key, IdemKey::Task("a2a:msg:m-9".into()));
    assert_eq!(
        env.update,
        Some(AgentUpdate::Message {
            message_id: "m-9".into(),
            text: "hello".into(),
            is_final: true,
            purpose: None
        })
    );
}

#[test]
fn message_without_task_uses_the_streams_task_or_is_unsupported() {
    let mut m = StreamMapper::default();
    let bare = msg("m-1", Role::Agent, "hi");
    let out = m.map(StreamResponse::Message(bare.clone()));
    assert!(matches!(out.as_slice(), [Err(AgentError::Unsupported(_))]));

    let _ = m.map(status_update(TaskState::Working, None));
    let env = only(m.map(StreamResponse::Message(bare)));
    assert_eq!(env.task_id, T);
    assert_eq!(env.context_id, C);
}

#[test]
fn user_messages_and_empty_agent_messages_are_ignored() {
    let mut m = StreamMapper::default();
    assert!(
        m.map(StreamResponse::Message(msg("u", Role::User, "x")))
            .is_empty()
    );
    let empty = Message::new(Role::Agent, vec![Part::url("https://x")]);
    assert!(m.map(StreamResponse::Message(empty)).is_empty());
}

#[test]
fn task_snapshot_lists_artifacts_then_the_status_with_stream_keys() {
    let t = task(
        TaskState::Completed,
        vec![art("a-1", Some("r"), vec![Part::text("x")])],
        None,
    );
    let envs = task_envelopes(&t);
    assert_eq!(envs.len(), 2, "history is not replayed");
    assert_eq!(envs[0].key, IdemKey::Task("a2a:task-1:artifact:a-1".into()));
    assert_eq!(envs[1].key, IdemKey::Turn("task-1:status:completed".into()));
    // The same status as a live update has the same key.
    let live = only(StreamMapper::default().map(status_update(TaskState::Completed, None)));
    assert_eq!(live.key, envs[1].key);
}

#[test]
fn snapshot_merges_chunked_artifacts_that_share_an_id() {
    let t = task(
        TaskState::Working,
        vec![
            art("a-6", Some("log"), vec![Part::text("one")]),
            art("a-7", Some("other"), vec![Part::text("z")]),
            art("a-6", None, vec![Part::text("two")]),
        ],
        None,
    );
    let envs = task_envelopes(&t);
    assert_eq!(envs.len(), 3);
    let Some(AgentUpdate::Artifact { text, name, .. }) = &envs[0].update else {
        panic!("not an artifact");
    };
    assert_eq!(name, "log");
    assert_eq!(text.as_deref(), Some("one\ntwo"));
}

#[test]
fn a_task_frame_teaches_the_stream_its_task() {
    let mut m = StreamMapper::default();
    let envs = m.map(StreamResponse::Task(task(
        TaskState::Submitted,
        vec![],
        None,
    )));
    assert_eq!(envs.len(), 1);
    let env = only(m.map(StreamResponse::Message(msg("m", Role::Agent, "yo"))));
    assert_eq!(env.task_id, T);
}

#[test]
fn snapshot_reports_state_revision_and_rejects_unspecified() {
    let mut t = task(
        TaskState::InputRequired,
        vec![],
        Some(msg("q", Role::Agent, "why?")),
    );
    t.metadata = Some(HashMap::from([(
        RELEASE_CHANNELS_URI.to_owned(),
        json!({"requested": "staging", "revision": "coder-r51"}),
    )]));
    let s = snapshot(&t).unwrap();
    assert_eq!(s.state, AgentTaskState::InputRequired);
    assert_eq!(s.revision.as_deref(), Some("coder-r51"));
    assert_eq!(s.task_id, T);
    assert_eq!(
        s.envelopes.last().unwrap().revision.as_deref(),
        Some("coder-r51")
    );

    let bad = task(TaskState::Unspecified, vec![], None);
    assert!(matches!(snapshot(&bad), Err(AgentError::Protocol { .. })));
}

#[test]
fn revision_is_read_from_event_metadata() {
    let mut u = TaskStatusUpdateEvent {
        task_id: T.into(),
        context_id: C.into(),
        status: status(TaskState::Working, None),
        metadata: Some(HashMap::from([(
            RELEASE_CHANNELS_URI.to_owned(),
            json!({"revision": "coder-r47"}),
        )])),
    };
    let env = only(StreamMapper::default().map(StreamResponse::StatusUpdate(u.clone())));
    assert_eq!(env.revision.as_deref(), Some("coder-r47"));
    u.metadata = None;
    let env = only(StreamMapper::default().map(StreamResponse::StatusUpdate(u)));
    assert_eq!(env.revision, None);
}
