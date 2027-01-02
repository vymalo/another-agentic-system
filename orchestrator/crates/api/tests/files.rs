//! A person's files over HTTP (ADR 0128, amended; contract `docs/api/files.md`): upload, read and
//! delete, each in the orchestrator and not in a client.
//!
//! What this file pins:
//!
//! - no identity, no route: every call is `401` and nothing is kept;
//! - the size is checked **before anything is put**: 10 MiB passes, one byte more is refused as `too_large` (a 400: a procedure keeps no 413), and the
//!   counting store below is how that is a count and not a hope;
//! - the type is read from the bytes, never taken from the client;
//! - the answer names the file by id and holds no URL;
//! - a file is read by the account that put it, and by no other: another person gets the same
//!   `404` for a file that never was;
//! - a thread of another person is `404` for an upload and a delete, and a thread the orchestrator
//!   does not know (a device's) is accepted.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, AgentEntry, App, AppConfig, FileLimits, NewThread, Policy, RoleGrant,
};
use orch_core::{AgentId, AgentTarget, ThreadId, UserId};
use orch_ports::memory::{MemoryAuth, MemoryPersonFiles, MemoryStore, MemoryWakeup, SeqIds};
use orch_ports::{
    AgentEndpoint, FixedRegistry, NoArtifacts, NoModel, PortSet, Principal, Role, SystemClock,
};
use serde_json::Value;
use tokio::task::JoinHandle;

const ALICE: &str = "alice@example.com";
const BOB: &str = "bob@example.com";
const MIB: usize = 1024 * 1024;

/// A PNG's magic bytes.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01";

type Stack = PortSet<
    MemoryStore,
    MemoryWakeup,
    orch_ports::memory::ScriptedAgent,
    SystemClock,
    SeqIds,
    NoModel,
    FixedRegistry,
    MemoryAuth,
    NoArtifacts,
    orch_ports::NoUserTools,
    MemoryPersonFiles,
>;

struct Harness {
    base: String,
    client: orch_rpc::testing::Client,
    app: Arc<App<Stack>>,
    files: MemoryPersonFiles,
    server: JoinHandle<()>,
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.server.abort();
    }
}

struct Resp {
    status: u16,
    headers: reqwest::header::HeaderMap,
    body: Vec<u8>,
}

impl Resp {
    fn header(&self, name: &str) -> &str {
        self.headers
            .get(name)
            .unwrap_or_else(|| panic!("no {name} header in {:?}", self.headers))
            .to_str()
            .unwrap()
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|e| panic!("not JSON ({e}): {}", String::from_utf8_lossy(&self.body)))
    }

    fn code(&self) -> String {
        assert_eq!(self.header("content-type"), "application/problem+json");
        self.json()["code"].as_str().unwrap_or_default().to_owned()
    }
}

fn principal(email: &str, roles: &[&str]) -> Principal {
    Principal {
        subject: None,
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new(email))
    }
}

