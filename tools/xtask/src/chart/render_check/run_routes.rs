//! The run routes' internal listener and the operator's pod-minute meter.

use anyhow::Result;

use super::text::{
    all_in, awk_out, config_of, doc, golden_is, has, lacks, line_after, plain_secret_in_config,
    read,
};
use super::{Chart, Plan};
use super::{grep, spec};
use crate::chart::golden::Kind;

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let internal_values = file("tests/internal.values.yaml");
    let meter_values = file("tests/meter.values.yaml");
    plan.require(spec(&[]));
    plan.check(
        "run routes off by default: no internal port anywhere",
        spec(&[]),
        |out| lacks(out, "name: internal|port: 8081|containerPort: 8081"),
    );
    plan.check(
        "run routes off by default: no injector selector",
        spec(&[]),
        |out| lacks(out, "agent-router"),
    );
    plan.check(
        "run routes off by default: the config has no server.internal key",
        spec(&["-f", &file("tests/pooler.values.yaml")]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^  internal:$")
        },
    );
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.internal.enabled is false by default",
            move || {
                let values = read(&values)?;
                Ok(grep(
                    &["-qx"],
                    "false",
                    &awk_out(
                        "/^  internal:/{i=1} i && /^    enabled:/{print $2; exit}",
                        &values,
                    )?,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&["-f", &internal_values]));
    plan.check(
        "run routes on: the orchestrator's Service carries the internal port",
        spec(&["-f", &internal_values]),
        |out| has(out, "^    - name: internal$"),
    );
    plan.check(
        "run routes on: the container declares the port",
        spec(&["-f", &internal_values]),
        |out| {
            line_after(
                out,
                "^            - name: internal$",
                1,
                "^              containerPort: 8081$",
            )
        },
    );
    plan.check(
        "run routes on: the policy admits the injector's namespace and labels",
        spec(&["-f", &internal_values]),
        |out| {
            all_in(
                out,
                &[
                    r#"kubernetes.io/metadata.name: "agent-router""#,
                    "app.kubernetes.io/name: agent-router",
                ],
            )
        },
    );
    plan.check(
        "run routes on: the policy's rule is the internal port",
        spec(&["-f", &internal_values]),
        |out| line_after(out, "^          port: 8081$", 0, "^          port: 8081$"),
    );
    {
        let internal_listener_golden = file("tests/golden/internal-listener.yaml");
        plan.check(
            "run routes on: the Service and the policy are the golden's, byte for byte",
            spec(&["-f", &internal_values]),
            move |out| golden_is(out, Kind::Internal, &internal_listener_golden),
        );
    }
    plan.check("run routes on: the config declares server.internal, its own port and the orchestrator's token as a file", spec(&["-f", &internal_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^  internal:$", r#"^    listen: "0.0.0.0:8081"$"#, r#"^    token: \{ file: /run/secrets/orchestrator/internal-token \}$"#]) });
    plan.check("run routes on: each agent's token is a file too", spec(&["-f", &internal_values]), |out| { let cfg = &config_of(out, "config.yaml"); has(cfg, r#"^      coder: \{ file: "/run/secrets/orchestrator/internal-agent-coder-token" \}$"#) });
    plan.check(
        "run routes on: the orchestrator's Secret carries both tokens, by AWS property",
        spec(&["-f", &internal_values]),
        |out| {
            has(
                &doc(out, "ExternalSecret", "another-agentic-orchestrator"),
                "internal_orchestrator_token",
            )
        },
    );
    plan.check(
        "run routes on: the agent's token is the property named in the values",
        spec(&["-f", &internal_values]),
        |out| {
            has(
                &doc(out, "ExternalSecret", "another-agentic-orchestrator"),
                "internal_coder_token",
            )
        },
    );
    plan.check(
        "run routes on: the pod mounts the tokens where the config reads them",
        spec(&["-f", &internal_values]),
        |out| {
            all_in(
                out,
                &["key: internal-token", "key: internal-agent-coder-token"],
            )
        },
    );
    {
        let caddyfile = file("files/Caddyfile");
        plan.check(
            "the edge lists no /internal path, in the Ingress and the Caddyfile",
            spec(&["-f", &internal_values]),
            move |out| {
                let caddyfile = read(&caddyfile)?;
                edge_lists_no_internal(out, &caddyfile)
            },
        );
    }
    plan.refuses("run routes: an injector without a selector is refused (a policy that admits the whole namespace is worse than none)", spec(&["-f", &internal_values, "--set", "orchestrator.internal.injector.matchLabels=null"]));
    plan.refuses(
        "run routes: an injector without orchestrator.internal.enabled is refused",
        spec(&["--set", "orchestrator.internal.injector.enabled=true"]),
    );
    plan.refuses(
        "run routes: the port may not be 8080",
        spec(&[
            "--set",
            "orchestrator.internal.enabled=true",
            "--set",
            "orchestrator.internal.port=8080",
        ]),
    );
    plan.refuses("run routes: enabled without the orchestrator's token is refused (the bind would answer nobody)", spec(&["--set", "orchestrator.internal.enabled=true"]));
    plan.refuses("run routes: an agent naming the orchestrator's own token is refused (the door would answer it as the orchestrator)", spec(&["-f", &internal_values, "--set", "orchestrator.internal.agents.coder=internal_orchestrator_token"]));
    plan.refuses(
        "run routes: a key that is not an agent id is refused",
        spec(&[
            "-f",
            &internal_values,
            "--set",
            "orchestrator.internal.agents.not_an_id=internal_coder_token",
        ]),
    );
    plan.require(spec(&["-f", &internal_values]));
    plan.check(
        "meter off by default: no meter key, token, mount or selector anywhere",
        spec(&["-f", &internal_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(lacks(cfg, "meter")?
                && lacks(
                    out,
                    "internal-meter-token|internal_meter_token|pod-minute-meter",
                )?)
        },
    );
    {
        let values = file("values.yaml");
        plan.plain("values.yaml: orchestrator.internal.meter.enabled is false by default", move || { let values = read(&values)?; Ok(grep(&["-qx"], "false", &awk_out("/^  internal:/{i=1} i && /^    meter:/{m=1} m && /^      enabled:/{print $2; exit}", &values)?)?.0) });
    }
    plan.require(spec(&["-f", &internal_values, "-f", &meter_values]));
    plan.check(
        "meter on: the config declares server.internal.meter as a { file } reference",
        spec(&["-f", &internal_values, "-f", &meter_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(
                cfg,
                r#"^    meter: \{ file: /run/secrets/orchestrator/internal-meter-token \}$"#,
            )
        },
    );
    plan.check(
        "meter on: the deployment reads the sub, the one claim the account route answers",
        spec(&["-f", &internal_values, "-f", &meter_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, r#"^    userClaim: "sub"$"#)
        },
    );
    plan.check(
        "meter on: the orchestrator's Secret carries the meter's token, by AWS property",
        spec(&["-f", &internal_values, "-f", &meter_values]),
        |out| {
            has(
                &doc(out, "ExternalSecret", "another-agentic-orchestrator"),
                "internal_meter_token",
            )
        },
    );
    plan.check(
        "meter on: the pod mounts the token where the config reads it",
        spec(&["-f", &internal_values, "-f", &meter_values]),
        |out| {
            all_in(
                out,
                &[
                    "^              - key: internal-meter-token$",
                    "^                path: internal-meter-token$",
                ],
            )
        },
    );
    plan.check("meter on: the port admits the meter's pods by namespace and labels, beside the orchestrator's", spec(&["-f", &internal_values, "-f", &meter_values]), |out| all_in(out, &[r#"^              kubernetes.io/metadata.name: "operator"$"#, "^              app.kubernetes.io/name: pod-minute-meter$"]));
    plan.check(
        "meter on: every secret key of the configuration is still a reference",
        spec(&["-f", &internal_values, "-f", &meter_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.refused_says(
        "needs auth.userClaim: sub",
        "a meter with an e-mail claim (the meter is answered the sub, never an e-mail address)",
        spec(&[
            "-f",
            &internal_values,
            "-f",
            &meter_values,
            "--set",
            "auth.userClaim=email",
        ]),
    );
    plan.refused_says(
        "orchestrator.internal.meter.enabled needs orchestrator.internal.enabled",
        "a meter without orchestrator.internal",
        spec(&[
            "--set",
            "orchestrator.internal.meter.enabled=true",
            "--set",
            "auth.userClaim=sub",
            "--set",
            "orchestrator.internal.meter.tokenProperty=internal_meter_token",
            "--set",
            "orchestrator.internal.meter.namespace=operator",
            "--set",
            "orchestrator.internal.meter.matchLabels.a=b",
        ]),
    );
    plan.refused_says(
        "orchestrator.internal.meter.tokenProperty is required",
        "a meter without a token property",
        spec(&[
            "-f",
            &internal_values,
            "-f",
            &meter_values,
            "--set",
            "orchestrator.internal.meter.tokenProperty=",
        ]),
    );
    plan.refused_says("names a token another caller", "a meter naming the orchestrator's own token (the door would answer it as the orchestrator)", spec(&["-f", &internal_values, "-f", &meter_values, "--set", "orchestrator.internal.meter.tokenProperty=internal_orchestrator_token"]));
    plan.refused_says(
        "names a token another caller",
        "a meter naming an agent's token",
        spec(&[
            "-f",
            &internal_values,
            "-f",
            &meter_values,
            "--set",
            "orchestrator.internal.meter.tokenProperty=internal_coder_token",
        ]),
    );
    plan.refused_says(
        "orchestrator.internal.meter.namespace is required",
        "a meter without a namespace",
        spec(&[
            "-f",
            &internal_values,
            "-f",
            &meter_values,
            "--set",
            "orchestrator.internal.meter.namespace=",
        ]),
    );
    plan.refused_says(
        "orchestrator.internal.meter.matchLabels",
        "a meter without a selector (a policy that admits the whole namespace is worse than none)",
        spec(&[
            "-f",
            &internal_values,
            "-f",
            &meter_values,
            "--set",
            "orchestrator.internal.meter.matchLabels=null",
        ]),
    );
    plan.refused_says(
        "orchestrator.internal.meter.matchLabels must be a map",
        "a meter selector that is a list, not a map",
        spec(&[
            "-f",
            &internal_values,
            "-f",
            &meter_values,
            "--set",
            "orchestrator.internal.meter.matchLabels={a,b}",
        ]),
    );
    plan.refused_says(
        "injector.enabled needs auth.userClaim: sub",
        "the injector with an e-mail claim (every lease would be 422 account_not_opaque)",
        spec(&[
            "-f",
            &file("tests/injector.values.yaml"),
            "--set",
            "auth.userClaim=email",
        ]),
    );
    plan.refused_says(
        "orchestrator.internal.injector.enabled needs auth.userClaim: sub",
        "the run routes' injector peer with an e-mail claim",
        spec(&["-f", &internal_values, "--set", "auth.userClaim=email"]),
    );
    plan.refused_says(
        "orchestrator.internal.injector.matchLabels must be a map",
        "an injector selector that is a list, not a map",
        spec(&[
            "-f",
            &internal_values,
            "--set",
            "orchestrator.internal.injector.matchLabels={a,b}",
        ]),
    );
    plan.refused_says(
        "orchestrator.internal.meter.enabled must be true or false",
        "a meter switch that is not a boolean",
        spec(&[
            "-f",
            &internal_values,
            "-f",
            &meter_values,
            "--set",
            "orchestrator.internal.meter.enabled=yes",
        ]),
    );
}

/// The edge's routes name no `/internal` path, in the Ingress of the render and in the Caddyfile.
fn edge_lists_no_internal(render: &str, caddyfile: &str) -> Result<bool> {
    Ok(lacks(&doc(render, "Ingress", ""), "^ *- path: .*internal")?
        && lacks(caddyfile, "/internal")?)
}
