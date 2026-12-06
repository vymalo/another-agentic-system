//! `orch_rpc_duration_seconds{procedure}`: how long each procedure of the chat and public schemas takes (ADR 0127, decision 2), as a
//! Prometheus histogram beside the other `/metrics` text.
//!
//! What is timed is the request in to the response out, as the layer around the routes sees it: for a unary procedure the whole call, for a
//! stream the time to the first byte (the headers), which is what a person waits for before anything arrives. The label is the procedure's
//! name from the schema's closed table ([`orch_rpc::CHAT`], [`orch_rpc::PUBLIC`]), so its cardinality is the number of procedures; a path
//! that names no procedure is not recorded. Counters are atomics, no lock.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;

/// The upper bounds of the buckets, seconds. A call under 5 ms and one over 30 s land in the first and the `+Inf` bucket.
const BOUNDS: [f64; 12] = [
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0,
];

/// The marker of a procedure in a path: `/rpc/procedure.<name>`, under `/public` for the public schema.
const MARK: &str = "/rpc/procedure.";

struct Series {
    name: &'static str,
    /// Cumulative counts are made at render time: each slot counts the calls whose duration fits that bucket and no smaller one.
    buckets: [AtomicU64; BOUNDS.len() + 1],
    sum_micros: AtomicU64,
    count: AtomicU64,
}

/// The histograms of every procedure, one series each.
pub(crate) struct RpcMetrics {
    series: Vec<Series>,
}

impl Default for RpcMetrics {
    fn default() -> Self {
        Self::new(
            orch_rpc::CHAT
                .iter()
                .chain(orch_rpc::PUBLIC.iter())
                .map(|route| route.name),
        )
    }
}

impl RpcMetrics {
    /// A set of series for `names`, each once.
    pub(crate) fn new(names: impl IntoIterator<Item = &'static str>) -> Self {
        let mut series: Vec<Series> = Vec::new();
        for name in names {
            if !series.iter().any(|s| s.name == name) {
                series.push(Series {
                    name,
                    buckets: std::array::from_fn(|_| AtomicU64::new(0)),
                    sum_micros: AtomicU64::new(0),
                    count: AtomicU64::new(0),
                });
            }
        }
        Self { series }
    }

    /// The procedure a request path calls: the name after `/rpc/procedure.`, when the table has it.
    pub(crate) fn procedure_of(&self, path: &str) -> Option<&'static str> {
        let (_, name) = path.rsplit_once(MARK)?;
        self.series.iter().find(|s| s.name == name).map(|s| s.name)
    }

    /// Record one call of `procedure` that took `seconds`. A name outside the table is not recorded.
    pub(crate) fn observe(&self, procedure: &str, seconds: f64) {
        let Some(series) = self.series.iter().find(|s| s.name == procedure) else {
            return;
        };
        let slot = BOUNDS
            .iter()
            .position(|bound| seconds <= *bound)
            .unwrap_or(BOUNDS.len());
        series.buckets[slot].fetch_add(1, Ordering::Relaxed);
        // Microseconds, so the sum is whole: a call is never counted as less than it took by more than a microsecond.
        let micros = (seconds.max(0.0) * 1_000_000.0).round();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        series
            .sum_micros
            .fetch_add(micros as u64, Ordering::Relaxed);
        series.count.fetch_add(1, Ordering::Relaxed);
    }

    /// The exposition text: a histogram per procedure that was called at least once (an uncalled one has nothing to say).
    pub(crate) fn render(&self) -> String {
        let mut out = String::from(
            "# HELP orch_rpc_duration_seconds How long a procedure takes, from the request in to the response out (the first byte, for a stream).\n\
             # TYPE orch_rpc_duration_seconds histogram\n",
        );
        for series in &self.series {
            let count = series.count.load(Ordering::Relaxed);
            if count == 0 {
                continue;
            }
            let mut cumulative = 0u64;
            for (i, bound) in BOUNDS.iter().enumerate() {
                cumulative += series.buckets[i].load(Ordering::Relaxed);
                out.push_str(&format!(
                    "orch_rpc_duration_seconds_bucket{{procedure=\"{}\",le=\"{bound}\"}} {cumulative}\n",
                    series.name
                ));
            }
            out.push_str(&format!(
                "orch_rpc_duration_seconds_bucket{{procedure=\"{}\",le=\"+Inf\"}} {count}\n\
                 orch_rpc_duration_seconds_sum{{procedure=\"{}\"}} {}\n\
                 orch_rpc_duration_seconds_count{{procedure=\"{}\"}} {count}\n",
                series.name,
                series.name,
                series.sum_micros.load(Ordering::Relaxed) as f64 / 1_000_000.0,
                series.name,
            ));
        }
        out
    }
}

