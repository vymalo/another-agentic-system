//! Example alert rules (ANR-339; README.md, "Alert rules"): `alerts.enabled`, off by default.
//!
//! Off: no `PrometheusRule` and no resource of the Prometheus Operator at all. On: one `PrometheusRule`
//! with three rules, a fourth (the run-pod quota) only by its own switch. Every metric name a rule
//! reads is one the orchestrator EMITS: it has a `# TYPE <name> ` line in metrics.rs above the unit
//! tests (a golden in the tests would otherwise still hold a renamed name). The one exception is named
//! below: `kube_resourcequota`, the cluster's own, only in the quota rule. No promtool is run: this
//! reads the names, it does not parse `PromQL`.

use anyhow::{Context, Result};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::text::{all_in, awk_out, count, doc, has, lacks};
use super::{Chart, Plan, Spec};
use super::{awk_with, grep, spec, tool};
use crate::util::root;

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let al_values = file("tests/alerts.values.yaml");
    plan.require(spec(&[]));
    plan.check(
        "alerts off (default): no PrometheusRule and no resource of the Prometheus Operator",
        spec(&[]),
        |out| lacks(out, r#"(^kind: PrometheusRule$|monitoring\.coreos\.com)"#),
    );
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: the alert rules are off by default",
            move || {
                let values = std::fs::read_to_string(&values).context("read values.yaml")?;
                Ok(grep(
                    &["-qx"],
                    "  enabled: false",
                    &grep(&["-A1"], "^alerts:$", &values)?.1,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&["--set", "alerts.enabled=true"]));
    plan.check(
        "alerts on: one PrometheusRule, monitoring.coreos.com/v1",
        spec(&["--set", "alerts.enabled=true"]),
        |out| {
            Ok(count(out, "^kind: PrometheusRule$", 1)?
                && has(out, r#"^apiVersion: monitoring\.coreos\.com/v1$"#)?)
        },
    );
    plan.check("alerts on: the six rules, and no quota rule without its own switch", spec(&["--set", "alerts.enabled=true"]), |out| Ok(al_alerts(out)? == format!("{} ", "AgenticDispatcherSlotsNearLimit AgenticOutboxOldestDueTooOld AgenticDbPoolNearSize AgenticHopAddedTooHigh AgenticHopFirstByteTooHigh AgenticRunStoppedBySafetyCheck")));
    plan.check(
        "alerts on: no kube_resourcequota without its own switch",
        spec(&["--set", "alerts.enabled=true"]),
        |out| {
            lacks(
                &doc(out, "PrometheusRule", "another-agentic-alerts"),
                "kube_resourcequota",
            )
        },
    );
    plan.check("alerts on: the rules read these seven metrics and no other word", spec(&["--set", "alerts.enabled=true"]), |out| al_names_are(out, "db_pool_connections db_pool_max_connections dispatcher_slots_configured dispatcher_slots_in_use orch_hop_added_seconds_bucket orch_outbox_oldest_due_age_seconds orch_safety_stops_total"));
    {
        let (metrics, agent) = (metrics_rs(), agent_metrics_rs());
        al_check_names(
            plan,
            "alerts on: every metric a rule reads is emitted by metrics.rs",
            spec(&["--set", "alerts.enabled=true"]),
            metrics,
            agent,
        );
    }
    {
        let metrics = metrics_rs();
        plan.check(
            "alerts on: the label value in_use is one metrics.rs writes",
            spec(&["--set", "alerts.enabled=true"]),
            move |out| al_in_use_emitted(out, &metrics),
        );
    }
    plan.check(
        "alerts on: every rule but the safety stop's is held for a while (a for clause each)",
        spec(&["--set", "alerts.enabled=true"]),
        |out| count(out, r#"^          for: "[0-9]+[smh]"$"#, 5),
    );
    plan.check("alerts on with no other value: the documented starting points (0.8 for 10m, 60 s for 5m, 0.8 for 10m)", spec(&["--set", "alerts.enabled=true"]), |out| { Ok(count(out, r#"^              >= 0\.8$"#, 2)? && has(out, "^              > 60$")? && count(out, r#"^          for: "10m"$"#, 2)? && has(out, r#"^          for: "5m"$"#)? && has(out, r#"^          for: "15m"$"#)? && has(out, r#"^              > 0\.05$"#)? && has(out, r#"^              > 0\.25$"#)?) });
    plan.check("alerts on: this process's gauges are summed, the outbox's (read from the store) is max, never sum", spec(&["--set", "alerts.enabled=true"]), |out| { all_in(out, &[r#"sum by \(namespace\) \(dispatcher_slots_in_use\)"#, r#"max by \(namespace\) \(orch_outbox_oldest_due_age_seconds\)"#]) });
    plan.check(
        "alerts on: Prometheus's own templating survives Helm",
        spec(&["--set", "alerts.enabled=true"]),
        |out| {
            has(
                &doc(out, "PrometheusRule", "another-agentic-alerts"),
                r#"\{\{ \$labels\.namespace \}\}"#,
            )
        },
    );
    plan.require(spec(&["-f", &al_values]));
    plan.check("alerts on, values set: the eight rules", spec(&["-f", &al_values]), |out| Ok(al_alerts(out)? == format!("{} ", "AgenticDispatcherSlotsNearLimit AgenticOutboxOldestDueTooOld AgenticDbPoolNearSize AgenticHopAddedTooHigh AgenticHopFirstByteTooHigh AgenticRunStoppedBySafetyCheck AgenticCpuThrottled AgenticRunPodQuotaNearLimit")));
    plan.check("alerts on, quota on: the names that are not ours are the cluster's", spec(&["-f", &al_values]), |out| al_names_are(out, "container_cpu_cfs_periods_total container_cpu_cfs_throttled_periods_total db_pool_connections db_pool_max_connections dispatcher_slots_configured dispatcher_slots_in_use kube_resourcequota orch_hop_added_seconds_bucket orch_outbox_oldest_due_age_seconds orch_safety_stops_total"));
    {
        let (metrics, agent) = (metrics_rs(), agent_metrics_rs());
        al_check_names(
            plan,
            "alerts on, quota on: every other metric a rule reads is emitted by metrics.rs",
            spec(&["-f", &al_values]),
            metrics,
            agent,
        );
    }
    al_threshold_check(
        plan,
        "alerts on, values set: the slots' threshold",
        spec(&["-f", &al_values]),
        "sum by [(]namespace[)] [(]dispatcher_slots_configured[)] > 0",
        ">= 0[.]75",
        "AgenticDispatcherSlotsNearLimit",
    );
    al_threshold_check(
        plan,
        "alerts on, values set: the outbox's seconds",
        spec(&["-f", &al_values]),
        "max by [(]namespace[)] [(]orch_outbox_oldest_due_age_seconds[)]",
        "> 123",
        "AgenticOutboxOldestDueTooOld",
    );
    al_threshold_check(
        plan,
        "alerts on, values set: the pool's threshold",
        spec(&["-f", &al_values]),
        "sum by [(]namespace, pool[)] [(]db_pool_max_connections[)] > 0",
        ">= 0[.]85",
        "AgenticDbPoolNearSize",
    );
    al_threshold_check(
        plan,
        "alerts on, values set: the hop's seconds",
        spec(&["-f", &al_values]),
        r#"phase="event""#,
        "> 0[.]07",
        "AgenticHopAddedTooHigh",
    );
    al_threshold_check(
        plan,
        "alerts on, values set: the first byte's seconds",
        spec(&["-f", &al_values]),
        r#"phase="first_byte""#,
        "> 0[.]3",
        "AgenticHopFirstByteTooHigh",
    );
    plan.check("alerts on, values set: the throttling rule reads this release's namespace and the orchestrator container, at its threshold", spec(&["-f", &al_values]), |out| { all_in(out, &[r#"container="orchestrator""#, r#">= 0\.15$"#]) });
    plan.check(
        "alerts on, values set: the quota's threshold, namespace and resource",
        spec(&["-f", &al_values]),
        |out| {
            all_in(
                out,
                &[
                    r#">= 0\.7$"#,
                    r#"namespace="run-pods", resource="requests\.cpu", type="used""#,
                    r#"namespace="run-pods", resource="requests\.cpu", type="hard""#,
                ],
            )
        },
    );
    plan.check(
        "alerts on, values set: each for is its rule's",
        spec(&["-f", &al_values]),
        |out| {
            Ok(sed_lines(out, "s/^          for: //p")?
                == r#""7m" "3m" "11m" "9m" "8m" "6m" "13m" "#)
        },
    );
    plan.check(
        "alerts on: the deployer's selector label is on the object, beside the chart's",
        spec(&["-f", &al_values]),
        |out| {
            Ok(has(out, "^    release: monitoring$")?
                && has(out, r#"^    app\.kubernetes\.io/component: alerts$"#)?)
        },
    );
    plan.check(
        "alerts on: the chart adds no scrape object",
        spec(&["-f", &al_values]),
        |out| lacks(out, "^kind: (ServiceMonitor|PodMonitor)$"),
    );
    plan.refuses(
        "refused: alerts: enabled a string",
        spec(&["--set-string", "alerts.enabled=true"]),
    );
    plan.refuses(
        "refused: alerts: a slots threshold of 0",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            "alerts.dispatcherSlots.threshold=0",
        ]),
    );
    plan.refuses(
        "refused: alerts: a slots threshold of -0.5",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            "alerts.dispatcherSlots.threshold=-0.5",
        ]),
    );
    plan.refuses(
        "refused: alerts: a slots threshold of 1.01",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            "alerts.dispatcherSlots.threshold=1.01",
        ]),
    );
    plan.refuses(
        "refused: alerts: a slots threshold of 90",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            "alerts.dispatcherSlots.threshold=90",
        ]),
    );
    plan.refuses(
        r#"refused: alerts: a slots threshold of "0.9""#,
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            r#"alerts.dispatcherSlots.threshold="0.9""#,
        ]),
    );
    plan.refuses(
        "refused: alerts: a slots threshold of null",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            "alerts.dispatcherSlots.threshold=null",
        ]),
    );
    plan.refused_says(
        "alerts.hopEvent.seconds",
        "alerts: a hop threshold of 0 (always firing)",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set",
            "alerts.hopEvent.seconds=0",
        ]),
    );
    plan.refused_says(
        "alerts.hopEvent.seconds",
        "alerts: a hop threshold of 50 seconds (never fires)",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set",
            "alerts.hopEvent.seconds=50",
        ]),
    );
    plan.refused_says(
        "alerts.hopFirstByte.seconds",
        "alerts: a first-byte threshold of 0 (always firing)",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set",
            "alerts.hopFirstByte.seconds=0",
        ]),
    );
    plan.refused_says(
        "alerts.cpuThrottling.threshold",
        "alerts: a throttling threshold of 0 (always firing)",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set",
            "alerts.cpuThrottling.threshold=0",
        ]),
    );
    plan.refused_says(
        "needs alerts.enabled",
        "alerts: the throttling rule with the rules off",
        spec(&["--set", "alerts.cpuThrottling.enabled=true"]),
    );
    plan.refused_says(
        "alerts.dbPool.threshold",
        "alerts: a pool threshold of 90 (a percentage never fires)",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set",
            "alerts.dbPool.threshold=90",
        ]),
    );
    plan.refused_says(
        "alerts.runPodQuota.threshold",
        "alerts: a quota threshold of 0 (always firing)",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set",
            "alerts.runPodQuota.threshold=0",
        ]),
    );
    plan.refuses(
        "refused: alerts: an outbox age of 0 seconds",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            "alerts.outboxAge.seconds=0",
        ]),
    );
    plan.refuses(
        "refused: alerts: an outbox age of -1 seconds",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            "alerts.outboxAge.seconds=-1",
        ]),
    );
    plan.refuses(
        "refused: alerts: an outbox age of 1.5 seconds",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            "alerts.outboxAge.seconds=1.5",
        ]),
    );
    plan.refuses(
        "refused: alerts: an outbox age of 86401 seconds",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            "alerts.outboxAge.seconds=86401",
        ]),
    );
    plan.refuses(
        r#"refused: alerts: an outbox age of "60" seconds"#,
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            r#"alerts.outboxAge.seconds="60""#,
        ]),
    );
    plan.refuses(
        r#"refused: alerts: for="0m""#,
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            r#"alerts.outboxAge.for="0m""#,
        ]),
    );
    plan.refuses(
        r#"refused: alerts: for="00s""#,
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            r#"alerts.outboxAge.for="00s""#,
        ]),
    );
    plan.refuses(
        r#"refused: alerts: for="""#,
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            r#"alerts.outboxAge.for="""#,
        ]),
    );
    plan.refuses(
        r#"refused: alerts: for="5""#,
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            r#"alerts.outboxAge.for="5""#,
        ]),
    );
    plan.refuses(
        r#"refused: alerts: for="5d""#,
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            r#"alerts.outboxAge.for="5d""#,
        ]),
    );
    plan.refuses(
        r#"refused: alerts: for="1m30s""#,
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            r#"alerts.outboxAge.for="1m30s""#,
        ]),
    );
    plan.refuses(
        "refused: alerts: for=5",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            "alerts.outboxAge.for=5",
        ]),
    );
    plan.refused_says(
        "alerts.dispatcherSlots.for",
        "alerts: the slots' for of zero (not 'for a while')",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-string",
            "alerts.dispatcherSlots.for=0s",
        ]),
    );
    plan.refused_says(
        "alerts.dbPool.for",
        "alerts: the pool's for without a unit",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-string",
            "alerts.dbPool.for=10",
        ]),
    );
    plan.refused_says(
        "alerts.runPodQuota.for",
        "alerts: the quota's for empty",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-string",
            "alerts.runPodQuota.for=",
        ]),
    );
    plan.refuses(
        "refused: alerts: a wrong number is refused while the rules are off too",
        spec(&["--set", "alerts.dbPool.threshold=90"]),
    );
    plan.refused_says(
        "needs alerts.runPodQuota.namespace",
        "alerts: the quota rule with no namespace",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set",
            "alerts.runPodQuota.enabled=true",
        ]),
    );
    plan.refused_says(
        "needs alerts.enabled",
        "alerts: the quota rule with the rules off",
        spec(&[
            "--set",
            "alerts.runPodQuota.enabled=true",
            "--set",
            "alerts.runPodQuota.namespace=run-pods",
        ]),
    );
    plan.refuses(
        "refused: alerts: the quota switch a string",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-string",
            "alerts.runPodQuota.enabled=false",
        ]),
    );
    plan.refused_says(
        "alerts.runPodQuota.namespace",
        "alerts: a quota namespace that would break out of the PromQL string",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set",
            "alerts.runPodQuota.enabled=true",
            "--set-json",
            r#"alerts.runPodQuota.namespace="a\"} or up{x=\"b""#,
        ]),
    );
    plan.refused_says(
        "alerts.runPodQuota.resource",
        "alerts: a quota resource with a quote",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            r#"alerts.runPodQuota.resource="pods\"""#,
        ]),
    );
    plan.refuses(
        "refused: alerts: an empty quota resource",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set",
            "alerts.runPodQuota.resource=",
        ]),
    );
    plan.refused_says(
        "a label the chart sets",
        "alerts: a label of the chart's own",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            r#"alerts.labels={"app.kubernetes.io/name":"x"}"#,
        ]),
    );
    plan.refuses(
        "refused: alerts: a label whose value is not a string",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set-json",
            r#"alerts.labels={"release":1}"#,
        ]),
    );
    plan.accepts(
        "alerts: the bounds are accepted (a threshold of 1, 1 s and 86400 s)",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set",
            "alerts.dbPool.threshold=1",
            "--set",
            "alerts.outboxAge.seconds=86400",
            "--set",
            "alerts.dispatcherSlots.for=1s",
        ]),
    );
    plan.accepts(
        "alerts: ... and one second",
        spec(&[
            "--set",
            "alerts.enabled=true",
            "--set",
            "alerts.outboxAge.seconds=1",
        ]),
    );
    plan.require(spec(&[]));
}

