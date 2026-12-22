//! The leaf and the signing of a call: readiness follows the leaf, no key is on disk or in the environment after a
//! start from memory, and a call is signed on the compact wire as a message or as a stream, and verifies under the
//! leaf's key.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::time::Duration;

use adam_cose_stream::{Expect, Incoming, StreamBody, Verified};
use orch_leaf::testkit::{TestLeaf, in_memory_signing, private_key_header};
use orch_leaf::{CALL_TTL, LeafConfig, MESSAGE_MAX, SignError, Signing, sign_call};

const MEDIA: &str = "application/vnd.another.cose+cbor-seq; v=1";
const URL: &str = "http://gateway.test/openai/v1/responses?ignored=1";

fn expect<'a>() -> Expect<'a> {
    Expect {
        media_type: MEDIA,
        method: "POST",
        path: "/openai/v1/responses",
        now: jiff::Timestamp::now().as_second(),
        max_lifetime: 900,
        max_total: 1 << 20,
    }
}

async fn files_signing(leaf: &TestLeaf) -> (Signing, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let (chain, key) = leaf.write(dir.path(), -60, 3600);
    let signing = Signing::start(&LeafConfig::Files { chain, key })
        .unwrap()
        .expect("a source");
    for _ in 0..200 {
        if signing.ready() {
            return (signing, dir);
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("no leaf arrived");
}

#[tokio::test]
async fn no_source_is_no_signing_and_a_source_that_is_empty_is_not_ready() {
    assert!(Signing::start(&LeafConfig::None).unwrap().is_none());
    let dir = tempfile::tempdir().unwrap();
    let signing = Signing::start(&LeafConfig::Files {
        chain: dir.path().join("chain.pem"),
        key: dir.path().join("key.pem"),
    })
    .unwrap()
    .unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!signing.ready(), "no files, no leaf");
    let error = sign_call(&signing, CALL_TTL, "POST", URL, "application/json", b"{}")
        .await
        .unwrap_err();
    assert!(matches!(error, SignError::NoLeaf(_)), "{error}");
}

#[tokio::test]
async fn a_leaf_that_ended_is_not_ready_and_signs_nothing() {
    let leaf = TestLeaf::new();
    let dir = tempfile::tempdir().unwrap();
    let (chain, key) = leaf.write(dir.path(), -3600, -1);
    let signing = Signing::start(&LeafConfig::Files { chain, key })
        .unwrap()
        .unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!signing.ready());
    assert!(
        sign_call(&signing, CALL_TTL, "POST", URL, "application/json", b"{}")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_small_body_is_a_signed_message_that_verifies_under_the_leaf() {
    let leaf = TestLeaf::new();
    let (signing, _dir) = files_signing(&leaf).await;
    let body = br#"{"hello":"world"}"#;
    let call = sign_call(&signing, CALL_TTL, "POST", URL, "application/json", body)
        .await
        .unwrap();
    assert_eq!(call.media_type, MEDIA);
    assert!(call.stream_header.is_none());
    let incoming = Incoming::parse(&call.body).unwrap();
    assert_eq!(incoming.kid(), signing.signer().unwrap().kid());
    let Verified::Message(message) = incoming.verify(&leaf.verifying(), &expect()).unwrap() else {
        panic!("a single message");
    };
    assert_eq!(message.content_type, "application/json");
    assert_eq!(message.body, body);
    assert!(
        message.exp - jiff::Timestamp::now().as_second()
            <= i64::try_from(CALL_TTL.as_secs()).unwrap()
    );
    // The path is signed, the query is not: another path or method is refused.
    for wrong in [
        Expect {
            path: "/other",
            ..expect()
        },
        Expect {
            method: "GET",
            ..expect()
        },
    ] {
        assert!(incoming.verify(&leaf.verifying(), &wrong).is_err());
    }
    // Another key is refused.
    assert!(
        incoming
            .verify(&TestLeaf::new().verifying(), &expect())
            .is_err()
    );
}

#[tokio::test]
async fn a_large_body_is_a_signed_stream_with_its_header() {
    let leaf = TestLeaf::new();
    let (signing, _dir) = files_signing(&leaf).await;
    let body = vec![b'x'; 3 * MESSAGE_MAX];
    let call = sign_call(&signing, CALL_TTL, "POST", URL, "application/json", &body)
        .await
        .unwrap();
    assert_eq!(call.media_type, MEDIA);
    let head = {
        use base64::Engine as _;
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(call.stream_header.as_deref().expect("a Stream-Header"))
            .unwrap()
    };
    assert!(call.body.starts_with(&head));
    let incoming = Incoming::parse(&head).unwrap();
    let Verified::Stream(header) = incoming.verify(&leaf.verifying(), &expect()).unwrap() else {
        panic!("a stream");
    };
    assert_eq!(header.content_type, "application/json");
    let mut stream = StreamBody::new(header, leaf.verifying(), 1 << 20);
    let chunks = stream.push(&call.body).unwrap();
    stream.finish().unwrap();
    assert_eq!(chunks.concat(), body);
}

#[tokio::test]
async fn each_call_has_a_fresh_nonce_and_an_exp_never_past_the_leaf() {
    let leaf = TestLeaf::new();
    let dir = tempfile::tempdir().unwrap();
    // The leaf ends in 20 seconds: a call asked for an hour ends with it.
    let (chain, key) = leaf.write(dir.path(), -60, 20);
    let signing = Signing::start(&LeafConfig::Files { chain, key })
        .unwrap()
        .unwrap();
    for _ in 0..200 {
        if signing.ready() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let mut nonces = Vec::new();
    for _ in 0..2 {
        let call = sign_call(
            &signing,
            Duration::from_secs(3600),
            "POST",
            URL,
            "application/json",
            b"{}",
        )
        .await
        .unwrap();
        let Verified::Message(message) = Incoming::parse(&call.body)
            .unwrap()
            .verify(&leaf.verifying(), &expect())
            .unwrap()
        else {
            panic!("a message");
        };
        assert!(message.exp - jiff::Timestamp::now().as_second() <= 21);
        nonces.push(message.nonce);
    }
    assert_ne!(nonces[0], nonces[1]);
}

fn files_holding_a_private_key(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let needle = private_key_header();
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                stack.push(path);
            } else if meta.len() < (4 << 20)
                && std::fs::read(&path).is_ok_and(|b| String::from_utf8_lossy(&b).contains(&needle))
            {
                found.push(path);
            }
        }
    }
    found
}

