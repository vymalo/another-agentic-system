//! Shared projects (`orchestrator.projects`), the model gateway that counts their work (`orchestrator.projects.gateway`) and the one
//! service that may ask about them (`orchestrator.internal.projectReader`).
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
    gateway(plan, chart);
    line_agent(plan);
}

/// `orchestrator.projects.gateway`: written only when set, and refused where the orchestrator could not call it.
fn gateway(plan: &mut Plan, chart: &Chart) {
    let on = chart.file("tests/projects-gateway.values.yaml");
    let with = |sets: &[&str]| spec(&[&["-f", on.as_str()][..], sets].concat());

    plan.require(spec(&["-f", &on]));
    plan.check(
        "projects gateway on: the section is the value as given, holds no secret, and its CA file is mounted from caBundles",
        spec(&["-f", &on]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(all_in(
                cfg,
                &[
                    "^projects:$",
                    "^  gateway:$",
                    "^    url: https://gateway.example:8443$",
                    "^    audience: gateway.example$",
                    "^    caFile: /etc/orchestrator-ca/gateway/ca.crt$",
                ],
            )? && plain_secret_in_config(cfg)?.is_empty()
                && all_in(
                    &doc(out, "Deployment", "another-agentic-orchestrator"),
                    &[r#"mountPath: "/etc/orchestrator-ca/gateway/ca.crt""#],
                )?)
        },
    );
    for (words, desc, sets) in [
        (
            "orchestrator.projects.gateway.url must be an http:// or https:// URL",
            "a projects gateway address that is neither http nor https",
            &[
                "--set",
                "orchestrator.projects.gateway.url=ftp://gateway.example",
            ][..],
        ),
        (
            "orchestrator.projects.gateway.audience is required",
            "a projects gateway with no audience",
            &["--set", "orchestrator.projects.gateway.audience="],
        ),
        (
            "orchestrator.projects.gateway needs orchestrator.projects.enabled",
            "a projects gateway without shared projects",
            &["--set", "orchestrator.projects.enabled=false"],
        ),
        (
            "orchestrator.projects.gateway needs auth.userClaim: sub",
            "a projects gateway with people keyed by e-mail",
            &["--set", "auth.userClaim=email"],
        ),
        (
            "orchestrator.projects.gateway needs orchestrator.leaf.enabled",
            "a projects gateway with no leaf to sign with",
            &["--set", "orchestrator.leaf.enabled=false"],
        ),
        (
            "orchestrator.projects.gateway.caFile is",
            "a projects gateway CA file that no caBundles entry mounts",
            &["--set-json", "orchestrator.provisioner.caBundles=[]"],
        ),
        (
            "unless orchestrator.ownKeys or orchestrator.projects.gateway names the file",
            "a CA bundle that the projects gateway does not name",
            &["--set", "orchestrator.projects.gateway.caFile=null"],
        ),
    ] {
        plan.refused_says(words, desc, with(sets));
    }
    // Without the values file: its CA bundle would be refused first.
    plan.refused_says(
        "orchestrator.projects.gateway must be a map",
        "a projects gateway that is not a map",
        spec(&[
            "--set",
            "orchestrator.projects.enabled=true",
            "--set",
            "orchestrator.projects.gateway=on",
        ]),
    );
}

/// `orchestrator.projects.lineAgent`: written only when set, and refused where the orchestrator would not start.
fn line_agent(plan: &mut Plan) {
    let projects = "orchestrator.projects.enabled=true";
    let finder = "orchestrator.projects.lineAgent=finder";
    plan.check(
        "the agent of every person's line: the section names it, and nothing else",
        spec(&["--set", projects, "--set", finder]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(all_in(cfg, &["^projects:$", r#"^  lineAgent: "finder"$"#])?
                && lacks(cfg, "^  gateway:|^  documents:")?)
        },
    );
    plan.refused_says(
        "orchestrator.projects.lineAgent needs orchestrator.projects.enabled",
        "a line's agent without shared projects",
        spec(&["--set", finder]),
    );
    plan.refused_says(
        "orchestrator.projects.lineAgent must be an agent id",
        "a line's agent that is no agent id",
        spec(&[
            "--set",
            projects,
            "--set",
            "orchestrator.projects.lineAgent=Not an id",
        ]),
    );
}
