//! Shared projects (`orchestrator.projects`) and the one service that counts their work (`orchestrator.internal.projectReader`).
//!
//! Off by default: no key and no property asked of the AWS secret. On: the service's token as a file of the
//! orchestrator's Secret, never a value of the render, and its pods admitted to the internal port alone.

use super::account_erase::internal_rule_has;
use super::text::{all_in, config_of, count, doc, lacks, plain_secret_in_config};
use super::{Chart, Plan, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let internal = chart.file("tests/internal.values.yaml");
    let blocker = chart.file("tests/blocker.values.yaml");
    let reader = chart.file("tests/project-reader.values.yaml");

    plan.require(spec(&[]));
    plan.check(
        "project reader off (default): no key, property or rule anywhere in the render",
        spec(&[]),
        |out| lacks(out, "projectReader|project-reader|^    projects:"),
    );

    let service = ["-f", internal.as_str(), "-f", reader.as_str()];
    let service_with = |sets: &[&str]| spec(&[&service[..], sets].concat());
    plan.require(spec(&service));
    plan.check(
        "project reader on: server.internal.projectReader is a { file } reference, and no secret is a value",
        spec(&service),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(all_in(
                cfg,
                &[r"^    projectReader: \{ file: /run/secrets/orchestrator/internal-project-reader-token \}$", r"^projects: \{\}$"],
            )? && plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "project reader on: its token comes from its own AWS property and is mounted as a file",
        spec(&service),
        |out| {
            Ok(all_in(
                &doc(out, "ExternalSecret", "another-agentic-orchestrator"),
                &[
                    "^    - secretKey: internal-project-reader-token$",
                    "^        property: internal_project_reader_token$",
                ],
            )? && all_in(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                &[
                    "^              - key: internal-project-reader-token$",
                    "^                path: internal-project-reader-token$",
                ],
            )?)
        },
    );
    plan.check(
        "project reader on: one rule, the internal port's, admits its pods by namespace and labels",
        spec(&service),
        |out| {
            let policy = &doc(out, "NetworkPolicy", "another-agentic-orchestrator");
            let peer =
                r#"kubernetes\.io/metadata\.name: "models"|app\.kubernetes\.io/name: model-gateway"#;
            Ok(count(policy, peer, 2)? && internal_rule_has(policy, "model-gateway"))
        },
    );

    for (words, desc, sets) in [
        (
            "orchestrator.internal.projectReader.enabled must be true or false",
            "a project reader switch that is not a boolean",
            &[
                "--set-string",
                "orchestrator.internal.projectReader.enabled=yes",
            ][..],
        ),
        (
            "orchestrator.internal.projectReader.tokenProperty is required",
            "a project reader without a token property",
            &[
                "--set",
                "orchestrator.internal.projectReader.tokenProperty=",
            ],
        ),
        (
            "orchestrator.internal.projectReader.tokenProperty names a token another caller",
            "a project reader naming the orchestrator's own token",
            &[
                "--set",
                "orchestrator.internal.projectReader.tokenProperty=internal_orchestrator_token",
            ],
        ),
        (
            "orchestrator.internal.projectReader.namespace is required",
            "a project reader without a namespace",
            &["--set", "orchestrator.internal.projectReader.namespace="],
        ),
        (
            "orchestrator.internal.projectReader.matchLabels must be a map",
            "a project reader selector that is a list, not a map",
            &[
                "--set",
                "orchestrator.internal.projectReader.matchLabels={a,b}",
            ],
        ),
    ] {
        plan.refused_says(words, desc, service_with(sets));
    }
    plan.refused_says(
        "orchestrator.internal.projectReader.tokenProperty names a token another caller",
        "a project reader naming the blocker's token",
        service_with(&[
            "-f",
            &blocker,
            "--set",
            "orchestrator.internal.projectReader.tokenProperty=internal_blocker_token",
        ]),
    );
    plan.refused_says(
        "orchestrator.internal.projectReader.enabled needs orchestrator.internal.enabled",
        "a project reader without the internal listener",
        spec(&["-f", &reader]),
    );
    // Without the labels file: a `--set` cannot take a label out of a map that a file filled.
    plan.refused_says(
        "orchestrator.internal.projectReader.matchLabels is required",
        "a project reader without a selector (it would admit the whole namespace)",
        spec(&[
            "-f",
            &internal,
            "--set",
            "orchestrator.internal.projectReader.enabled=true",
            "--set",
            "orchestrator.internal.projectReader.tokenProperty=internal_project_reader_token",
            "--set",
            "orchestrator.internal.projectReader.namespace=models",
            "--set",
            "orchestrator.projects.enabled=true",
        ]),
    );
    plan.refused_says(
        "orchestrator.internal.projectReader.enabled needs orchestrator.projects.enabled",
        "a project reader without shared projects",
        service_with(&["--set", "orchestrator.projects.enabled=false"]),
    );
    plan.refused_says(
        "orchestrator.internal.projectReader.enabled needs auth.userClaim: sub",
        "a project reader with people keyed by e-mail",
        service_with(&["--set", "auth.userClaim=email"]),
    );
    plan.refused_says(
        "orchestrator.projects.enabled must be true or false",
        "a projects switch that is not a boolean",
        spec(&["--set-string", "orchestrator.projects.enabled=yes"]),
    );
}
