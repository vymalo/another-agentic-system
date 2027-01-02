//! The contract lock (`schema/*.contracts.lock`, read by the macros in `src/lib.rs`): a client binds the digest of the
//! contract it was built with to every call, and the server answers `415` to a digest it does not hold. A field added
//! to a type reachable from a call changes that call's digest, so without the lock every installed app is refused on
//! that call after the release that adds the field (`docs/contract-lock.md`).
//!
//! What this file holds:
//! - the schema of the working tree is in its lock (red when a field is added; the message says how to record it);
//! - every recorded release's digest is one the compiled server accepts, procedure by procedure;
//! - over the real router, an installed app of an older release is served, and reads the answer in its own shape;
//! - the generator: `ORCH_UPDATE_CONTRACT_LOCK=<date>` records the working tree, and the ignored test
//!   `record_released_contracts` records a past release by its tag. The lock is never edited by hand.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use cratestack_codec_json::compact::{json_from_compact, json_to_compact};
use cratestack_core::compact::{
    COMPACT_CBOR, COMPACT_CBOR_SEQ, COMPACT_JSON, Direction, KeyNode, KeyTables,
};
use cratestack_core::{
    CONTRACT_HEADER, ContractLock, ContractSelector, Schema, client_contract_digest, digest_hex,
};
use orch_core::UserId;
use orch_ports::Principal;
use serde_json::{Value, json};
use tower::ServiceExt;

/// The id of the thread every handler here answers.
const THREAD: &str = "0192b3a4-0000-7000-8000-000000000001";

fn schema_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schema")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn read_lock(name: &str) -> ContractLock {
    let text =
        std::fs::read_to_string(schema_dir().join(format!("{name}.contracts.lock"))).unwrap();
    ContractLock::parse(&text).unwrap()
}

fn read_schema(dir: &Path, name: &str) -> Schema {
    cratestack_parser::parse_schema_file(dir.join(format!("{name}.cstack"))).unwrap()
}

// ------------------------------------------------------------------ the generator

/// Records `schema` (a release's, or the working tree's) as a generation of `lock`, judged against `current`.
///
/// - A contract already recorded (a release that changed no schema) gets its tag added to the note, so the lock says
///   which releases share it.
/// - Generations stay oldest first by date, so a past release recorded later goes where it belongs and a diff of the
///   lock stays small.
/// - A procedure whose recorded contract the current schema broke is **not** kept: the macro would refuse the whole
///   lock at compile time (the framework judges per procedure, but refuses as a whole), so it is left out and
///   returned, and the procedures that are compatible stay. That is `contract prune --op` done at record time; the
///   caller prints what was left out, because those older clients stay refused on that procedure.
fn record(
    lock: &mut ContractLock,
    schema: &Schema,
    current: &Schema,
    date: &str,
    note: &str,
) -> Vec<(String, String)> {
    let client = digest_hex(&client_contract_digest(schema));
    if let Some(known) = lock
        .generations
        .iter_mut()
        .find(|g| g.client_contract == client)
    {
        if !known.note.split(", ").any(|n| n == note) {
            known.note = if known.note.is_empty() {
                note.to_owned()
            } else {
                format!("{}, {note}", known.note)
            };
        }
    } else {
        lock.lock_generation(schema, date, note).unwrap();
        lock.generations
            .sort_by(|a, b| a.locked_at.cmp(&b.locked_at));
    }
    let mut left_out = Vec::new();
    for broken in lock.incompatible(current) {
        for generation in &mut lock.generations {
            if generation.ops.get(&broken.op) == Some(&broken.digest) {
                generation.ops.remove(&broken.op);
                left_out.push((
                    generation.note.clone(),
                    format!("{}: {}", broken.op, broken.reasons.join("; ")),
                ));
            }
        }
    }
    let kept: BTreeSet<String> = lock
        .generations
        .iter()
        .flat_map(|g| g.ops.values().cloned())
        .collect();
    lock.contracts.retain(|digest, _| kept.contains(digest));
    left_out
}

fn write_lock(name: &str, lock: &ContractLock) {
    let text = lock.to_json();
    // what is written must read back, whole: the macro reads exactly this
    ContractLock::parse(&text).unwrap();
    std::fs::write(schema_dir().join(format!("{name}.contracts.lock")), text).unwrap();
}

