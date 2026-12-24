//! What a person searches for and reads over MCP is in no log line (ADR 0019, ADR 0068). In a test binary of its
//! own, because it captures the logs of the process.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;

use orch_cell::Cell;
use serde_json::json;
use support::*;

#[derive(Clone, Default)]
struct Captured(Arc<Cell<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.with(|state| state.extend_from_slice(buf));
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
    type Writer = Captured;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[tokio::test]
async fn nothing_of_a_query_a_snippet_or_a_thread_is_in_any_log_line() {
    let captured = Captured::default();
    tracing::subscriber::set_global_default(
        tracing_subscriber::fmt()
            // the filter the service runs with at `trace`
            .with_env_filter(orch_log_filter::env_filter(Some("trace")))
            .with_writer(captured.clone())
            .with_ansi(false)
            .finish(),
    )
    .unwrap();
    let h = Harness::start().await;
    let alice = h.client(ALICE_TOKEN).await;
    let job = start(&alice, "echo the Plughword").await;
    wait_state(&alice, &job, "done").await;
    // only what the reading tools log is looked at
    captured.0.with(Vec::clear);

    let hit = call(&alice, "search_threads", json!({"q": "plughword"})).await;
    assert_eq!(hit.value["results"].as_array().unwrap().len(), 1, "{hit:?}");
    assert!(
        hit.text.contains("Plughword"),
        "the snippet is in the answer"
    );
    let read = call(&alice, "get_thread", json!({"thread_id": job})).await;
    assert!(read.text.contains("Plughword"), "{read:?}");
    call(&alice, "list_threads", json!({})).await;
    let long = format!("Longsecret{}", "x".repeat(200));
    for refused in [
        json!({"q": long}),
        json!({"q": "Hunter2secret", "cursor": "Cursorsecret"}),
        json!({"q": "Hunter2secret", "archived": "Filtersecret"}),
    ] {
        assert!(call(&alice, "search_threads", refused).await.is_error);
    }
    for unread in [
        json!({"q": "Hunter2secret", "limit": "Typesecret"}),
        json!({"q": "Hunter2secret", "Membersecret": 1}),
    ] {
        assert!(try_call(&alice, "search_threads", unread).await.is_err());
    }
    h.store.set_search_down(true);
    let down = call(&alice, "search_threads", json!({"q": "Downsecret"})).await;
    assert!(
        down.is_error && down.text.contains("unavailable"),
        "{down:?}"
    );

    let log = String::from_utf8(captured.0.with(|state| state.clone())).unwrap();
    assert!(
        log.contains("threads searched"),
        "a search is logged:\n{log}"
    );
    assert!(
        log.contains("a search could not be answered"),
        "a failure is logged:\n{log}"
    );
    let log = log.to_lowercase();
    for word in [
        "plughword",
        "longsecret",
        "hunter2secret",
        "cursorsecret",
        "filtersecret",
        "typesecret",
        "membersecret",
        "downsecret",
    ] {
        assert!(!log.contains(word), "{word} is in the log:\n{log}");
    }
}
