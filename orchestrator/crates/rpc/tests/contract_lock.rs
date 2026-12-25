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
use cratestack_core::compact::{COMPACT_JSON, Direction, KeyNode, KeyTables};
use cratestack_core::{
    CONTRACT_HEADER, ContractLock, ContractSelector, Schema, client_contract_digest, digest_hex,
};
use orch_core::UserId;
use orch_ports::Principal;
use serde_json::{Value, json};
use tower::ServiceExt;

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
    // the chat schema is served as five modules: a procedure is accepted by the module that holds it
    let chat: [Accepted; 5] = [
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
        "id": "t1", "owner": "ada@example.org", "title": "t", "target": {"agentId": "plain"},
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
        "getThread" => json!({"threadId": "t1"}),
        "patchThread" => json!({"threadId": "t1", "body": {"title": "renamed"}}),
        "arrangeThread" => json!({"threadId": "t1", "body": {"pinned": true}}),
        "forkThread" => json!({"threadId": "t1", "body": {"after": 1}}),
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
        assert_eq!(thread["id"], "t1", "{procedure}: {thread}");
        assert_eq!(thread["lastSeq"], 7, "{procedure}: {thread}");
        assert!(
            thread.get("main").is_none() && thread.get("team").is_none(),
            "{procedure}: the app was sent what it does not know: {thread}"
        );

        // WRITE: what the app sent reached the handler under the names of the current contract
        if procedure == "patchThread" {
            let seen = &thread["tools"];
            assert_eq!(seen["path"], "/api/threads/t1", "{seen}");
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