fn git(args: &[&str]) -> Vec<u8> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo_root())
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

/// `orchestrator/schema` as it was at `rev`, written to a fresh directory with every imported file.
fn schema_at(rev: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "orch-lock-{}-{}",
        std::process::id(),
        rev.replace('/', "_")
    ));
    let listing = String::from_utf8(git(&[
        "ls-tree",
        "-r",
        "--name-only",
        rev,
        "--",
        "orchestrator/schema",
    ]))
    .unwrap();
    assert!(
        !listing.is_empty(),
        "{rev} has no orchestrator/schema: is the tag fetched?"
    );
    for file in listing.lines() {
        let to = dir.join(file.strip_prefix("orchestrator/schema/").unwrap());
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, git(&["show", &format!("{rev}:{file}")])).unwrap();
    }
    dir
}

/// Records past releases by tag (or any revision): `ORCH_RECORD_RELEASE=v0.48.0,v0.49.0`. The date is the revision's
/// own, and a release whose contract is already recorded only adds its name to the note. It reads `git`, so the tag must
/// be fetched; and it is ignored, so a normal run never rewrites the lock.
///
/// `ORCH_RECORD_RELEASE=v0.48.1 cargo test -p orch-rpc --test contract_lock record_released_contracts -- --ignored --nocapture`
#[test]
#[ignore = "rewrites schema/*.contracts.lock: run by hand with ORCH_RECORD_RELEASE=<tag>,<tag>"]
fn record_released_contracts() {
    let revs = std::env::var("ORCH_RECORD_RELEASE").unwrap_or_default();
    assert!(
        !revs.trim().is_empty(),
        "name the releases: ORCH_RECORD_RELEASE=v0.48.0,v0.49.0"
    );
    for name in ["chat", "public"] {
        let current = read_schema(&schema_dir(), name);
        let mut lock = read_lock(name);
        for rev in revs
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|r| !r.is_empty())
        {
            let date = String::from_utf8(git(&[
                "log",
                "-1",
                "--format=%cs",
                &format!("{rev}^{{commit}}"),
            ]))
            .unwrap();
            let dir = schema_at(rev);
            let old = read_schema(&dir, name);
            std::fs::remove_dir_all(&dir).unwrap();
            for (release, why) in record(&mut lock, &old, &current, date.trim(), rev) {
                println!("{name}: {rev} stays refused on {why} (recorded under {release})");
            }
        }
        write_lock(name, &lock);
    }
}

// ------------------------------------------------------------------ the schema is in its lock

fn check(name: &str) {
    let current = read_schema(&schema_dir(), name);
    let mut lock = read_lock(name);
    if !lock.is_locked(&current) {
        let date = std::env::var("ORCH_UPDATE_CONTRACT_LOCK").unwrap_or_default();
        assert!(
            !date.is_empty(),
            "schema/{name}.cstack is not in schema/{name}.contracts.lock: an installed app built with the contract of the last \
             release would be refused (415) on every call this change reaches. If the change is compatible (a field added, say), \
             record it with today's date: ORCH_UPDATE_CONTRACT_LOCK=YYYY-MM-DD cargo test -p orch-rpc --test contract_lock, and commit \
             the lock. If it is not, the macro has refused it at compile time and says which procedure (docs/contract-lock.md)."
        );
        record(
            &mut lock,
            &current,
            &current,
            &date,
            "recorded by tests/contract_lock.rs",
        );
        write_lock(name, &lock);
    }
    // the table the macro builds is the same one: every locked contract of every procedure is compatible
    lock.accepted(&current).unwrap();
}

#[test]
fn the_chat_schema_is_in_its_lock() {
    check("chat");
}

#[test]
fn the_public_schema_is_in_its_lock() {
    check("public");
}

// ------------------------------------------------------------------ every released contract is accepted

