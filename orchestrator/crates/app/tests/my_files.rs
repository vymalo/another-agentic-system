//! All the files of a person through the application: the pages, the search, and what removing and replacing one reaches.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;

use bytes::Bytes;
use jiff::{SignedDuration, Timestamp};
use orch_app::{App, AppConfig, AppError, MyFilesRequest, NewThread};
use orch_core::{ThreadId, UserId};
use orch_ports::memory::{
    MemoryPersonFiles, MemoryStore, MemoryWakeup, ScriptedAgent, ScriptedModel, SeqIds,
};
use orch_ports::{
    AccountSegment, ArtifactMeta, FileId, FixedRegistry, PersonFileKey, PersonFiles as _, PortSet,
    Principal, Role, SystemClock,
};
use support::*;

type Ports = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    SystemClock,
    SeqIds,
    ScriptedModel,
    FixedRegistry,
    orch_ports::RefuseAll,
    orch_ports::NoArtifacts,
    orch_ports::NoUserTools,
    MemoryPersonFiles,
>;

const ALICE: &str = "alice@example.com";
const BOB: &str = "bob@example.com";

struct Rig {
    app: Arc<App<Ports>>,
    files: MemoryPersonFiles,
}

impl Rig {
    fn new() -> Self {
        let w = World::new();
        let files = MemoryPersonFiles::new();
        let ports = PortSet {
            artifacts: orch_ports::NoArtifacts,
            store: w.store.clone(),
            wakeup: w.wakeup.clone(),
            agents: w.agent.clone(),
            clock: SystemClock,
            ids: w.ids.clone(),
            model: w.model.clone(),
            auth: orch_ports::RefuseAll,
            registry: directory().fixed_registry(),
            user_tools: orch_ports::NoUserTools::off(),
            files: files.clone(),
        };
        let app = Arc::new(App::new(ports, directory(), AppConfig::default()).unwrap());
        Rig { app, files }
    }

    /// A file kept `minutes` ago. Its hash.
    fn keep(&self, who: &str, thread: ThreadId, name: &str, text: &str, minutes: i64) -> String {
        let meta = ArtifactMeta::of("text/plain", Some(name.to_owned()), text.as_bytes());
        let id = FileId::new(thread, meta.sha256);
        let key = PersonFileKey::new(AccountSegment::of(UserId::new(who).as_str()), id);
        let at = Timestamp::now() - SignedDuration::from_mins(minutes);
        let bytes = Bytes::copy_from_slice(text.as_bytes());
        self.files.put_at(&key, bytes, &meta, at).unwrap();
        id.sha256_hex()
    }

    async fn names(&self, who: &str, request: MyFilesRequest) -> (Vec<String>, Option<String>) {
        let page = self.app.my_files(&person(who), &request).await.unwrap();
        let names = page.files.into_iter().map(|file| file.filename.unwrap());
        (names.collect(), page.next)
    }
}

fn person(email: &str) -> Principal {
    Principal {
        subject: None,
        roles: [Role::new("user")].into(),
        ..Principal::of(UserId::new(email))
    }
}

/// The same person, by a key of theirs.
fn api_key(email: &str) -> Principal {
    Principal {
        key_id: Some(orch_ports::ApiKeyId(uuid::Uuid::now_v7())),
        key_scopes: Some(["thread.read", "thread.write"].map(str::to_owned).into()),
        ..person(email)
    }
}

fn device(n: u128) -> ThreadId {
    ThreadId(uuid::Uuid::from_u128(0xd1d1_0000 + n))
}

fn id(thread: ThreadId, sha256: &str) -> FileId {
    format!("file-{thread}-{sha256}").parse().unwrap()
}