/// Names a rule reads that are the cluster's, not ours.
const CLUSTERS: [&str; 3] = [
    "kube_resourcequota",
    "container_cpu_cfs_periods_total",
    "container_cpu_cfs_throttled_periods_total",
];

fn metrics_rs() -> PathBuf {
    root().join("orchestrator/crates/api/src/metrics.rs")
}

fn agent_metrics_rs() -> PathBuf {
    root().join("orchestrator/crates/ports/src/agent_metrics.rs")
}

/// The lines of every `expr: |-` block of the PrometheusRule.
fn al_exprs(render: &str) -> Result<String> {
    let program = r#"
    /^ *expr: \|-$/ { e = 1; match($0, /^ */); ind = RLENGTH; next }
    e { match($0, /^ */); if (RLENGTH > ind) { print; next } e = 0 }"#;
    awk_out(program, &doc(render, "PrometheusRule", ""))
}

/// The metric names those expressions read, sorted. What is not a metric name is removed first: label
/// matchers, grouping labels, numbers; then the `PromQL` words the rules use. Any other word is taken
/// for a metric name, so a new function must be added here (the check fails until it is).
fn al_names(render: &str) -> Result<String> {
    let strip = r"s/\{[^}]*\}//g; s/(by|without|on|ignoring) *\([^)]*\)//g; s/\[[0-9]+[smhd]\]//g; s/(^|[^a-zA-Z0-9_:.])[0-9]+(\.[0-9]+)?/\1/g";
    let bare = tool("sed", &["-E", strip], &[], &al_exprs(render)?)?.1;
    let words = grep(&["-Eo"], "[a-zA-Z_:][a-zA-Z0-9_:]*", &bare)?.1;
    let names = grep(
        &["-Evx"],
        "sum|max|min|avg|and|or|unless|histogram_quantile|rate|increase",
        &words,
    )?
    .1;
    Ok(tool("sort", &["-u"], &[("LC_ALL", "C")], &names)?.1)
}