/// The layer: times a request whose path calls a procedure, and records it under the procedure's name.
pub(crate) async fn time_rpc(
    State(metrics): State<Arc<RpcMetrics>>,
    request: Request,
    next: Next,
) -> Response {
    let procedure = metrics.procedure_of(request.uri().path());
    let started = Instant::now();
    let response = next.run(request).await;
    if let Some(procedure) = procedure {
        metrics.observe(procedure, started.elapsed().as_secs_f64());
    }
    response
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn every_procedure_of_both_schemas_is_recorded_under_its_name_and_nothing_else_is() {
        let metrics = RpcMetrics::default();
        let names: Vec<&str> = orch_rpc::CHAT
            .iter()
            .chain(orch_rpc::PUBLIC.iter())
            .map(|r| r.name)
            .collect();
        assert!(!names.is_empty());
        for name in &names {
            // the chat schema at `/rpc`, the public one under `/public`, with or without a base path
            for path in [
                format!("/rpc/procedure.{name}"),
                format!("/public/rpc/procedure.{name}"),
                format!("/base/rpc/procedure.{name}"),
            ] {
                assert_eq!(metrics.procedure_of(&path), Some(*name), "{path}");
            }
            metrics.observe(name, 0.03);
        }
        let text = metrics.render();
        for name in &names {
            assert!(
                text.contains(&format!(
                    "orch_rpc_duration_seconds_count{{procedure=\"{name}\"}} 1\n"
                )),
                "{name}"
            );
        }
        // a path that names no procedure, and a name that is not in the table, are not recorded
        assert_eq!(metrics.procedure_of("/rpc/procedure.nothing"), None);
        assert_eq!(metrics.procedure_of("/api/threads"), None);
        metrics.observe("nothing", 1.0);
        assert!(!metrics.render().contains("nothing"));
    }

    #[test]
    fn a_call_lands_in_the_bucket_that_holds_it_and_the_counts_are_cumulative() {
        let metrics = RpcMetrics::new(["a"]);
        for seconds in [0.001, 0.02, 0.02, 0.4, 100.0] {
            metrics.observe("a", seconds);
        }
        let text = metrics.render();
        let line = |le: &str| {
            text.lines()
                .find(|l| l.contains(&format!("le=\"{le}\"")))
                .unwrap()
                .rsplit(' ')
                .next()
                .unwrap()
                .to_owned()
        };
        assert_eq!(line("0.005"), "1");
        assert_eq!(line("0.025"), "3");
        assert_eq!(line("0.5"), "4");
        assert_eq!(line("30"), "4", "a call over 30 s is only in +Inf");
        assert_eq!(line("+Inf"), "5");
        assert!(text.contains("orch_rpc_duration_seconds_count{procedure=\"a\"} 5"));
        assert!(text.contains("orch_rpc_duration_seconds_sum{procedure=\"a\"} 100.441"));
    }

    #[test]
    fn a_procedure_never_called_says_nothing() {
        let text = RpcMetrics::new(["a", "b"]).render();
        assert!(!text.contains("procedure=\"a\""));
        assert!(text.contains("# TYPE orch_rpc_duration_seconds histogram"));
    }
}