#[tokio::test]
async fn no_key_file_and_no_key_variable_exist_after_start() {
    let work = tempfile::tempdir().unwrap();
    let signing = in_memory_signing().await;
    let signer = signing.signer().unwrap();
    assert!(signer.sign(b"x").is_ok(), "it signs: the key is in memory");
    for (name, value) in std::env::vars() {
        assert!(
            !value.contains(&private_key_header()) && !value.contains("PRIVATE KEY"),
            "{name} holds a private key"
        );
        assert!(
            !["LEAF_KEY", "PRIVATE_KEY", "SIGNING_KEY"]
                .iter()
                .any(|part| name.contains(part)),
            "{name} names a key"
        );
    }
    assert!(files_holding_a_private_key(work.path()).is_empty());
    let cwd = std::env::current_dir().unwrap();
    assert!(
        files_holding_a_private_key(&cwd).is_empty(),
        "a private key is on disk under {}",
        cwd.display()
    );
    assert!(!format!("{signing:?} {signer:?}").contains("PRIVATE"));
}

#[tokio::test]
async fn a_request_signature_verifies_under_the_leaf_and_binds_the_whole_request() {
    use adam_request_verify::cose::{USE_REQUEST, parse, request_context};
    use base64::Engine as _;
    let (signing, key) = orch_leaf::testkit::installed_signing();
    let url = "https://gateway.test/internal/own-keys/p-7f3a/served?month=2026-12";
    let header = orch_leaf::request_signature(&signing, "gateway", "GET", url, b"").unwrap();
    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(header)
        .unwrap();
    let msg = parse(&raw, false).unwrap();
    let ctx = |aud: &str, method: &str, path: &str, query: Option<&str>, body: &[u8]| {
        request_context(aud, method, path, query, &adam_cose_stream::sha256(body))
    };
    let good = ctx(
        "gateway",
        "GET",
        "/internal/own-keys/p-7f3a/served",
        Some("month=2026-12"),
        b"",
    );
    msg.verify(&key, USE_REQUEST, good).unwrap();
    // another person's path, another month, another method, another audience or another body: none verifies
    for bad in [
        ctx(
            "gateway",
            "GET",
            "/internal/own-keys/p-other/served",
            Some("month=2026-12"),
            b"",
        ),
        ctx(
            "gateway",
            "GET",
            "/internal/own-keys/p-7f3a/served",
            Some("month=2026-11"),
            b"",
        ),
        ctx(
            "gateway",
            "DELETE",
            "/internal/own-keys/p-7f3a/served",
            Some("month=2026-12"),
            b"",
        ),
        ctx(
            "other",
            "GET",
            "/internal/own-keys/p-7f3a/served",
            Some("month=2026-12"),
            b"",
        ),
        ctx(
            "gateway",
            "GET",
            "/internal/own-keys/p-7f3a/served",
            Some("month=2026-12"),
            b"x",
        ),
    ] {
        assert!(msg.verify(&key, USE_REQUEST, bad).is_err());
    }
    // a process with no leaf signs nothing
    let none = Signing::with_source(std::sync::Arc::new(NoLeaf));
    assert!(orch_leaf::request_signature(&none, "gateway", "GET", url, b"").is_err());
}

struct NoLeaf;
impl orch_leaf::LeafSource for NoLeaf {
    fn leaf(&self) -> adam_leaf::LeafFuture<'_> {
        Box::pin(async { Err(orch_leaf::LeafError::Expired) })
    }
}