/// What a compiled schema accepts, per op, and the size of its key tables.
type Accepted = (&'static [(&'static str, &'static [[u8; 32]])], usize);

fn accepted_by_the_server(table: &[(&str, &[[u8; 32]])], op: &str, hex: &str) -> bool {
    table
        .iter()
        .find(|(key, _)| *key == op)
        .is_some_and(|(_, digests)| digests.iter().any(|d| digest_hex(d) == hex))
}

/// Every procedure of every recorded release is in the table the compiled server accepts, which is what the macro
/// built from the lock. With the `contracts = ...` argument gone, the table holds the current digests only and this
/// names each procedure, by release, that an installed app would be refused on.
#[test]
fn every_released_contract_is_still_accepted() {
    let mut refused = Vec::new();
    let mut checked = 0;
    // the chat schema is served as six modules: a procedure is accepted by the module that holds it
    let chat: [Accepted; 6] = [
        (
            orch_rpc::conversation::ACCEPTED_CONTRACTS,
            orch_rpc::conversation::KEY_TABLES.len(),
        ),
        (
            orch_rpc::collab::ACCEPTED_CONTRACTS,
            orch_rpc::collab::KEY_TABLES.len(),
        ),
        (
            orch_rpc::agents::ACCEPTED_CONTRACTS,
            orch_rpc::agents::KEY_TABLES.len(),
        ),
        (
            orch_rpc::identity::ACCEPTED_CONTRACTS,
            orch_rpc::identity::KEY_TABLES.len(),
        ),
        (
            orch_rpc::projects::ACCEPTED_CONTRACTS,
            orch_rpc::projects::KEY_TABLES.len(),
        ),
        (
            orch_rpc::files::ACCEPTED_CONTRACTS,
            orch_rpc::files::KEY_TABLES.len(),
        ),
    ];
    let public: [Accepted; 1] = [(
        orch_rpc::public::ACCEPTED_CONTRACTS,
        orch_rpc::public::KEY_TABLES.len(),
    )];
    for (name, modules) in [("chat", &chat[..]), ("public", &public[..])] {
        let lock = read_lock(name);
        assert!(
            !lock.generations.is_empty(),
            "the {name} lock records no release"
        );
        // what the lock adds to the binary: the key tables of the older contracts, embedded once per module
        eprintln!(
            "{name}: {} generations, {} contracts, key tables {} bytes",
            lock.generations.len(),
            lock.contracts.len(),
            modules.iter().map(|(_, bytes)| bytes).sum::<usize>()
        );
        let current = read_schema(&schema_dir(), name);
        let current_ops: BTreeSet<String> = cratestack_core::op_contract_digests(&current)
            .into_iter()
            .map(|(op, _)| op)
            .collect();
        for generation in &lock.generations {
            for (op, hex) in &generation.ops {
                if !current_ops.contains(op) {
                    continue; // a procedure that is gone has no row to accept on
                }
                checked += 1;
                if !modules
                    .iter()
                    .any(|(table, _)| accepted_by_the_server(table, op, hex))
                {
                    refused.push(format!(
                        "{name} {} ({}): {}",
                        generation.note,
                        generation.locked_at,
                        op.trim_start_matches("procedure.")
                    ));
                }
            }
        }
    }
    assert!(checked > 0, "no recorded procedure was checked");
    assert!(
        refused.is_empty(),
        "{} procedure(s) of a released contract are refused (415) by this server:\n{}",
        refused.len(),
        refused.join("\n")
    );
}

// ------------------------------------------------------------------ the real router

/// The digests of the six procedures of the contract the installed app was built with (commit 6f1f73ca, between
/// v0.48.1, whose contract it equals, and v0.49.0), taken from that commit's own schema files. Pinned here, not read from
/// the lock, so a lock that lost the generation cannot also lose the test.
const INSTALLED_APP: [(&str, &str); 6] = [
    (
        "listThreads",
        "1562e2abea1c1bce46b827f31301a4db099dc0af415a27d812ec57b0bb470503",
    ),
    (
        "getThread",
        "036d96b9cdab0d932727e7f24ea2ce7fb52031c3093684f749e9ca1e540de565",
    ),
    (
        "patchThread",
        "40d88528fe0e013132e46691ece3de58c61b77c76b26e55ead8eaba6d640590e",
    ),
    (
        "arrangeThread",
        "0e5d46bf44acd0bfbae89be0ba5b134c2f551ead8cce8f1579efefeb4247f1fe",
    ),
    (
        "forkThread",
        "3b8374478a693b40afb0636af07c1884552c92372e7f6960159a7c97f633dbdd",
    ),
    (
        "searchThreads",
        "d4e0f52a0a2635d44a535e8964b873b32d4e52875751421b15430ebb1fc4c5c6",
    ),
];

fn digest(hex: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (byte, pair) in out.iter_mut().zip(hex.as_bytes().chunks(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
    }
    out
}

/// The key tables an installed app was built with, from the contracts the lock stores: the numbering its client
/// reads and writes. Built here, not taken from the server's own `KEY_TABLES`. A contract the lock lacks (a generation
/// removed) leaves its procedure out, so the call is still made and the server's `415` is what fails the test.
fn app_tables(lock: &ContractLock) -> KeyTables {
    let mut tables = KeyTables::default();
    for (_, hex) in INSTALLED_APP {
        if let Some(contract) = lock.contracts.get(hex) {
            tables.add_contract(digest(hex), contract).unwrap();
        }
    }
    tables
}

/// What the handler behind the forwarder saw, in the open `tools` member of a `Thread` that carries the fields added
/// after the installed app: `main` (v0.49.0) and `team` (v0.50.0).
async fn echo(request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let body = to_bytes(body, 1 << 20).await.unwrap();
    axum::Json(thread(&json!({
        "method": parts.method.as_str(),
        "path": parts.uri.path(),
        "body": serde_json::from_slice::<Value>(&body).ok(),
    })))
    .into_response()
}

fn thread(seen: &Value) -> Value {
    json!({
        "id": THREAD, "owner": "ada@example.org", "title": "t", "target": {"agentId": "plain"},
        "state": "queued", "createdAt": "2026-12-05T00:00:00Z", "updatedAt": "2026-12-05T00:00:00Z",
        "lastSeq": 7, "tools": seen,
        "main": true,
        "team": {"lead": "kombi", "members": []},
    })
}

async fn echo_list(request: Request) -> Response {
    let body = to_bytes(echo(request).await.into_body(), 1 << 20)
        .await
        .unwrap();
    axum::Json(json!([serde_json::from_slice::<Value>(&body).unwrap()])).into_response()
}

fn internal() -> Router {
    Router::new()
        .route("/api/threads", get(echo_list))
        .fallback(echo)
}

async fn identity(mut request: Request, next: Next) -> Response {
    request
        .extensions_mut()
        .insert(Principal::of(UserId::new("ada@example.org")));
    next.run(request).await
}

fn router() -> Router {
    orch_rpc::chat_router(internal()).layer(from_fn(identity))
}

/// A call the way the installed app makes it: compact keys, the selector of its own digest of the procedure.
async fn app_call(
    router: &Router,
    procedure: &str,
    selector: &[u8; 32],
    body: Vec<u8>,
) -> (StatusCode, Vec<u8>, Option<String>) {
    let request = Request::builder()
        .method(Method::POST)
        .uri(format!("/rpc/procedure.{procedure}"))
        .header(header::CONTENT_TYPE, COMPACT_JSON)
        .header(header::ACCEPT, COMPACT_JSON)
        .header(
            CONTRACT_HEADER,
            ContractSelector::of(selector).to_header_value(),
        )
        .body(Body::from(body))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let content_type = parts
        .headers
        .get(header::CONTENT_TYPE)
        .and_then(|v: &HeaderValue| v.to_str().ok())
        .map(str::to_owned);
    (
        parts.status,
        to_bytes(body, 1 << 20).await.unwrap().to_vec(),
        content_type,
    )
}

/// The arguments of each of the six calls, as the app names them (before its compact numbering).
fn arguments(procedure: &str) -> Value {
    match procedure {
        "listThreads" => json!({}),
        "getThread" => json!({"threadId": THREAD}),
        "patchThread" => json!({"threadId": THREAD, "body": {"title": "renamed"}}),
        "arrangeThread" => json!({"threadId": THREAD, "body": {"pinned": true}}),
        "forkThread" => json!({"threadId": THREAD, "body": {"after": 1}}),
        "searchThreads" => json!({"body": {"q": "plan"}}),
        other => panic!("{other}"),
    }
}

/// The installed app's six calls are served (the first three with `200`, and the answer is in the app's own shape);
/// without the generation in the lock each of them is the `415` the app got.
#[tokio::test]
async fn an_installed_app_of_an_older_release_is_served_and_reads_the_answer() {
    let router = router();
    let tables = app_tables(&read_lock("chat"));
    for (procedure, hex) in INSTALLED_APP {
        let op = format!("procedure.{procedure}");
        let named = serde_json::to_vec(&arguments(procedure)).unwrap();
        let keys = tables.find_digest(&op, &digest(hex));
        let request = match keys {
            Some(keys) => {
                json_to_compact(&tables, tables.node(keys, Direction::Request), &named).unwrap()
            }
            None => named,
        };
        let (status, body, content_type) =
            app_call(&router, procedure, &digest(hex), request).await;
        let text = String::from_utf8_lossy(&body);
        assert_ne!(
            status,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "{procedure} is refused (415): {text}"
        );
        let keys = keys.unwrap_or_else(|| {
            panic!("the lock does not hold the contract of {procedure} that the installed app has")
        });
        if !matches!(procedure, "listThreads" | "getThread" | "patchThread") {
            continue; // served: their answers are other types, and the internal handler is a stand-in
        }
        assert_eq!(status, StatusCode::OK, "{procedure}: {text}");
        assert_eq!(
            content_type.as_deref(),
            Some(COMPACT_JSON),
            "{procedure} answers in the compact form it asked for"
        );

        // READ: the answer carries `main` and `team`, which the app does not know. Its own table must read it.
        let node = tables.node(keys, Direction::Response);
        let thread_node = match node {
            KeyNode::List(inner) => &**inner,
            other => other,
        };
        let KeyNode::Struct(index) = *thread_node else {
            panic!("{procedure}: a Thread is a struct, not {thread_node:?}")
        };
        let known = tables.types[index as usize].fields.len();
        let wire: Value = serde_json::from_slice(&body).unwrap();
        let wire = wire.as_array().map_or(&wire, |items| &items[0]);
        // on the wire every member is a number of the app's own table: none past it, none by name
        for key in wire.as_object().unwrap().keys() {
            let n: usize = key
                .parse()
                .unwrap_or_else(|_| panic!("{procedure}: member `{key}` is not numbered"));
            assert!(
                n < known,
                "{procedure}: member {n} is past the {known} the app knows"
            );
        }
        let named = json_from_compact(&tables, node, &body).unwrap();
        let named: Value = serde_json::from_slice(&named).unwrap();
        let thread = named.as_array().map_or(&named, |items| &items[0]);
        assert_eq!(thread["id"], THREAD, "{procedure}: {thread}");
        assert_eq!(thread["lastSeq"], 7, "{procedure}: {thread}");
        assert!(
            thread.get("main").is_none() && thread.get("team").is_none(),
            "{procedure}: the app was sent what it does not know: {thread}"
        );

        // WRITE: what the app sent reached the handler under the names of the current contract
        if procedure == "patchThread" {
            let seen = &thread["tools"];
            assert_eq!(seen["path"], format!("/api/threads/{THREAD}"), "{seen}");
            assert_eq!(seen["body"], json!({"title": "renamed"}), "{seen}");
        }
    }
}

/// A digest nobody released is refused, lock or no lock: the lock widens what is accepted to what was shipped, not to
/// anything.
#[tokio::test]
async fn a_made_up_digest_is_still_refused() {
    let router = router();
    let (status, answer, _) = app_call(&router, "listThreads", &[7u8; 32], b"{}".to_vec()).await;
    assert_eq!(
        status,
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "{}",
        String::from_utf8_lossy(&answer)
    );
}

/// Forty rows of a list.
async fn long_list(request: Request) -> Response {
    let body = to_bytes(echo(request).await.into_body(), 1 << 20)
        .await
        .unwrap();
    let row: Value = serde_json::from_slice(&body).unwrap();
    axum::Json(vec![row; 40]).into_response()
}

/// `server.compressChatLists` holds for an app's own call too: compact keys and a sequence, whose length the server does
/// not state.
#[tokio::test]
async fn a_list_in_compact_keys_is_gzipped_when_it_is_on() {
    let calls = orch_rpc::chat_router(Router::new().route("/api/threads", get(long_list)));
    let router = orch_rpc::compress_chat_lists(calls).layer(from_fn(identity));
    let (_, hex) = INSTALLED_APP
        .into_iter()
        .find(|(name, _)| *name == "listThreads")
        .unwrap();
    let ask = |encoding: &'static str| {
        let request = Request::builder()
            .method(Method::POST)
            .uri("/rpc/procedure.listThreads")
            .header(header::CONTENT_TYPE, COMPACT_CBOR)
            .header(header::ACCEPT, COMPACT_CBOR_SEQ)
            .header(header::ACCEPT_ENCODING, encoding)
            .header(
                CONTRACT_HEADER,
                ContractSelector::of(&digest(hex)).to_header_value(),
            )
            .body(Body::from(vec![0xa0]))
            .unwrap();
        let router = router.clone();
        async move {
            let response = router.oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(
                response.headers()[header::CONTENT_TYPE],
                COMPACT_CBOR_SEQ,
                "compact keys"
            );
            let encoding = response.headers().get(header::CONTENT_ENCODING).cloned();
            let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
            (encoding, body)
        }
    };
    let (none, plain) = ask("identity").await;
    assert_eq!(none, None);
    let (gzip, small) = ask("br, gzip").await;
    assert_eq!(gzip.unwrap(), "gzip");
    let mut read = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&small[..]), &mut read).unwrap();
    assert_eq!(read, plain);
}