impl Harness {
    async fn start(max_file_bytes: u64) -> Self {
        let directory = AgentDirectory::new(vec![AgentEntry {
            endpoint: AgentEndpoint::a2a(
                AgentId::new("plain"),
                "https://plain.example.com/.well-known/agent-card.json",
                None,
            ),
            name: "plain".to_owned(),
        }]);
        let auth = MemoryAuth::new();
        auth.allow("alice", principal(ALICE, &["user"]));
        auth.allow("bob", principal(BOB, &["user"]));
        let files = MemoryPersonFiles::new();
        let app = Arc::new(
            App::new(
                PortSet {
                    artifacts: NoArtifacts,
                    store: MemoryStore::new(),
                    wakeup: MemoryWakeup::new(),
                    agents: orch_ports::memory::ScriptedAgent::new(),
                    clock: SystemClock,
                    ids: SeqIds::default(),
                    model: NoModel,
                    auth,
                    registry: directory.fixed_registry(),
                    user_tools: orch_ports::NoUserTools::off(),
                    files: files.clone(),
                },
                directory,
                AppConfig {
                    stream_poll: Duration::from_millis(100),
                    files: FileLimits {
                        max_file_bytes,
                        ..FileLimits::default()
                    },
                    policy: Policy::new(
                        BTreeMap::from([(Role::new("user"), RoleGrant::user())]),
                        Some(Role::new("user")),
                    )
                    .unwrap(),
                    ..AppConfig::default()
                },
            )
            .unwrap(),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let router =
            orch_api::router_with_surfaces(Arc::clone(&app), ApiConfig::default(), Vec::new());
        let server = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        Harness {
            base: format!("http://{addr}"),
            client: orch_rpc::testing::Client::without_redirects(),
            app,
            files,
            server,
        }
    }

    async fn thread(&self, owner: &str) -> ThreadId {
        self.app
            .create_thread(
                &UserId::new(owner),
                NewThread {
                    title: None,
                    target: AgentTarget {
                        agent_id: AgentId::new("plain"),
                        release: None,
                    },
                    text: "hi".to_owned(),
                },
            )
            .await
            .unwrap()
            .id
    }

    async fn send(&self, req: orch_rpc::testing::RequestBuilder, token: Option<&str>) -> Resp {
        let req = match token {
            Some(token) => req.bearer_auth(token),
            None => req,
        };
        let resp = req.send().await.unwrap();
        Resp {
            status: resp.status().as_u16(),
            headers: resp.headers().clone(),
            body: resp.bytes().await.unwrap().to_vec(),
        }
    }

    async fn upload(
        &self,
        thread: ThreadId,
        token: Option<&str>,
        content_type: Option<&str>,
        disposition: Option<&str>,
        bytes: Vec<u8>,
    ) -> Resp {
        let mut req = self
            .client
            .post(format!("{}/api/files/{thread}", self.base))
            .body(bytes);
        if let Some(kind) = content_type {
            req = req.header(reqwest::header::CONTENT_TYPE, kind);
        }
        if let Some(value) = disposition {
            req = req.header(reqwest::header::CONTENT_DISPOSITION, value);
        }
        self.send(req, token).await
    }

    async fn get(&self, path: &str, token: Option<&str>) -> Resp {
        self.send(self.client.get(format!("{}{path}", self.base)), token)
            .await
    }

    async fn delete(&self, path: &str, token: Option<&str>) -> Resp {
        self.send(self.client.delete(format!("{}{path}", self.base)), token)
            .await
    }
}

/// A thread id nobody holds: a device's own.
fn device_thread() -> ThreadId {
    ThreadId(uuid::Uuid::from_u128(0xd1d1))
}

#[tokio::test]
async fn an_upload_is_kept_and_read_back_by_id_with_no_url() {
    let h = Harness::start(10 * MIB as u64).await;
    let thread = h.thread(ALICE).await;
    let kept = h
        .upload(
            thread,
            Some("alice"),
            Some("image/png"),
            Some("attachment; filename=\"dot.png\""),
            PNG.to_vec(),
        )
        .await;
    assert_eq!(kept.status, 200, "{}", String::from_utf8_lossy(&kept.body));
    assert!(
        kept.headers.get("location").is_none(),
        "no URL is handed out"
    );
    let body = kept.json();
    let sha = body["sha256"].as_str().unwrap().to_owned();
    assert_eq!(body["fileId"], format!("file-{thread}-{sha}"));
    assert_eq!(body["size"], PNG.len());
    assert_eq!(body["mediaType"], "image/png");
    assert_eq!(body["filename"], "dot.png");
    assert!(body.get("url").is_none());

    let read = h
        .get(&format!("/api/files/{thread}/{sha}"), Some("alice"))
        .await;
    assert_eq!(read.status, 200);
    assert_eq!(read.body, PNG);
    assert_eq!(read.header("content-type"), "image/png");
    assert!(
        read.header("content-disposition")
            .starts_with("attachment; filename=\"dot.png\"")
    );
    assert_eq!(read.header("cache-control"), "private, no-store");
    assert_eq!(h.files.len(), 1);
}

#[tokio::test]
async fn the_same_bytes_are_one_file() {
    let h = Harness::start(10 * MIB as u64).await;
    let thread = h.thread(ALICE).await;
    let a = h
        .upload(thread, Some("alice"), None, None, b"same".to_vec())
        .await;
    let b = h
        .upload(thread, Some("alice"), None, None, b"same".to_vec())
        .await;
    assert_eq!((a.status, b.status), (200, 200));
    assert_eq!(a.json()["fileId"], b.json()["fileId"]);
    assert_eq!(h.files.len(), 1);
}

#[tokio::test]
async fn the_type_is_read_from_the_bytes_and_not_trusted() {
    let h = Harness::start(10 * MIB as u64).await;
    let thread = h.thread(ALICE).await;
    let page = h
        .upload(
            thread,
            Some("alice"),
            Some("application/pdf"),
            None,
            b"<html>x</html>".to_vec(),
        )
        .await;
    assert_eq!(page.json()["mediaType"], "text/plain");
    let fake = h
        .upload(
            thread,
            Some("alice"),
            Some("image/png"),
            None,
            b"\0\x01 not png".to_vec(),
        )
        .await;
    assert_eq!(fake.json()["mediaType"], "application/octet-stream");
    let pdf = h
        .upload(thread, Some("alice"), None, None, b"%PDF-1.4 x".to_vec())
        .await;
    assert_eq!(pdf.json()["mediaType"], "application/pdf");
}

#[tokio::test]
async fn the_limit_holds_before_anything_is_put() {
    let h = Harness::start(10 * MIB as u64).await;
    let thread = h.thread(ALICE).await;
    let ten = vec![b'a'; 10 * MIB];
    let ok = h.upload(thread, Some("alice"), None, None, ten).await;
    assert_eq!(ok.status, 200, "{}", String::from_utf8_lossy(&ok.body));
    assert_eq!(h.files.len(), 1);
    let over = vec![b'b'; 10 * MIB + 1];
    let refused = h.upload(thread, Some("alice"), None, None, over).await;
    assert_eq!(refused.status, 400);
    assert_eq!(refused.code(), "too_large");
    assert_eq!(h.files.len(), 1, "a body over the limit was put");
    let empty = h
        .upload(thread, Some("alice"), None, None, Vec::new())
        .await;
    assert_eq!((empty.status, empty.code().as_str()), (400, "empty_body"));
    let bad_type = h
        .upload(thread, Some("alice"), Some("nonsense"), None, b"x".to_vec())
        .await;
    assert_eq!(
        (bad_type.status, bad_type.code().as_str()),
        (400, "bad_media_type")
    );
}

#[tokio::test]
async fn nothing_is_done_without_an_identity() {
    let h = Harness::start(10 * MIB as u64).await;
    let thread = h.thread(ALICE).await;
    let up = h.upload(thread, None, None, None, b"x".to_vec()).await;
    assert_eq!(up.status, 401);
    let sha = "0".repeat(64);
    assert_eq!(
        h.get(&format!("/api/files/{thread}/{sha}"), None)
            .await
            .status,
        401
    );
    assert_eq!(
        h.delete(&format!("/api/files/{thread}/{sha}"), None)
            .await
            .status,
        401
    );
    assert_eq!(
        h.delete(&format!("/api/files/{thread}"), None).await.status,
        401
    );
    let bad = h
        .upload(thread, Some("nobody"), None, None, b"x".to_vec())
        .await;
    assert_eq!(bad.status, 401);
    assert!(h.files.is_empty());
}

#[tokio::test]
async fn another_person_gets_not_found_for_a_thread_and_for_a_file() {
    let h = Harness::start(10 * MIB as u64).await;
    let thread = h.thread(ALICE).await;
    let refused = h
        .upload(thread, Some("bob"), None, None, b"not mine".to_vec())
        .await;
    assert_eq!(refused.status, 404);
    assert!(h.files.is_empty(), "a refused upload put something");

    let kept = h
        .upload(thread, Some("alice"), None, None, b"mine".to_vec())
        .await;
    let sha = kept.json()["sha256"].as_str().unwrap().to_owned();
    let path = format!("/api/files/{thread}/{sha}");
    assert_eq!(h.get(&path, Some("alice")).await.status, 200);
    let other = h.get(&path, Some("bob")).await;
    assert_eq!(other.status, 404);
    assert_ne!(other.body, b"mine");
    assert_eq!(h.delete(&path, Some("bob")).await.status, 404);
    assert_eq!(
        h.delete(&format!("/api/files/{thread}"), Some("bob"))
            .await
            .status,
        404
    );
    assert_eq!(h.files.len(), 1, "bob removed alice's file");

    // an id that is not a thread, and a hash that is not one
    assert_eq!(
        h.get(&format!("/api/files/nope/{sha}"), Some("alice"))
            .await
            .status,
        400
    );
    assert_eq!(
        h.get(&format!("/api/files/{thread}/ABC"), Some("alice"))
            .await
            .status,
        400
    );
}

#[tokio::test]
async fn a_device_thread_is_accepted_and_its_files_are_the_callers_alone() {
    let h = Harness::start(10 * MIB as u64).await;
    let up = h
        .upload(
            device_thread(),
            Some("bob"),
            None,
            None,
            b"on a phone".to_vec(),
        )
        .await;
    assert_eq!(up.status, 200);
    let sha = up.json()["sha256"].as_str().unwrap().to_owned();
    let path = format!("/api/files/{}/{sha}", device_thread());
    assert_eq!(h.get(&path, Some("bob")).await.status, 200);
    assert_eq!(h.get(&path, Some("alice")).await.status, 404);
}

#[tokio::test]
async fn delete_removes_one_file_or_every_file_of_the_thread_and_is_idempotent() {
    let h = Harness::start(10 * MIB as u64).await;
    let thread = h.thread(ALICE).await;
    let other = h.thread(ALICE).await;
    let one = h
        .upload(thread, Some("alice"), None, None, b"one".to_vec())
        .await;
    h.upload(thread, Some("alice"), None, None, b"two".to_vec())
        .await;
    h.upload(other, Some("alice"), None, None, b"three".to_vec())
        .await;
    let sha = one.json()["sha256"].as_str().unwrap().to_owned();
    let path = format!("/api/files/{thread}/{sha}");

    assert_eq!(h.delete(&path, Some("alice")).await.status, 200);
    assert_eq!(h.delete(&path, Some("alice")).await.status, 200);
    assert_eq!(h.get(&path, Some("alice")).await.status, 404);
    assert_eq!(h.files.len(), 2);
    assert_eq!(
        h.delete(&format!("/api/files/{thread}"), Some("alice"))
            .await
            .status,
        200
    );
    assert_eq!(
        h.delete(&format!("/api/files/{thread}"), Some("alice"))
            .await
            .status,
        200
    );
    assert_eq!(h.files.len(), 1, "the other thread's file stays");
}

#[tokio::test]
async fn a_deployment_with_no_store_says_so() {
    // the harness's store is in memory; a deployment with none is the application's refusal, tested
    // there. Here: the lowered ceiling holds and never rises.
    let h = Harness::start(4).await;
    let thread = h.thread(ALICE).await;
    assert_eq!(
        h.upload(thread, Some("alice"), None, None, b"12345".to_vec())
            .await
            .status,
        400
    );
    assert_eq!(
        h.upload(thread, Some("alice"), None, None, b"1234".to_vec())
            .await
            .status,
        200
    );
}

/// The routes of all files: list, replace, remove, each for the caller alone.
#[tokio::test]
async fn all_files_are_listed_replaced_and_removed_by_their_person_alone() {
    let h = Harness::start(MIB as u64).await;
    let (one, two) = (device_thread(), ThreadId(uuid::Uuid::from_u128(0xd2d2)));
    let named = |name| match name {
        "v1.txt" => Some("attachment; filename=\"v1.txt\""),
        _ => Some("attachment; filename=\"v2.txt\""),
    };
    let hash = |answer: Resp| answer.json()["sha256"].as_str().unwrap().to_owned();
    for thread in [one, two] {
        h.upload(
            thread,
            Some("alice"),
            None,
            named("v1.txt"),
            b"one".to_vec(),
        )
        .await;
    }
    let old = hash(
        h.upload(one, Some("alice"), None, named("v1.txt"), b"one".to_vec())
            .await,
    );
    let new = hash(
        h.upload(one, Some("alice"), None, named("v2.txt"), b"two".to_vec())
            .await,
    );
    let me = format!("{}/api/me/files", h.base);
    let call = |method: reqwest::Method, url: String, who: &'static str| {
        h.client.request(method, url).bearer_auth(who)
    };