#[tokio::test]
async fn the_pages_hold_every_file_once_newest_first_and_no_other_persons() {
    let r = Rig::new();
    for n in 0..5 {
        r.keep(
            ALICE,
            device(n),
            &format!("{n}.txt"),
            &format!("text {n}"),
            n as i64 + 1,
        );
    }
    // the same bytes in another chat are the same file, a part is none, and Bob's are Bob's
    r.keep(ALICE, device(9), "3.txt", "text 3", 30);
    r.keep(ALICE, device(9), orch_app::PART_NAME, "a piece", 2);
    r.keep(BOB, device(0), "bob.txt", "bob", 1);

    let mut seen = Vec::new();
    let mut cursor = None;
    loop {
        let request = MyFilesRequest {
            cursor,
            limit: Some(2),
            ..MyFilesRequest::default()
        };
        let (names, next) = r.names(ALICE, request).await;
        assert!(names.len() <= 2);
        seen.extend(names);
        cursor = next;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(seen, ["0.txt", "1.txt", "2.txt", "3.txt", "4.txt"]);

    let all = r
        .app
        .my_files(&person(ALICE), &MyFilesRequest::default())
        .await
        .unwrap();
    assert_eq!((all.total, all.next, all.truncated), (5, None, false));
    assert_eq!(all.files[3].chat_count, 2);
    assert_eq!(
        all.files[3].chats[0].title, None,
        "a chat of a device has no title here"
    );
}

#[tokio::test]
async fn a_search_reads_the_names_in_any_case_and_has_pages_of_its_own() {
    let r = Rig::new();
    for (n, name) in ["Report May.txt", "photo.txt", "old REPORT.txt"]
        .into_iter()
        .enumerate()
    {
        r.keep(ALICE, device(1), name, name, n as i64 + 1);
    }
    let ask = |cursor| MyFilesRequest {
        query: Some(" report ".to_owned()),
        cursor,
        limit: Some(1),
    };
    let (names, next) = r.names(ALICE, ask(None)).await;
    assert_eq!(names, ["Report May.txt"]);
    let (names, next) = r.names(ALICE, ask(next)).await;
    assert_eq!((names, next), (vec!["old REPORT.txt".to_owned()], None));
    let page = r.app.my_files(&person(ALICE), &ask(None)).await.unwrap();
    assert_eq!(page.total, 2);

    for bad in [
        MyFilesRequest {
            cursor: Some("x".to_owned()),
            ..MyFilesRequest::default()
        },
        MyFilesRequest {
            limit: Some(0),
            ..MyFilesRequest::default()
        },
        MyFilesRequest {
            query: Some("x".repeat(201)),
            ..MyFilesRequest::default()
        },
    ] {
        let refused = r.app.my_files(&person(ALICE), &bad).await;
        assert!(matches!(refused, Err(AppError::Invalid(_))), "{bad:?}");
    }
}

#[tokio::test]
async fn removing_a_file_takes_it_out_of_every_chat_of_that_person_alone() {
    let r = Rig::new();
    let sha256 = r.keep(ALICE, device(1), "a.txt", "same", 1);
    r.keep(ALICE, device(2), "b.txt", "same", 2);
    r.keep(ALICE, device(2), "stays.txt", "other", 3);
    r.keep(BOB, device(1), "a.txt", "same", 1);
    assert_eq!(
        r.app.delete_my_file(&person(ALICE), &sha256).await.unwrap(),
        2
    );
    assert_eq!(
        r.names(ALICE, MyFilesRequest::default()).await.0,
        ["stays.txt"]
    );
    assert_eq!(r.names(BOB, MyFilesRequest::default()).await.0, ["a.txt"]);
    let bad = r.app.delete_my_file(&person(ALICE), "nothing").await;
    assert!(matches!(bad, Err(AppError::Invalid(_))));
}

#[tokio::test]
async fn a_newer_version_takes_the_place_in_every_chat_and_names_the_first_one() {
    let r = Rig::new();
    let alice = person(ALICE);
    let first = r.keep(ALICE, device(1), "v1.txt", "one", 5);
    r.keep(ALICE, device(2), "v1.txt", "one", 6);
    let second = r.keep(ALICE, device(1), "v2.txt", "two", 1);
    let file = r
        .app
        .replace_my_file(&alice, &first, id(device(1), &second))
        .await
        .unwrap();
    assert_eq!(
        (file.sha256.as_str(), file.chat_count),
        (second.as_str(), 2)
    );
    assert_eq!(
        r.names(ALICE, MyFilesRequest::default()).await.0,
        ["v2.txt"]
    );

    let third = r.keep(ALICE, device(2), "v3.txt", "three", 1);
    r.app
        .replace_my_file(&alice, &second, id(device(2), &third))
        .await
        .unwrap();
    // a device sends the newer version again to keep it: it stays the newer version
    r.app
        .store_person_file(&alice, device(1), Some("v3.txt"), None, b"three")
        .await
        .unwrap();
    for thread in [device(1), device(2)] {
        let key = PersonFileKey::new(
            AccountSegment::of(UserId::new(ALICE).as_str()),
            id(thread, &third),
        );
        let meta = r.files.head(&key).await.unwrap().unwrap();
        assert_eq!(meta.replaces_hex().as_deref(), Some(first.as_str()));
    }
}

#[tokio::test]
async fn what_cannot_be_replaced_is_refused_and_nothing_changes() {
    let r = Rig::new();
    let alice = person(ALICE);
    let old = r.keep(ALICE, device(1), "v1.txt", "one", 5);
    let bobs = r.keep(BOB, device(1), "bob.txt", "bob", 5);
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01";
    let picture = r
        .app
        .store_person_file(&alice, device(1), Some("p.png"), None, png)
        .await
        .unwrap();
    let missing = "0".repeat(64);
    let tries = [
        (old.as_str(), id(device(1), &bobs)),
        (bobs.as_str(), id(device(1), &old)),
        (old.as_str(), id(device(1), &missing)),
        (old.as_str(), id(device(1), &old)),
        (old.as_str(), picture.id),
    ];
    let mut said = Vec::new();
    for (sha256, with) in tries {
        said.push(match r.app.replace_my_file(&alice, sha256, with).await {
            Err(AppError::NotFound) => "not found",
            Err(AppError::Invalid(_)) => "invalid",
            Err(AppError::Unprocessable(_)) => "another sort",
            other => panic!("{other:?}"),
        });
    }
    assert_eq!(
        said,
        [
            "not found",
            "not found",
            "not found",
            "invalid",
            "another sort"
        ]
    );
    assert_eq!(
        r.names(ALICE, MyFilesRequest::default()).await.0,
        ["p.png", "v1.txt"]
    );
}

#[tokio::test]
async fn an_api_key_reaches_none_of_it_and_a_chat_has_its_title() {
    let r = Rig::new();
    let alice = person(ALICE);
    let new = NewThread {
        title: Some("Trip".to_owned()),
        target: target("plain"),
        text: "hi".to_owned(),
    };
    let chat = r.app.create_thread(&alice, new).await.unwrap();
    let sha256 = r.keep(ALICE, chat.id, "a.txt", "a", 1);
    let page = r
        .app
        .my_files(&alice, &MyFilesRequest::default())
        .await
        .unwrap();
    assert_eq!(
        page.files[0].chats[0].title.as_deref(),
        Some(chat.title.as_str())
    );

    let key = api_key(ALICE);
    let refused = [
        r.app
            .my_files(&key, &MyFilesRequest::default())
            .await
            .map(|_| ()),
        r.app.delete_my_file(&key, &sha256).await.map(|_| ()),
        r.app
            .replace_my_file(&key, &sha256, id(chat.id, &sha256))
            .await
            .map(|_| ()),
    ];
    for answer in refused {
        assert!(
            matches!(answer, Err(AppError::Forbidden { .. })),
            "{answer:?}"
        );
    }
}