// ------------------------------------------------------------------ ids and times, for the apps that know them as text

/// The digests of three procedures of the last contract whose ids and times were `String` (2026-12-26), pinned for the
/// same reason as [`INSTALLED_APP`].
const TEXT_IDS: [(&str, &str); 3] = [
    (
        "getThread",
        "59ee2fdef61fdc0ec44fc91e3424791014197d78261ded6822a1c019b7ed91ab",
    ),
    (
        "listThreads",
        "bcb5c7de38768324d16c453c6ab0485933f20b14d2c7871cdb717174a1cf568f",
    ),
    (
        "listThreadChanges",
        "c4c77aff0450730407ec295a44ddf8962d4267d49136e944e0833c464c0e93e9",
    ),
];

/// A thread forked from another one: an id in the answer, and one in a struct inside it.
fn forked() -> Value {
    let mut thread = thread(&json!([]));
    thread["forkedFrom"] = json!({"threadId": THREAD, "seq": 3, "kind": "fork"});
    thread
}

fn with_ids() -> Router {
    let changes = || async {
        axum::Json(json!({
            "changed": [forked()], "removed": [THREAD], "aged": [THREAD], "cursor": "c", "more": false,
            "reset": false,
        }))
    };
    let calls = Router::new()
        .route(
            "/api/threads",
            get(|| async { axum::Json(json!([forked()])) }),
        )
        .route("/api/thread-changes", get(changes))
        .route("/api/me/lessons", get(lessons))
        .route("/api/threads/{id}", get(|| async { axum::Json(forked()) }));
    orch_rpc::chat_router(calls).layer(from_fn(identity))
}

