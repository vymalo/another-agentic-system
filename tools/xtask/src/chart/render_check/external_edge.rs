//! The web behind an external edge (`web.apiOrigin`).

use super::policy::api_rule_lacks;
use super::text::{config_of, count, doc, has, lacks, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let bff_values = file("tests/bff-only.values.yaml");
    let edge_values = file("tests/edge-stamp.values.yaml");
    let ext_values = file("tests/web-external-edge.values.yaml");
    let ext: [&str; 6] = ["-f", &bff_values, "-f", &edge_values, "-f", &ext_values];
    // This chart's edge off, its web on at its own host, the API at another origin whose edge checks the person's DPoP-bound token and
    // stamps the request (`auth.mode: jwt_or_edge`). The web serves the API's origin in /config.json, may connect to it, and admits the
    // deployment's gateway alone; the orchestrator is told the origin the page's proofs are made for.
    plan.require(spec(&[]));
    plan.check(
        "external edge off (default): no web configuration ConfigMap and no /config.json mount",
        spec(&[]),
        |out| {
            Ok(!grep(&["-q"], "another-agentic-web-config", out)?.0
                && !grep(&["-q"], "/srv/config.json", out)?.0)
        },
    );
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: web.apiOrigin and networkPolicy.webCallers are empty by default",
            move || {
                let values = read(&values)?;
                Ok(grep(&["-qx"], r#"  apiOrigin: """#, &values)?.0
                    && grep(&["-qx"], r#"  webCallers: \[\]"#, &values)?.0)
            },
        );
    }
    plan.require(spec(&ext));
    plan.check("external edge: the web, its Service and its policy render; this chart's edge, oauth2-proxy and Ingress do not", spec(&ext), |out| Ok(grep(&["-q"], "^  name: another-agentic-web$", out)?.0 && !grep(&["-q"], "another-agentic-edge", out)?.0 && !grep(&["-q"], "another-agentic-oauth2-proxy", out)?.0 && !grep(&["-q"], "^kind: Ingress$", out)?.0));
    plan.check("external edge: /config.json names the API origin, the issuer, the web's client and scope, and the redirect sign-in, nothing else", spec(&ext), |out| has(&doc(out, "ConfigMap", "another-agentic-web-config"), r#"^    \{"apiOrigin":"https://api\.example\.org","clientId":"another-agentic-web","issuer":"https://auth\.example\.org/realms/example","scope":"openid email profile offline_access","signIn":"redirect"\}$"#));
    plan.check(
        "external edge: the web mounts it over the image's /config.json",
        spec(&ext),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-web"),
                "^              mountPath: /srv/config.json$",
            )
        },
    );
    plan.check(
        "external edge: ... from the ConfigMap another-agentic-web-config",
        spec(&ext),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-web"),
                "^            name: another-agentic-web-config$",
            )
        },
    );
    plan.check(
        "external edge: ... and a new value rolls the pods (checksum/config)",
        spec(&ext),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-web"),
                "checksum/config: [0-9a-f]{64}$",
            )
        },
    );
    plan.check(
        "external edge: the web may connect to the issuer's origin and the API's, nothing else",
        spec(&ext),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-web"),
                r#"^              value: "https://auth\.example\.org https://api\.example\.org"$"#,
            )
        },
    );
    plan.check("external edge: the orchestrator verifies no DPoP proof itself (no auth.dpop, no auth.browser): the external edge does", spec(&ext), |out| { let cfg = &config_of(out, "config.yaml"); lacks(cfg, "^  (dpop|browser):") });
    plan.check(
        "external edge: the stamp of the platform's edge is read (jwt_or_edge)",
        spec(&ext),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, "^  mode: jwt_or_edge$")
        },
    );
    plan.check("external edge: the page's own host is the public URL", spec(&ext), |out| { let cfg = &config_of(out, "config.yaml"); has(cfg, r#"^    publicUrl: "https://chat\.example\.org"$|^  publicUrl: "https://chat\.example\.org"$"#) });
    plan.check(
        "external edge: the web's policy admits the gateway's namespace",
        spec(&ext),
        |out| {
            has(
                &doc(out, "NetworkPolicy", "another-agentic-web"),
                r#"kubernetes.io/metadata.name: "gateway-system""#,
            )
        },
    );
    plan.check(
        "external edge: ... and the labels of its pods",
        spec(&ext),
        |out| {
            has(
                &doc(out, "NetworkPolicy", "another-agentic-web"),
                "gateway.envoyproxy.io/owning-gateway-name: example$",
            )
        },
    );
    plan.check("external edge: ... on the web's port", spec(&ext), |out| {
        has(
            &doc(out, "NetworkPolicy", "another-agentic-web"),
            "^          port: 3000$",
        )
    });
    plan.check(
        "external edge: ... and nothing else: no empty from, no other peer",
        spec(&ext),
        |out| {
            count(
                &doc(out, "NetworkPolicy", "another-agentic-web"),
                "^        - (namespaceSelector|podSelector|ipBlock):",
                1,
            )
        },
    );
    plan.check(
        "external edge: the orchestrator's API port still admits the platform's edge alone",
        spec(&ext),
        |out| api_rule_lacks(out, "gateway-system"),
    );
    plan.refused_says(
        "web.apiOrigin needs edge.enabled: false",
        "external edge: with this chart's edge on",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "web.apiOrigin=https://api.example.org",
        ]),
    );
    plan.refused_says(
        "web.apiOrigin needs auth.browser.enabled: true",
        "external edge: without tokens in the browser",
        spec(&[&ext[..], &["--set", "auth.browser.enabled=false"][..]].concat()),
    );
    plan.refused_says(
        "web.apiOrigin needs auth.mode jwt_or_edge or edge, got jwt",
        "external edge: a token mode, where the orchestrator would verify the proofs",
        spec(&[&ext[..], &["--set", "auth.mode=jwt"][..]].concat()),
    );
    plan.accepts("external edge: several orchestrator processes are fine (the edge claims each proof once, in its store)", spec(&[&ext[..], &["--set", "orchestrator.replicas=2", "--set", "orchestrator.artifacts.store=s3", "--set", "orchestrator.artifacts.s3.bucket=artifacts", "--set", "orchestrator.artifacts.s3.region=eu-1", "--set", "orchestrator.artifacts.s3.endpoint=https://s3.example.org"][..]].concat()));
    plan.refused_says(
        "needs auth.browser.enabled: false (or web.apiOrigin",
        "browser on: several orchestrator processes, which would each accept a replayed proof",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.replicas=2",
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=artifacts",
            "--set",
            "orchestrator.artifacts.s3.region=eu-1",
            "--set",
            "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
        ]),
    );
    plan.refused_says(
        "web.apiOrigin needs web.enabled: true",
        "external edge: with the web off",
        spec(&[&ext[..], &["--set", "web.enabled=false"][..]].concat()),
    );
    plan.refused_says(
        "web.apiOrigin must be an https origin in its normal form",
        "external edge: an http origin",
        spec(
            &[
                &ext[..],
                &["--set", "web.apiOrigin=http://api.example.org"][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "web.apiOrigin must be an https origin in its normal form",
        "external edge: an origin with a path",
        spec(
            &[
                &ext[..],
                &["--set", "web.apiOrigin=https://api.example.org/rpc"][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "web.apiOrigin must be an https origin in its normal form",
        "external edge: a second origin in the value (it goes into the policy header)",
        spec(
            &[
                &ext[..],
                &[
                    "--set",
                    "web.apiOrigin=https://api.example.org https://evil.example",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "names https's default port",
        "external edge: the default port",
        spec(
            &[
                &ext[..],
                &["--set", "web.apiOrigin=https://api.example.org:443"][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "web.apiOrigin with networkPolicy.enabled needs networkPolicy.webCallers",
        "external edge: no caller of the web named",
        spec(&[&ext[..], &["--set", "networkPolicy.webCallers=null"][..]].concat()),
    );
    plan.refused_says(
        "networkPolicy.webCallers[0].matchLabels must be a map of labels",
        "external edge: a caller of the web with no pod labels",
        spec(
            &[
                &ext[..],
                &[
                    "--set-json",
                    r#"networkPolicy.webCallers=[{"namespace":"gateway-system"}]"#,
                ][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "networkPolicy.webCallers[0].namespace must be a Kubernetes namespace name",
        "external edge: a caller of the web with no namespace",
        spec(
            &[
                &ext[..],
                &[
                    "--set-json",
                    r#"networkPolicy.webCallers=[{"matchLabels":{"app":"gw"}}]"#,
                ][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says("networkPolicy.webCallers needs web.apiOrigin", "external edge: callers of the web without it", spec(&["--set-json", r#"networkPolicy.webCallers=[{"namespace":"gateway-system","matchLabels":{"app":"gw"}}]"#]));
    plan.refused_says(
        "edge.enabled: false needs auth.browser.enabled: false, or web.apiOrigin",
        "external edge: tokens in the browser with the edge off and no API origin",
        spec(&[
            "-f",
            &bff_values,
            "--set",
            "web.enabled=true",
            "--set",
            "auth.browser.enabled=true",
        ]),
    );
    // The web on with this chart's edge off and no caller of it: its policy admits nothing (`ingress: []`), never every source.
    plan.require(spec(&["-f", &bff_values, "--set", "web.enabled=true"]));
    plan.check(
        "web with the edge off and no web.apiOrigin: the web's policy admits no pod (ingress: [])",
        spec(&["-f", &bff_values, "--set", "web.enabled=true"]),
        |out| {
            has(
                &doc(out, "NetworkPolicy", "another-agentic-web"),
                r#"^  ingress: \[\]$"#,
            )
        },
    );
    plan.check(
        "web with the edge off and no web.apiOrigin: ... and has no rule with an empty from",
        spec(&["-f", &bff_values, "--set", "web.enabled=true"]),
        |out| lacks(&doc(out, "NetworkPolicy", "another-agentic-web"), "from:"),
    );
}