fn al_names_are(render: &str, want: &str) -> Result<bool> {
    Ok(al_names(render)?.replace('\n', " ") == format!("{want} "))
}

/// A Rust file above its unit tests.
fn above_the_tests(path: &Path) -> Result<String> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    Ok(tool("sed", &[r"/^#\[cfg(test)\]/,$d"], &[], &text)?.1)
}

/// The orchestrator emits the metric. A histogram's series `<name>_bucket` is emitted by the
/// `# TYPE <name> histogram` of the ports crate.
fn al_emits(name: &str, metrics: &Path, agent: &Path) -> Result<bool> {
    let (file, pattern) = match name.strip_suffix("_bucket") {
        Some(histogram) => (agent, format!("# TYPE {histogram} histogram")),
        None => (metrics, format!("# TYPE {name} (gauge|counter)")),
    };
    has(&above_the_tests(file)?, &pattern)
}

/// There is at least one name, and each but the cluster's is emitted; the ones that are not are said.
fn al_all_emitted(render: &str, metrics: &Path, agent: &Path) -> Result<(bool, String)> {
    let names = al_names(render)?;
    let mut all = names.split_whitespace().next().is_some();
    let mut why = String::new();
    for name in names.split_whitespace() {
        if !CLUSTERS.contains(&name) && !al_emits(name, metrics, agent)? {
            all = false;
            let _ = writeln!(why, "not a metric of metrics.rs: {name}");
        }
    }
    Ok((all, why))
}

