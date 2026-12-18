//! The two artifacts the steps view reads (`docs/api/steps-v1/...`): `files_changed`, the files a run
//! changed, and `sources`, what an answer cites. Each is read strictly and cut to bounds; an artifact that cannot be
//! used is not `Malformed` (the gate has no opinion on either): it is an ordinary file.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::*;
use serde_json::json;

fn recognise(name: &str, value: serde_json::Value) -> Recognised {
    recognise_artifact(name, None, Some(&value.to_string()))
}

#[test]
fn the_files_a_run_changed_are_read_with_their_counts() {
    let read = recognise(
        "files_changed",
        json!({"files": [
            {"path": "src/main.rs", "status": "modified", "added": 12, "removed": 3},
            {"path": "docs/new.md", "status": "added", "added": 40},
            {"path": "old.txt", "status": "deleted"},
            {"path": "b.rs", "status": "renamed", "from": "a.rs"},
            {"path": "plain.txt"}
        ]}),
    );
    let Recognised::FilesChanged(changed) = read else {
        panic!("{read:?}");
    };
    assert_eq!(changed.more, 0);
    let got: Vec<_> = changed
        .files
        .iter()
        .map(|f| {
            (
                f.path.as_str(),
                f.status.map(FileStatus::as_str),
                f.added,
                f.removed,
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            ("src/main.rs", Some("modified"), Some(12), Some(3)),
            ("docs/new.md", Some("added"), Some(40), None),
            ("old.txt", Some("deleted"), None, None),
            ("b.rs", Some("renamed"), None, None),
            ("plain.txt", None, None, None),
        ]
    );
    assert_eq!(changed.files[3].from.as_deref(), Some("a.rs"));
}

#[test]
fn an_entry_that_cannot_be_used_is_left_out_and_the_rest_stand() {
    let long = "x".repeat(MAX_CHANGED_PATH_BYTES + 1);
    let read = recognise(
        "files_changed",
        json!({"files": [
            {"path": ""},
            {"path": "a\u{0}b"},
            {"path": "line\nbreak"},
            {"path": long},
            {"nopath": true},
            "src/lib.rs",
            {"path": "ok.rs", "status": "exploded", "added": -1, "removed": "many"},
        ]}),
    );
    let Recognised::FilesChanged(changed) = read else {
        panic!("{read:?}");
    };
    // the bad status and the bad counts are dropped, the path stays
    assert_eq!(changed.files.len(), 1);
    assert_eq!(changed.files[0].path, "ok.rs");
    assert_eq!(
        (
            changed.files[0].status,
            changed.files[0].added,
            changed.files[0].removed
        ),
        (None, None, None)
    );
}

#[test]
fn a_long_list_is_cut_and_says_how_many_it_left_out() {
    let files: Vec<_> = (0..MAX_CHANGED_FILES + 5)
        .map(|n| json!({"path": format!("f{n}.rs")}))
        .collect();
    let read = recognise("files_changed", json!({"files": files}));
    let Recognised::FilesChanged(changed) = read else {
        panic!("{read:?}");
    };
    assert_eq!(changed.files.len(), MAX_CHANGED_FILES);
    assert_eq!(changed.more, 5);
    // an agent that counted them says so, and it counts for the cut too
    let read = recognise(
        "files_changed",
        json!({"files": [{"path": "a"}], "more": 9}),
    );
    let Recognised::FilesChanged(changed) = read else {
        panic!("{read:?}");
    };
    assert_eq!(changed.more, 9);
}

#[test]
fn a_list_that_is_not_one_is_an_ordinary_file() {
    for value in [
        json!({}),
        json!({"files": "src/lib.rs"}),
        json!({"files": []}),
        json!([1]),
    ] {
        assert_eq!(
            recognise("files_changed", value.clone()),
            Recognised::Other,
            "{value}"
        );
    }
    assert_eq!(
        recognise_artifact("files_changed", None, None),
        Recognised::Other
    );
    assert_eq!(
        recognise_artifact("files_changed", None, Some("not json")),
        Recognised::Other
    );
    // the name is the whole name: another is not read
    assert_eq!(
        recognise("Files changed", json!({"files": [{"path": "a"}]})),
        Recognised::Other
    );
}

#[test]
fn the_sources_of_an_answer_are_read_with_the_message_they_cite_for() {
    let read = recognise(
        "sources",
        json!({"messageId": "msg-7", "sources": [
            {"url": "https://example.com/a", "title": "  A page ", "snippet": "the words"},
            {"url": "https://example.org/b"}
        ]}),
    );
    let Recognised::Sources(sources) = read else {
        panic!("{read:?}");
    };
    assert_eq!(sources.message_id, "msg-7");
    assert_eq!(sources.sources.len(), 2);
    assert_eq!(sources.sources[0].url, "https://example.com/a");
    assert_eq!(sources.sources[0].title.as_deref(), Some("A page"));
    assert_eq!(sources.sources[0].snippet.as_deref(), Some("the words"));
    assert_eq!(sources.sources[1].title, None);
}

#[test]
fn a_source_is_a_plain_https_link_and_the_list_is_bounded() {
    let many: Vec<_> = (0..MAX_SOURCES + 3)
        .map(|n| json!({"url": format!("https://example.com/{n}")}))
        .collect();
    let mut entries = vec![
        json!({"url": "http://example.com/plain"}),
        json!({"url": "https://user@example.com/"}),
        json!({"url": "https://example.com/a b"}),
        json!({"url": "javascript:alert(1)"}),
        json!({"title": "no link"}),
        json!({"url": "https://example.com/ok", "title": "t".repeat(MAX_SOURCE_TITLE_BYTES + 50),
               "snippet": "s".repeat(MAX_SOURCE_SNIPPET_BYTES + 50)}),
    ];
    entries.extend(many);
    let Recognised::Sources(read) =
        recognise("sources", json!({"messageId": "m", "sources": entries}))
    else {
        panic!("sources");
    };
    assert_eq!(read.sources.len(), MAX_SOURCES);
    assert_eq!(read.sources[0].url, "https://example.com/ok");
    assert_eq!(
        read.sources[0].title.as_ref().unwrap().len(),
        MAX_SOURCE_TITLE_BYTES
    );
    assert_eq!(
        read.sources[0].snippet.as_ref().unwrap().len(),
        MAX_SOURCE_SNIPPET_BYTES
    );
}

#[test]
fn sources_with_no_message_or_no_usable_source_are_an_ordinary_file() {
    for value in [
        json!({"sources": [{"url": "https://example.com/a"}]}),
        json!({"messageId": "", "sources": [{"url": "https://example.com/a"}]}),
        json!({"messageId": "m".repeat(MAX_SOURCE_MESSAGE_ID_BYTES + 1), "sources": [{"url": "https://example.com/a"}]}),
        json!({"messageId": "m", "sources": [{"url": "ftp://example.com/a"}]}),
        json!({"messageId": "m", "sources": []}),
        json!({"messageId": "m", "sources": "https://example.com"}),
    ] {
        assert_eq!(
            recognise("sources", value.clone()),
            Recognised::Other,
            "{value}"
        );
    }
}