/// The ids in a CBOR value, however deep: how many are the thread's 16 bytes, and how many its text. Every other byte
/// string is a failure.
fn count_ids(value: &ciborium::Value, bytes: &mut usize, text: &mut usize) {
    use ciborium::Value as Cbor;
    match value {
        Cbor::Bytes(id) => {
            assert_eq!(uuid::Uuid::from_slice(id).unwrap().to_string(), THREAD);
            *bytes += 1;
        }
        Cbor::Text(id) if id == THREAD => *text += 1,
        Cbor::Array(items) => items.iter().for_each(|item| count_ids(item, bytes, text)),
        Cbor::Map(fields) => fields
            .iter()
            .for_each(|(_, item)| count_ids(item, bytes, text)),
        _ => {}
    }
}

async fn lessons() -> axum::Json<Value> {
    let at = "2026-12-27T08:00:00Z";
    axum::Json(json!({
        "lessons": [{
            "id": "l1", "tier": "local", "rootCause": "c", "remedy": "r", "rationale": "w",
            "sources": [{"threadId": THREAD, "agent": "a", "at": at}],
            "conversations": 1, "created": at, "updated": at, "canForget": true
        }],
        "unanswered": [],
        "complete": true
    }))
}

/// Calls `procedure` in CBOR as the client whose contract is `selector`, and counts the ids of the answer.
async fn ids_of(
    procedure: &str,
    selector: Option<&[u8; 32]>,
    compact: bool,
    id: ciborium::Value,
) -> (usize, usize) {
    let (sent, accepted) = match (compact, procedure) {
        (true, "listThreads") => (COMPACT_CBOR, COMPACT_CBOR_SEQ),
        (true, _) => (COMPACT_CBOR, COMPACT_CBOR),
        (false, "listThreads") => ("application/cbor", "application/cbor-seq"),
        (false, _) => ("application/cbor", "application/cbor"),
    };
    let name = if compact {
        ciborium::Value::from(0)
    } else {
        ciborium::Value::from("threadId")
    };
    let args = if procedure == "getThread" {
        vec![(name, id)]
    } else if procedure == "listMyLessons" {
        vec![("place".into(), "person".into())]
    } else {
        Vec::new()
    };
    let mut body = Vec::new();
    ciborium::ser::into_writer(&ciborium::Value::Map(args), &mut body).unwrap();
    let mut request = Request::builder()
        .method(Method::POST)
        .uri(format!("/rpc/procedure.{procedure}"))
        .header(header::CONTENT_TYPE, sent)
        .header(header::ACCEPT, accepted);
    if let Some(digest) = selector {
        let selector = ContractSelector::of(digest).to_header_value();
        request = request.header(CONTRACT_HEADER, selector);
    }
    let request = request.body(Body::from(body)).unwrap();
    let response = with_ids().oneshot(request).await.unwrap();
    let status = response.status();
    let content_type = response.headers()[header::CONTENT_TYPE].clone();
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    assert_eq!(
        status,
        StatusCode::OK,
        "{procedure}: {}",
        String::from_utf8_lossy(&body)
    );
    assert_eq!(content_type, accepted, "{procedure}");
    let (mut bytes, mut text) = (0, 0);
    let mut rest = body.as_ref();
    while !rest.is_empty() {
        let item: ciborium::Value = ciborium::de::from_reader(&mut rest).unwrap();
        count_ids(&item, &mut bytes, &mut text);
    }
    (bytes, text)
}

