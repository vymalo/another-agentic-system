//! What the utility call says in the log (ADR 0123): a thread with no envelope is one line at
//! debug, a refused envelope is a warning, an expired one is silent, and none of them holds the
//! envelope, the binding or the person. In a test binary of its own, because it captures the
//! logs of the process: another test's callsite caches would otherwise decide what is recorded.
//!
//! The subscriber is written here rather than taken from `tracing-subscriber` so that this crate
//! gains no dependency for one test: it keeps the level and the fields of every event.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_cell::Cell;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use orch_app::{AppConfig, TaskSettings};
use orch_core::{TaskKind, ThreadState};
use orch_ports::memory::ModelStep;
use support::*;

#[derive(Clone, Default)]
struct Captured(Arc<Cell<String>>);

impl Captured {
    fn text(&self) -> String {
        self.0.with(|state| state.clone())
    }
}

struct Fields(String);

impl tracing::field::Visit for Fields {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        use std::fmt::Write as _;
        let _ = write!(self.0, " {}={value:?}", field.name());
    }
}

impl tracing::Subscriber for Captured {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        let mut fields = Fields(String::new());
        event.record(&mut fields);
        self.0.with(|log| {
            log.push_str(event.metadata().level().as_str());
            log.push_str(&fields.0);
            log.push('\n');
        })
    }

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}

#[tokio::test]
async fn the_utility_calls_log_what_they_skip_and_never_the_envelope() {
    let captured = Captured::default();
    tracing::subscriber::set_global_default(captured.clone()).unwrap();

    let w = World::new();
    let app = w.app_with(AppConfig {
        stream_poll: Duration::from_millis(100),
        tasks: BTreeMap::from([(
            TaskKind::Title,
            TaskSettings::new(TaskKind::Title, "default", "mock-title")
                .with_timeout(Duration::from_millis(300)),
        )]),
        ..AppConfig::default()
    });
    let run = spawn_dispatcher(&app, fast(), "d1");

    // no envelope: no call, one line at debug
    let unsigned = create(&app, &alice(), "plain", "ask me about the build").await;
    wait_state(&app, &alice(), unsigned.id, ThreadState::Blocked).await;
    quiet(&w, unsigned.id).await;
    assert!(w.model.calls().is_empty());
    let log = captured.text();
    let skipped: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("no utility call is made") && l.contains("has no signed prompt"))
        .collect();
    assert_eq!(skipped.len(), 1, "{log}");
    assert!(skipped[0].starts_with("DEBUG"), "{}", skipped[0]);

    // expired: asked once and silent
    w.model.then(ModelStep::PromptExpired);
    let expired = create_signed(&app, &alice(), "plain", "ask me about the build").await;
    wait_state(&app, &alice(), expired.id, ThreadState::Blocked).await;
    quiet(&w, expired.id).await;
    assert_eq!(w.model.calls().len(), 1);
    assert!(
        !captured.text().contains("WARN"),
        "an expired envelope is skipped silently: {}",
        captured.text()
    );

    // refused: asked once and a warning
    w.model.then(ModelStep::PromptInvalid);
    let refused = create_signed(&app, &alice(), "plain", "ask me about the build").await;
    wait_state(&app, &alice(), refused.id, ThreadState::Blocked).await;
    quiet(&w, refused.id).await;
    run.shutdown().await;
    assert_eq!(w.model.calls().len(), 2);

    let log = captured.text();
    let warnings: Vec<&str> = log.lines().filter(|l| l.starts_with("WARN")).collect();
    assert_eq!(warnings.len(), 1, "{log}");
    assert!(warnings[0].contains("refused the thread's signed prompt"));
    for secret in ["test-envelope", "test-binding", &alice().to_string()] {
        assert!(!log.contains(secret), "{secret} is in a log line: {log}");
    }
}
