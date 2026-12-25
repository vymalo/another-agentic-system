//! The sign-up gate (`orchestrator.signup`) and the hook it asks.
//!
//! Off by default: no `signup` key and no property asked of the AWS secret (an ExternalSecret that asks
//! for a property the AWS secret lacks stops the whole Secret syncing). On: the section, and the hook's
//! secret as a file of the orchestrator's Secret, never a value of the render.

use super::text::{all_in, config_of, doc, lacks, plain_secret_in_config};
use super::{Chart, Plan, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let gate = chart.file("tests/signup.values.yaml");

    plan.require(spec(&[]));
    plan.check(
        "sign-up gate off (default): no section and no property anywhere in the render",
        spec(&[]),
        |out| lacks(out, "^    signup:|signup-hook|signup_hook"),
    );

    let on = ["-f", gate.as_str()];
    let on_with = |sets: &[&str]| spec(&[&on[..], sets].concat());
    plan.require(spec(&on));
    plan.check(
        "sign-up gate on: the section names the mode and the hook, and leaves the orchestrator's defaults alone",
        spec(&on),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(all_in(
                cfg,
                &[
                    "^signup:$",
                    "^  mode: verify$",
                    r#"^    url: "https://verify\.example\.org/first-run"$"#,
                    r"^    secret: \{ file: /run/secrets/orchestrator/signup-hook-secret \}$",
                ],
            )? && lacks(cfg, "inviteDays|timeoutMs")?
                && plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "sign-up gate on: the hook's secret comes from its own AWS property and is mounted as a file",
        spec(&on),
        |out| {
            Ok(all_in(
                &doc(out, "ExternalSecret", "another-agentic-orchestrator"),
                &[
                    "^    - secretKey: signup-hook-secret$",
                    "^        property: signup_hook_secret$",
                ],
            )? && all_in(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                &[
                    "^              - key: signup-hook-secret$",
                    "^                path: signup-hook-secret$",
                ],
            )?)
        },
    );
    let timeout = ["--set", "orchestrator.signup.hook.timeoutMs=5000"];
    plan.require(on_with(&timeout));
    plan.check(
        "sign-up gate on, the hook's time set: written as given",
        on_with(&timeout),
        |out| all_in(&config_of(out, "config.yaml"), &["^    timeoutMs: 5000$"]),
    );
    let invite = [
        "--set",
        "orchestrator.signup.enabled=true",
        "--set",
        "orchestrator.signup.mode=invite_only",
        "--set",
        "orchestrator.signup.inviteDays=30",
    ];
    plan.require(spec(&invite));
    plan.check(
        "invite_only without a hook: the section alone, and no property asked",
        spec(&invite),
        |out| {
            Ok(all_in(
                &config_of(out, "config.yaml"),
                &["^signup:$", "^  mode: invite_only$", "^  inviteDays: 30$"],
            )? && lacks(out, "signup-hook|signup_hook")?)
        },
    );
    refusals(plan, &on_with);
}

/// What the render refuses, so that no such configuration reaches an orchestrator that exits with 78.
fn refusals(plan: &mut Plan, on_with: &dyn Fn(&[&str]) -> super::Spec) {
    for (words, desc, sets) in [
        (
            "orchestrator.signup.enabled must be true or false",
            "a sign-up switch that is not a boolean",
            &["--set-string", "orchestrator.signup.enabled=yes"][..],
        ),
        (
            "orchestrator.signup.mode must be verify or invite_only",
            "a sign-up mode nobody knows",
            &["--set", "orchestrator.signup.mode=open"],
        ),
        (
            "orchestrator.signup.mode verify needs orchestrator.signup.hook.url",
            "verify without a hook",
            &["--set", "orchestrator.signup.hook.url="],
        ),
        (
            "orchestrator.signup.mode invite_only needs people named by their e-mail address",
            "invite_only with people known by their sub",
            &[
                "--set",
                "orchestrator.signup.mode=invite_only",
                "--set",
                "auth.userClaim=sub",
            ],
        ),
        (
            "orchestrator.signup.hook.url must be an https URL",
            "a hook over http",
            &[
                "--set",
                "orchestrator.signup.hook.url=http://verify.example.org",
            ],
        ),
        (
            "orchestrator.signup.hook.url must be an https URL",
            "a hook with a password in its URL",
            &[
                "--set",
                "orchestrator.signup.hook.url=https://a:b@verify.example.org/",
            ],
        ),
        (
            "orchestrator.signup.hook needs externalSecrets.enabled",
            "a hook without External Secrets",
            &["--set", "externalSecrets.enabled=false"],
        ),
        (
            "orchestrator.signup.hook needs secretProperty",
            "a hook without the secret's property",
            &["--set", "orchestrator.signup.hook.secretProperty="],
        ),
        (
            "orchestrator.signup.hook.timeoutMs",
            "a hook that may take a minute",
            &["--set", "orchestrator.signup.hook.timeoutMs=60000"],
        ),
        (
            "orchestrator.signup.inviteDays",
            "invitations that last a year",
            &["--set", "orchestrator.signup.inviteDays=365"],
        ),
    ] {
        plan.refused_says(words, desc, on_with(sets));
    }
}