/// Like a check, but what is missing is printed.
fn al_check_names(
    plan: &mut Plan,
    name: &'static str,
    spec: Spec,
    metrics: PathBuf,
    agent: PathBuf,
) {
    plan.read(spec, move |sheet, out| {
        let (passed, why) = al_all_emitted(out, &metrics, &agent)?;
        sheet.check(name, passed);
        if !passed {
            println!("{}", why.trim_end_matches('\n'));
        }
        Ok(())
    });
}

/// The label value a rule selects of ours: `state="in_use"` of `db_pool_connections`.
fn al_in_use_emitted(render: &str, metrics: &Path) -> Result<bool> {
    let read = r#"db_pool_connections{state="in_use"}"#;
    Ok(grep(&["-Fq"], read, &al_exprs(render)?)?.0
        && grep(&["-Fq"], r#"state=\"in_use\""#, &above_the_tests(metrics)?)?.0)
}

/// The `expr` block of the rule that holds `selector` holds `threshold` too, and such a rule exists.
///
/// The patterns are given as POSIX character classes (`[(]`, `[.]`), never as backslash escapes:
/// `awk -v` processes escapes, so `\(` arrives as `(`, which is a group in the regex and no longer
/// matches the literal text (the deploy job's three checks failed exactly there). The block, not the
/// line after a selector: `expr: |-` is the renderer's layout of the chart's multi-line expression, and
/// a check on adjacency is a check on whitespace the chart does not decide. On a miss it prints the
/// block it looked at, so a failure says what was rendered.
fn al_threshold(
    render: &str,
    selector: &str,
    threshold: &str,
    rule: &str,
) -> Result<(bool, String)> {
    let program = r#"
    function judge() {
      if (block ~ sel) { seen = 1; if (block ~ thr) hit = 1; last = block }
    }
    /^          expr: \|-/ { inblock = 1; block = ""; next }
    inblock && /^            / { block = block $0 "\n"; next }
    inblock { judge(); inblock = 0 }
    END {
      if (inblock) judge()
      if (!(seen && hit)) { print "  " rule ": the expr block rendered was:"; printf "%s", last }
      exit !(seen && hit)
    }"#;
    awk_with(
        &[("sel", selector), ("thr", threshold), ("rule", rule)],
        program,
        render,
    )
}

/// Like a check, but what was rendered is printed.
fn al_threshold_check(
    plan: &mut Plan,
    name: &'static str,
    spec: Spec,
    selector: &'static str,
    threshold: &'static str,
    rule: &'static str,
) {
    plan.read(spec, move |sheet, out| {
        let (passed, why) = al_threshold(out, selector, threshold, rule)?;
        sheet.check(name, passed);
        if !passed {
            println!("{}", why.trim_end_matches('\n'));
        }
        Ok(())
    });
}

/// What `sed -n <script>` prints, each line followed by a space.
fn sed_lines(text: &str, script: &str) -> Result<String> {
    Ok(tool("sed", &["-n", script], &[], text)?
        .1
        .replace('\n', " "))
}

fn al_alerts(render: &str) -> Result<String> {
    sed_lines(&doc(render, "PrometheusRule", ""), "s/^ *- alert: //p")
}
