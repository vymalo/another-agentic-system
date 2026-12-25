//! The one service through which support staff list the reports on an answer (`orchestrator.internal.reportReader`).
//!
//! Off by default: no key and no property asked of the AWS secret. On: the service's token as a file of the
//! orchestrator's Secret, never a value of the render, and its pods admitted to the internal port alone.

use super::account_erase::internal_rule_has;
use super::text::{all_in, config_of, count, doc, lacks, plain_secret_in_config};
use super::{Chart, Plan, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let internal = chart.file("tests/internal.values.yaml");
    let blocker = chart.file("tests/blocker.values.yaml");
    let reader = chart.file("tests/report-reader.values.yaml");

    plan.require(spec(&[]));
    plan.check(
        "report reader off (default): no key, property or rule anywhere in the render",
        spec(&[]),
        |out| lacks(out, "reportReader|report-reader"),
    );

    let service = ["-f", internal.as_str(), "-f", reader.as_str()];
    let service_with = |sets: &[&str]| spec(&[&service[..], sets].concat());
    plan.require(spec(&service));
    plan.check(
        "report reader on: server.internal.reportReader is a { file } reference, and no secret is a value",
        spec(&service),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(all_in(
                cfg,
                &[r"^    reportReader: \{ file: /run/secrets/orchestrator/internal-report-reader-token \}$"],
            )? && plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "report reader on: its token comes from its own AWS property and is mounted as a file",
        spec(&service),
        |out| {
            Ok(all_in(
                &doc(out, "ExternalSecret", "another-agentic-orchestrator"),
                &[
                    "^    - secretKey: internal-report-reader-token$",
                    "^        property: internal_report_reader_token$",
                ],
            )? && all_in(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                &[
                    "^              - key: internal-report-reader-token$",
                    "^                path: internal-report-reader-token$",
                ],
            )?)
        },
    );
    plan.check(
        "report reader on: one rule, the internal port's, admits its pods by namespace and labels",
        spec(&service),
        |out| {
            let policy = &doc(out, "NetworkPolicy", "another-agentic-orchestrator");
            let peer =
                r#"kubernetes\.io/metadata\.name: "staff"|app\.kubernetes\.io/name: staff-service"#;
            Ok(count(policy, peer, 2)? && internal_rule_has(policy, "staff-service"))
        },
    );

    for (words, desc, sets) in [
        (
            "orchestrator.internal.reportReader.enabled must be true or false",
            "a report reader switch that is not a boolean",
            &[
                "--set-string",
                "orchestrator.internal.reportReader.enabled=yes",
            ][..],
        ),
        (
            "orchestrator.internal.reportReader.tokenProperty is required",
            "a report reader without a token property",
            &["--set", "orchestrator.internal.reportReader.tokenProperty="],
        ),
        (
            "orchestrator.internal.reportReader.tokenProperty names a token another caller",
            "a report reader naming the orchestrator's own token",
            &[
                "--set",
                "orchestrator.internal.reportReader.tokenProperty=internal_orchestrator_token",
            ],
        ),
        (
            "orchestrator.internal.reportReader.namespace is required",
            "a report reader without a namespace",
            &["--set", "orchestrator.internal.reportReader.namespace="],
        ),
        (
            "orchestrator.internal.reportReader.matchLabels must be a map",
            "a report reader selector that is a list, not a map",
            &[
                "--set",
                "orchestrator.internal.reportReader.matchLabels={a,b}",
            ],
        ),
    ] {
        plan.refused_says(words, desc, service_with(sets));
    }
    plan.refused_says(
        "orchestrator.internal.reportReader.tokenProperty names a token another caller",
        "a report reader naming the blocker's token",
        service_with(&[
            "-f",
            &blocker,
            "--set",
            "orchestrator.internal.reportReader.tokenProperty=internal_blocker_token",
        ]),
    );
    plan.refused_says(
        "orchestrator.internal.reportReader.enabled needs orchestrator.internal.enabled",
        "a report reader without the internal listener",
        spec(&["-f", &reader]),
    );
    // Without the labels file: a `--set` cannot take a label out of a map that a file filled.
    plan.refused_says(
        "orchestrator.internal.reportReader.matchLabels is required",
        "a report reader without a selector (it would admit the whole namespace)",
        spec(&[
            "-f",
            &internal,
            "--set",
            "orchestrator.internal.reportReader.enabled=true",
            "--set",
            "orchestrator.internal.reportReader.tokenProperty=internal_report_reader_token",
            "--set",
            "orchestrator.internal.reportReader.namespace=staff",
        ]),
    );
}