    let page: Value = call(
        reqwest::Method::GET,
        format!("{me}?limit=1&query=V"),
        "alice",
    )
    .send()
    .await
    .unwrap()
    .json()
    .await
    .unwrap();
    assert_eq!(
        (&page["total"], page["files"].as_array().unwrap().len()),
        (&2.into(), 1)
    );
    assert!(page["nextCursor"].is_string());
    let nobody = h.client.get(&me).send().await.unwrap();
    assert_eq!(nobody.status(), 401);
    let bobs: Value = call(reqwest::Method::GET, me.clone(), "bob")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(bobs["total"], 0);

    let body = serde_json::json!({"threadId": one.to_string(), "sha256": new});
    let replace = |who| call(reqwest::Method::POST, format!("{me}/{old}/replace"), who).json(&body);
    assert_eq!(replace("bob").send().await.unwrap().status(), 404);
    let file: Value = replace("alice").send().await.unwrap().json().await.unwrap();
    assert_eq!(
        (&file["sha256"], &file["chatCount"]),
        (&new.clone().into(), &2.into())
    );

    let gone = call(reqwest::Method::DELETE, format!("{me}/{new}"), "alice")
        .send()
        .await
        .unwrap();
    assert!(gone.status().is_success());
    assert!(h.files.is_empty());
}

/// The contract page the routes are built from, and its row in the index.
#[test]
fn the_contract_page_exists_and_is_indexed() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../docs/api");
    let mut page = std::fs::read_to_string(format!("{root}/files.md"))
        .expect("docs/api/files.md is the contract of these routes");
    // The page is a short index. Its parts, the pages of `docs/api/files/`, hold the rest of the contract.
    for part in std::fs::read_dir(format!("{root}/files")).unwrap() {
        page.push_str(&std::fs::read_to_string(part.unwrap().path()).unwrap());
    }
    for member in [
        "uploadFile",
        "joinFile",
        "readFile",
        "deleteFile",
        "deleteThreadFiles",
        "listMyFiles",
        "deleteMyFile",
        "replaceMyFile",
        "10 MiB",
        "too_large",
        "fileId",
    ] {
        assert!(
            page.contains(member),
            "the contract says nothing of {member}"
        );
    }
    let index = std::fs::read_to_string(format!("{root}/contracts-person.md")).unwrap();
    assert!(
        index.contains("](files.md)"),
        "the contract page is not in the docs/api index"
    );
}
