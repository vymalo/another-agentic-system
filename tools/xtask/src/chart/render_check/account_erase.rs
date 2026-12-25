//! Erasing an account (`orchestrator.account.erase`, ADR 0098) and the one service that may ask for it
//! by account id (`orchestrator.internal.eraser`).
//!
//! Off by default: no `account` key and no property asked of the AWS secret (an ExternalSecret that asks
//! for a property the AWS secret lacks stops the whole Secret syncing). On: the section, and the key of
//! the pseudonym as a variable read from the orchestrator's Secret, never a value of the render.

use super::text::{
    all_in, config_of, count, doc, lacks, literal_secret_env, plain_secret_in_config,
};
use super::{Chart, Plan, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let erase = file("tests/account-erase.values.yaml");
    let internal = file("tests/internal.values.yaml");
    let eraser = file("tests/eraser.values.yaml");

    plan.require(spec(&[]));
    plan.check(
        "account erase off (default): no section, property, variable or eraser anywhere in the render",
        spec(&[]),
        |out| {
            lacks(
                out,
                "^    account:|ACCOUNT_PSEUDONYM_KEY|account-pseudonym-key|eraser",
            )
        },
    );

    let on = ["-f", erase.as_str()];
    let on_with = |sets: &[&str]| spec(&[&on[..], sets].concat());
    plan.require(spec(&on));
    plan.check(
        "account erase on: the section names the variable and leaves the orchestrator's defaults alone",
        spec(&on),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(all_in(
                cfg,
                &[
                    "^account:$",
                    "^  erase:$",
                    "^    pseudonymKeyEnv: ACCOUNT_PSEUDONYM_KEY$",
                ],
            )? && lacks(cfg, "keepDays|identityNote")?)
        },
    );
    plan.check(
        "account erase on: the key is read from its AWS property into the orchestrator's Secret",
        spec(&on),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^    - secretKey: account-pseudonym-key$",
                    "^        property: account_pseudonym_key$",
                ],
            )
        },
    );
    plan.check(
        "account erase on: the pod reads the variable from that Secret, never from a literal",
        spec(&on),
        |out| {
            let pod = &doc(out, "Deployment", "another-agentic-orchestrator");
            Ok(all_in(
                pod,
                &[
                    "^            - name: ACCOUNT_PSEUDONYM_KEY$",
                    "^                  key: account-pseudonym-key$",
                ],
            )? && literal_secret_env(out).is_empty())
        },
    );
    plan.check(
        "account erase on: no role gains account.delete, so no person can erase past the operator's own flow",
        spec(&on),
        |out| lacks(&config_of(out, "config.yaml"), r"account\.delete"),
    );
    let filled = [
        "--set",
        "orchestrator.account.erase.keepDays=30",
        "--set",
        "orchestrator.account.erase.identityNote=Delete it at https://id.example.org/account.",
    ];
    plan.require(on_with(&filled));
    plan.check(
        "account erase on, days and note set: written as given",
        on_with(&filled),
        |out| {
            all_in(
                &config_of(out, "config.yaml"),
                &[
                    "^    keepDays: 30$",
                    r#"^    identityNote: "Delete it at https://id\.example\.org/account\."$"#,
                ],
            )
        },
    );
    let refused = |words, desc, sets: &[&str]| (words, desc, on_with(sets));
    for (words, desc, spec) in [
        refused(
            "orchestrator.account.erase.enabled must be true or false",
            "an account erase switch that is not a boolean",
            &["--set-string", "orchestrator.account.erase.enabled=yes"],
        ),
        refused(
            "orchestrator.account.erase needs pseudonymKeyProperty",
            "account erase without the key's property",
            &["--set", "orchestrator.account.erase.pseudonymKeyProperty="],
        ),
        refused(
            "orchestrator.account.erase needs externalSecrets.enabled",
            "account erase without External Secrets",
            &["--set", "externalSecrets.enabled=false"],
        ),
        refused(
            "orchestrator.account.erase.keepDays",
            "account erase that keeps the counts for 0 days",
            &["--set", "orchestrator.account.erase.keepDays=0"],
        ),
        refused(
            "orchestrator.account.erase.keepDays",
            "account erase that keeps the counts for longer than the orchestrator takes",
            &["--set", "orchestrator.account.erase.keepDays=36501"],
        ),
        refused(
            "orchestrator.account.erase.identityNote",
            "an identity note of two lines",
            &["--set", "orchestrator.account.erase.identityNote=a\nb"],
        ),
    ] {
        plan.refused_says(words, desc, spec);
    }

    let service = [
        "-f",
        internal.as_str(),
        "-f",
        erase.as_str(),
        "-f",
        eraser.as_str(),
    ];
    let service_with = |sets: &[&str]| spec(&[&service[..], sets].concat());
    plan.require(spec(&service));
    plan.check(
        "eraser on: server.internal.eraser is a { file } reference, and no secret is a value",
        spec(&service),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(all_in(
                cfg,
                &[r"^    eraser: \{ file: /run/secrets/orchestrator/internal-eraser-token \}$"],
            )? && plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "eraser on: its token comes from its own AWS property and is mounted as a file",
        spec(&service),
        |out| {
            Ok(all_in(
                &doc(out, "ExternalSecret", "another-agentic-orchestrator"),
                &[
                    "^    - secretKey: internal-eraser-token$",
                    "^        property: internal_eraser_token$",
                ],
            )? && all_in(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                &[
                    "^              - key: internal-eraser-token$",
                    "^                path: internal-eraser-token$",
                ],
            )?)
        },
    );
    plan.check(
        "eraser on: one rule, the internal port's, admits its pods by namespace and labels",
        spec(&service),
        |out| {
            let policy = &doc(out, "NetworkPolicy", "another-agentic-orchestrator");
            let peer = r#"kubernetes\.io/metadata\.name: "identity"|app\.kubernetes\.io/name: identity-provider"#;
            Ok(count(policy, peer, 2)? && internal_rule_has(policy, "identity-provider"))
        },
    );
    for (words, desc, sets) in [
        (
            "orchestrator.internal.eraser.enabled must be true or false",
            "an eraser switch that is not a boolean",
            &["--set-string", "orchestrator.internal.eraser.enabled=yes"][..],
        ),
        (
            "orchestrator.internal.eraser.enabled needs orchestrator.account.erase.enabled",
            "an eraser with nothing to erase with",
            &["--set", "orchestrator.account.erase.enabled=false"],
        ),
        (
            "orchestrator.internal.eraser.enabled needs orchestrator.internal.enabled",
            "an eraser without the internal listener",
            &[
                "--set",
                "orchestrator.internal.enabled=false",
                "--set",
                "orchestrator.internal.injector.enabled=false",
            ],
        ),
        (
            "orchestrator.internal.eraser.enabled needs auth.userClaim: sub",
            "an eraser with an e-mail claim (an account id is never an e-mail address)",
            &[
                "--set",
                "auth.userClaim=email",
                "--set",
                "orchestrator.internal.injector.enabled=false",
            ],
        ),
        (
            "orchestrator.internal.eraser.tokenProperty is required",
            "an eraser without a token property",
            &["--set", "orchestrator.internal.eraser.tokenProperty="],
        ),
        (
            "orchestrator.internal.eraser.tokenProperty names a token another caller",
            "an eraser naming the orchestrator's own token",
            &[
                "--set",
                "orchestrator.internal.eraser.tokenProperty=internal_orchestrator_token",
            ],
        ),
        (
            "orchestrator.internal.eraser.tokenProperty names a token another caller",
            "an eraser naming an agent's token",
            &[
                "--set",
                "orchestrator.internal.eraser.tokenProperty=internal_coder_token",
            ],
        ),
        (
            "orchestrator.internal.eraser.tokenProperty names a token another caller",
            "an eraser naming the meter's token",
            &[
                "--set",
                "orchestrator.internal.meter.enabled=true",
                "--set",
                "orchestrator.internal.meter.tokenProperty=internal_eraser_token",
                "--set",
                "orchestrator.internal.meter.namespace=operator",
                "--set",
                "orchestrator.internal.meter.matchLabels.a=b",
            ],
        ),
        (
            "orchestrator.internal.eraser.namespace is required",
            "an eraser without a namespace",
            &["--set", "orchestrator.internal.eraser.namespace="],
        ),
        (
            "orchestrator.internal.eraser.matchLabels must be a map",
            "an eraser selector that is a list, not a map",
            &["--set", "orchestrator.internal.eraser.matchLabels={a,b}"],
        ),
    ] {
        plan.refused_says(words, desc, service_with(sets));
    }
    // Without the labels file: a `--set` cannot take a label out of a map that a file filled.
    plan.refused_says(
        "orchestrator.internal.eraser.matchLabels is required",
        "an eraser without a selector (it would admit the whole namespace)",
        spec(&[
            "-f",
            &internal,
            "-f",
            &erase,
            "--set",
            "orchestrator.internal.eraser.enabled=true",
            "--set",
            "orchestrator.internal.eraser.tokenProperty=internal_eraser_token",
            "--set",
            "orchestrator.internal.eraser.namespace=identity",
        ]),
    );
}

/// Whether the rule of the internal port (8081), and no other rule of the policy, names `label`.
pub(super) fn internal_rule_has(policy: &str, label: &str) -> bool {
    let mut rules = policy.split("\n    - from:").skip(1).peekable();
    rules.peek().is_some() && rules.all(|rule| rule.contains(label) == rule.contains("port: 8081"))
}

#[cfg(test)]
mod tests {
    use super::internal_rule_has;

    #[test]
    fn the_label_must_be_in_the_internal_rule_and_in_no_other() {
        let policy = |api: &str, internal: &str| {
            format!(
                "spec:\n    - from:\n  {api}\n  port: 8080\n    - from:\n  {internal}\n  port: 8081\n"
            )
        };
        assert!(internal_rule_has(&policy("edge", "idp"), "idp"));
        assert!(!internal_rule_has(&policy("idp", "idp"), "idp"));
        assert!(!internal_rule_has(&policy("idp", "own"), "idp"));
        assert!(!internal_rule_has("spec:\n", "idp"));
    }
}