/// An app that was built when ids were `String` sends text and reads text, in the answer, in a struct inside it and in
/// a list, with numbered and with named members. An app built with today's contract reads 16 bytes in the same places.
#[tokio::test]
async fn an_app_that_knows_ids_as_text_is_sent_text_and_a_current_one_16_bytes() {
    let current = cratestack_core::op_contract_digests(&read_schema(&schema_dir(), "chat"));
    for (procedure, hex) in TEXT_IDS {
        // `aged` came after the apps that know ids as text. Numbered members leave it out for them. Named members carry it
        // as 16 bytes, and such an app passes over a name that it does not know.
        let (known, ids) = if procedure == "listThreadChanges" {
            (3, 4)
        } else {
            (2, 2)
        };
        let op = format!("procedure.{procedure}");
        let (_, today) = current.iter().find(|(name, _)| *name == op).unwrap();
        let id = uuid::Uuid::parse_str(THREAD).unwrap();
        for compact in [true, false] {
            let old = ids_of(procedure, Some(&digest(hex)), compact, THREAD.into()).await;
            assert_eq!(
                old,
                (usize::from(ids == 4 && !compact), known),
                "{procedure}, compact {compact}: (bytes, text)"
            );
            let id = ciborium::Value::Bytes(id.as_bytes().to_vec());
            let new = ids_of(procedure, Some(today), compact, id).await;
            assert_eq!(
                new,
                (ids, 0),
                "{procedure}, compact {compact}: (bytes, text)"
            );
        }
    }
}

/// The app makes some calls by their names, with plain CBOR values and no `Cratestack-Contract`, and reads the answer as
/// JSON values, which hold no bytes. It is sent text: in the answer, in a struct inside it and in a list.
#[tokio::test]
async fn a_call_that_names_no_contract_is_sent_ids_as_text() {
    for (procedure, ids) in [
        ("getThread", (0, 2)),
        ("listThreads", (0, 2)),
        // `aged` was never a text, so it is 16 bytes here too.
        ("listThreadChanges", (1, 3)),
        ("listMyLessons", (0, 1)),
    ] {
        let read = ids_of(procedure, None, false, THREAD.into()).await;
        assert_eq!(read, ids, "{procedure}: (bytes, text)");
    }
}
