//! The kill switch (`orchestrator.killSwitch`) and the one service through which staff block a person
//! (`orchestrator.internal.blocker`).
//!
//! Off by default: no `killSwitch` key and no property asked of the AWS secret. On: the section, and the
//! service's token as a file of the orchestrator's Secret, never a value of the render.

use super::account_erase::internal_rule_has;
use super::text::{all_in, config_of, count, doc, lacks, plain_secret_in_config};
use super::{Chart, Plan, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let internal = chart.file("tests/internal.values.yaml");
    let blocker = chart.file("tests/blocker.values.yaml");

    plan.require(spec(&[]));
    plan.check(
        "kill switch off (default): no section, property or blocker anywhere in the render",
        spec(&[]),
        |out| lacks(out, "killSwitch|blocker"),
    );

    let alone = ["--set", "orchestrator.killSwitch.enabled=true"];
    plan.require(spec(&alone));
    plan.check(
        "kill switch on alone: the section, and no service that blocks",
        spec(&alone),
        |out| {
            Ok(
                all_in(&config_of(out, "config.yaml"), &[r"^killSwitch: \{\}$"])?
                    && lacks(out, "blocker")?,
            )
        },
    );
    plan.check(
        "kill switch on alone: no role gains the right to block",
        spec(&alone),
        |out| lacks(&config_of(out, "config.yaml"), r"person\.block"),
    );
    plan.refused_says(
        "orchestrator.killSwitch.enabled must be true or false",
        "a kill switch that is not a boolean",
        spec(&["--set-string", "orchestrator.killSwitch.enabled=yes"]),
    );

    let service = ["-f", internal.as_str(), "-f", blocker.as_str()];
    let service_with = |sets: &[&str]| spec(&[&service[..], sets].concat());
    plan.require(spec(&service));
    plan.check(
        "blocker on: server.internal.blocker is a { file } reference, and no secret is a value",
        spec(&service),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(all_in(
                cfg,
                &[
                    r"^    blocker: \{ file: /run/secrets/orchestrator/internal-blocker-token \}$",
                    r"^killSwitch: \{\}$",
                ],
            )? && plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "blocker on: its token comes from its own AWS property and is mounted as a file",
        spec(&service),
        |out| {
            Ok(all_in(
                &doc(out, "ExternalSecret", "another-agentic-orchestrator"),
                &[
                    "^    - secretKey: internal-blocker-token$",
                    "^        property: internal_blocker_token$",
                ],
            )? && all_in(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                &[
                    "^              - key: internal-blocker-token$",
                    "^                path: internal-blocker-token$",
                ],
            )?)
        },
    );
    plan.check(
        "blocker on: one rule, the internal port's, admits its pods by namespace and labels",
        spec(&service),
        |out| {
            let policy = &doc(out, "NetworkPolicy", "another-agentic-orchestrator");
            let peer =
                r#"kubernetes\.io/metadata\.name: "staff"|app\.kubernetes\.io/name: staff-service"#;
            Ok(count(policy, peer, 2)? && internal_rule_has(policy, "staff-service"))
        },
    );
    refusals(plan, &internal, &blocker, &service_with);
}

/// What the render refuses, so that no such configuration reaches an orchestrator that exits with 78.
fn refusals(
    plan: &mut Plan,
    internal: &str,
    blocker: &str,
    service_with: &dyn Fn(&[&str]) -> super::Spec,
) {
    for (words, desc, sets) in [
        (
            "orchestrator.internal.blocker.enabled must be true or false",
            "a blocker switch that is not a boolean",
            &["--set-string", "orchestrator.internal.blocker.enabled=yes"][..],
        ),
        (
            "orchestrator.internal.blocker.enabled needs orchestrator.killSwitch.enabled",
            "a blocker without the kill switch",
            &["--set", "orchestrator.killSwitch.enabled=false"],
        ),
        (
            "orchestrator.internal.blocker.enabled needs auth.userClaim: sub",
            "a blocker with an e-mail claim (the service names a person by their sub)",
            &[
                "--set",
                "auth.userClaim=email",
                "--set",
                "orchestrator.internal.injector.enabled=false",
            ],
        ),
        (
            "orchestrator.internal.blocker.tokenProperty is required",
            "a blocker without a token property",
            &["--set", "orchestrator.internal.blocker.tokenProperty="],
        ),
        (
            "orchestrator.internal.blocker.tokenProperty names a token another caller",
            "a blocker naming the orchestrator's own token",
            &[
                "--set",
                "orchestrator.internal.blocker.tokenProperty=internal_orchestrator_token",
            ],
        ),
        (
            "orchestrator.internal.blocker.tokenProperty names a token another caller",
            "a blocker naming an agent's token",
            &[
                "--set",
                "orchestrator.internal.blocker.tokenProperty=internal_coder_token",
            ],
        ),
        (
            "orchestrator.internal.blocker.tokenProperty names a token another caller",
            "a blocker naming the eraser's token",
            &[
                "--set",
                "orchestrator.account.erase.enabled=true",
                "--set",
                "orchestrator.account.erase.pseudonymKeyProperty=account_pseudonym_key",
                "--set",
                "orchestrator.internal.eraser.enabled=true",
                "--set",
                "orchestrator.internal.eraser.tokenProperty=internal_blocker_token",
                "--set",
                "orchestrator.internal.eraser.namespace=identity",
                "--set",
                "orchestrator.internal.eraser.matchLabels.a=b",
            ],
        ),
        (
            "orchestrator.internal.blocker.namespace is required",
            "a blocker without a namespace",
            &["--set", "orchestrator.internal.blocker.namespace="],
        ),
        (
            "orchestrator.internal.blocker.matchLabels must be a map",
            "a blocker selector that is a list, not a map",
            &["--set", "orchestrator.internal.blocker.matchLabels={a,b}"],
        ),
    ] {
        plan.refused_says(words, desc, service_with(sets));
    }
    plan.refused_says(
        "orchestrator.internal.blocker.enabled needs orchestrator.internal.enabled",
        "a blocker without the internal listener",
        spec(&["-f", blocker]),
    );
    // Without the labels file: a `--set` cannot take a label out of a map that a file filled.
    plan.refused_says(
        "orchestrator.internal.blocker.matchLabels is required",
        "a blocker without a selector (it would admit the whole namespace)",
        spec(&[
            "-f",
            internal,
            "--set",
            "orchestrator.killSwitch.enabled=true",
            "--set",
            "orchestrator.internal.blocker.enabled=true",
            "--set",
            "orchestrator.internal.blocker.tokenProperty=internal_blocker_token",
            "--set",
            "orchestrator.internal.blocker.namespace=staff",
        ]),
    );
}
