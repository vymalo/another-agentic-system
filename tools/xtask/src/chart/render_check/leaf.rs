//! The orchestrator's service account and signing leaf, and the wire of each agent.

use anyhow::Result;

use super::text::{all_in, awk_out, config_of, doc, has, lacks, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    plan.require(spec(&[]));
    plan.check("leaf on (the netcup values): the orchestrator runs as its own service account, never the default, and never automounts the API token", spec(&[]), |out| all_in(out, &["^      automountServiceAccountToken: false$", r#"^      serviceAccountName: "orchestrator"$"#]));
    plan.check("leaf on: the ServiceAccount is made, named as the identity provider's allow-list must name it, with automount off", spec(&[]), |out| all_in(out, &["^kind: ServiceAccount$", r#"^  name: "orchestrator"$"#, "^automountServiceAccountToken: false$"]));
    plan.check("leaf on: ONE projected token for the identity provider's audience, 600 seconds, at the default token path", spec(&[]), |out| all_in(out, &["^        - name: leaf-token$", r#"^                  audience: "another-idp"$"#, "^                  expirationSeconds: 600$", "^                  path: token$", "^              mountPath: /var/run/secrets/another/issuer$"]));
    plan.check(
        "leaf on: the configuration asks the issuer, writes no key and no token path",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^leaf:$",
                    "^  source: issuer$",
                    r#"^  issuerUrl: "http://another-idp.another-idp.svc.cluster.local:8091"$"#,
                    r#"^  issuerAudience: "another-idp"$"#,
                ],
            )
        },
    );
    plan.check(
        "leaf on: the configuration names no key file, no chain file and no token",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "keyFile|chainFile|tokenPath|PRIVATE")
        },
    );
    plan.check(
        "leaf on: the readiness probe is /readyz (503 until the leaf arrives)",
        spec(&[]),
        orch_ready_path,
    );
    plan.require(spec(&[
        "--set",
        "orchestrator.leaf.enabled=false",
        "--set",
        "orchestrator.tasks.baseUrl=",
        "--set",
        "orchestrator.tasks.title.model=",
        "--set",
        "orchestrator.tasks.description.model=",
    ]));
    plan.check(
        "leaf off (default): no leaf token, no leaf in the configuration",
        spec(&[
            "--set",
            "orchestrator.leaf.enabled=false",
            "--set",
            "orchestrator.tasks.baseUrl=",
            "--set",
            "orchestrator.tasks.title.model=",
            "--set",
            "orchestrator.tasks.description.model=",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(lacks(out, "leaf-token|another-idp")? && lacks(cfg, "^leaf:")?)
        },
    );
    plan.check(
        "leaf off: the pod still runs as its own service account",
        spec(&[
            "--set",
            "orchestrator.leaf.enabled=false",
            "--set",
            "orchestrator.tasks.baseUrl=",
            "--set",
            "orchestrator.tasks.title.model=",
            "--set",
            "orchestrator.tasks.description.model=",
        ]),
        |out| {
            all_in(
                out,
                &[
                    r#"^      serviceAccountName: "orchestrator"$"#,
                    "^kind: ServiceAccount$",
                ],
            )
        },
    );
    {
        let values = file("values.yaml");
        plan.plain("values.yaml: orchestrator.leaf.enabled is false by default, and its audience is another-idp", move || { let values = read(&values)?; Ok(grep(&["-qx"], "false", &awk_out("/^orchestrator:/{o=1} o && /^  leaf:/{l=1} l && /^    enabled:/{print $2; exit}", &values)?)?.0 && grep(&["-qx"], "another-idp", &awk_out("/^orchestrator:/{o=1} o && /^  leaf:/{l=1} l && /^    audience:/{print $2; exit}", &values)?)?.0) });
    }
    plan.require(spec(&[
        "--set",
        "orchestrator.serviceAccount.name=aas-orch",
        "--set",
        "orchestrator.serviceAccount.create=false",
        "--set",
        "orchestrator.leaf.audience=idp",
        "--set",
        "orchestrator.leaf.issuerUrl=https://idp.example.svc",
    ]));
    plan.check(
        "leaf: the service account's name, its creation, the audience and the address are settable",
        spec(&[
            "--set",
            "orchestrator.serviceAccount.name=aas-orch",
            "--set",
            "orchestrator.serviceAccount.create=false",
            "--set",
            "orchestrator.leaf.audience=idp",
            "--set",
            "orchestrator.leaf.issuerUrl=https://idp.example.svc",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(has(out, r#"^      serviceAccountName: "aas-orch"$"#)?
                && lacks(out, "^kind: ServiceAccount$")?
                && has(out, r#"^                  audience: "idp"$"#)?
                && has(cfg, r#"^  issuerUrl: "https://idp.example.svc"$"#)?
                && has(cfg, r#"^  issuerAudience: "idp"$"#)?)
        },
    );
    plan.refused_says(
        "orchestrator.leaf.issuerUrl must be the identity provider's in-cluster http(s) address",
        "a leaf with no issuer address",
        spec(&["--set", "orchestrator.leaf.issuerUrl="]),
    );
    plan.refused_says(
        "orchestrator.leaf.issuerUrl must be the identity provider's in-cluster http(s) address",
        "a leaf whose issuer address carries a credential",
        spec(&[
            "--set",
            "orchestrator.leaf.issuerUrl=http://user:pw@idp.svc",
        ]),
    );
    plan.refused_says(
        "orchestrator.leaf.audience must be one word",
        "a leaf with an empty audience",
        spec(&["--set", "orchestrator.leaf.audience="]),
    );
    plan.refused_says(
        "orchestrator.serviceAccount.name must be a DNS-1123 name",
        "an orchestrator service account name that is not a DNS name",
        spec(&["--set", "orchestrator.serviceAccount.name=Not_A_Name"]),
    );
    plan.refused_says(
        "orchestrator.leaf.enabled is false",
        "utility model calls with no leaf to sign them",
        spec(&[
            "--set",
            "orchestrator.leaf.enabled=false",
            "--set",
            "orchestrator.leaf.issuerUrl=",
        ]),
    );
    plan.refused_says(
        "a signing proxy beside the pod",
        "a signing proxy for utility calls (a loopback address)",
        spec(&[
            "--set",
            "orchestrator.tasks.baseUrl=http://127.0.0.1:8090/openai/v1",
        ]),
    );
    plan.refused_says(
        "a signing proxy beside the pod",
        "a signing proxy for utility calls (localhost)",
        spec(&[
            "--set",
            "orchestrator.tasks.baseUrl=http://localhost:8090/openai/v1",
        ]),
    );
    plan.require(spec(&[]));
    plan.check("agents: the chart's own agents are on wire a2a, with their bearer, until their image serves the compact wire", spec(&[]), |out| has(&awk_out("/^  agents.yaml:/{a=1} a", out)?, "^ *wire: a2a$"));
    plan.refused_says(
        "wire must be compact or a2a",
        "an agent on an unknown wire",
        spec(&[
            "--set-json",
            r#"agents=[{"id":"coder","name":"Coder","cardUrl":"http://c/","wire":"smoke"}]"#,
        ]),
    );
    plan.refused_says("tokenEnv applies to wire: a2a only", "a compact agent with a bearer", spec(&["--set-json", r#"agents=[{"id":"coder","name":"Coder","cardUrl":"http://c/","wire":"compact","tokenEnv":"CODER_A2A_TOKEN"}]"#]));
    plan.refused_says("tokenEnv applies to wire: a2a only", "an agent with a bearer and no wire (compact is the default)", spec(&["--set-json", r#"agents=[{"id":"coder","name":"Coder","cardUrl":"http://c/","tokenEnv":"CODER_A2A_TOKEN"}]"#]));
    plan.refused_says(
        "wire compact needs orchestrator.leaf.enabled",
        "a compact agent with no leaf",
        spec(&[
            "--set-json",
            r#"agents=[{"id":"coder","name":"Coder","cardUrl":"http://c/","wire":"compact"}]"#,
            "--set",
            "orchestrator.leaf.enabled=false",
            "--set",
            "orchestrator.tasks.baseUrl=",
            "--set",
            "orchestrator.tasks.title.model=",
            "--set",
            "orchestrator.tasks.description.model=",
            "--set",
            "chat.enabled=false",
        ]),
    );
    plan.accepts(
        "a compact agent with the leaf on and no bearer renders",
        spec(&[
            "--set-json",
            r#"agents=[{"id":"coder","name":"Coder","cardUrl":"http://c/","wire":"compact"}]"#,
            "--set",
            "chat.enabled=false",
        ]),
    );
}

/// The first `path:` of the orchestrator's readiness probe is `/readyz`.
fn orch_ready_path(render: &str) -> Result<bool> {
    let program = "/readinessProbe:/{r=1} r && /path:/{print $2; exit}";
    let path = awk_out(
        program,
        &doc(render, "Deployment", "another-agentic-orchestrator"),
    )?;
    Ok(grep(&["-qx"], "/readyz", &path)?.0)
}
