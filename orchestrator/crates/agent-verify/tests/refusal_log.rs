//! What the log says of a refused call. A binary of its own with one test: a log capture that is set for one thread misses
//! an event whose call site another test's thread registered first.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use axum::http::StatusCode;
use common::{AUDIENCE, NOW, PATH, call, rig, text};
use tower::ServiceExt;

/// The log of this test.
#[derive(Clone, Default)]
struct Log(std::sync::Arc<tokio::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.try_lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_signer_of_another_kind_is_logged_as_that_and_not_as_revoked() {
    let log = Log::default();
    let writer = log.clone();
    let _guard = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish(),
    );
    let (rig, signer) = rig("phone", "ns/sa").await;
    let sig = signer.request_signature(AUDIENCE, "POST", PATH, None, b"{}", NOW);
    let response = rig.app.oneshot(call(Some(&sig), "{}")).await.unwrap();
    // the caller sees what it saw before: a bare 401
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(response.headers().get("content-type").is_none());
    assert_eq!(text(response).await, "");
    let said = String::from_utf8(log.0.lock().await.clone()).unwrap();
    assert!(said.contains("wrong_kind"), "{said}");
    assert!(said.contains("phone"), "{said}");
    assert!(!said.contains("revoked"), "{said}");
    for secret in [sig.as_str(), "ns/sa"] {
        assert!(!said.contains(secret), "{said}");
    }
}
