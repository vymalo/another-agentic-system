//! The BFF-only shape: the web and the edge off.

use super::text::{awk_out, config_of, count, doc, has, lacks, orch_peers, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let bff_values = file("tests/bff-only.values.yaml");
    // A deployment whose own BFF is the only caller of the orchestrator: neither of this chart's public surfaces renders, the
    // orchestrator's policy admits the BFF and nothing else, and the auth configuration is the BFF's token (`sub`, the
    // `orchestrator` audience). Each absence and each refusal below was seen red once (the report of the card).
    plan.require(spec(&["-f", &bff_values]));
    plan.check(
        "bff only: no web Deployment, Service or mobile-app-links ConfigMap renders",
        spec(&["-f", &bff_values]),
        |out| lacks(out, "another-agentic-web"),
    );
    plan.check(
        "bff only: no edge Deployment, ConfigMap or Service renders",
        spec(&["-f", &bff_values]),
        |out| lacks(out, "another-agentic-edge"),
    );
    plan.check(
        "bff only: no oauth2-proxy Deployment or Service renders",
        spec(&["-f", &bff_values]),
        |out| lacks(out, "another-agentic-oauth2-proxy"),
    );
    plan.check(
        "bff only: no Ingress renders",
        spec(&["-f", &bff_values]),
        |out| count(out, "^kind: Ingress$", 0),
    );
    plan.check(
        "bff only: one NetworkPolicy (the orchestrator's)",
        spec(&["-f", &bff_values]),
        |out| count(out, "^kind: NetworkPolicy$", 1),
    );
    plan.check(
        "bff only: one ExternalSecret, the orchestrator's (no oauth2-proxy, chat or redis one)",
        spec(&["-f", &bff_values]),
        |out| count(out, "^kind: ExternalSecret$", 1),
    );
    plan.check(
        "bff only: the orchestrator's policy admits exactly one peer",
        spec(&["-f", &bff_values]),
        |out| Ok(orch_peers(out)? == 1),
    );
    plan.check(
        "bff only: the one peer is the BFF's namespace",
        spec(&["-f", &bff_values]),
        |out| {
            has(
                &doc(out, "NetworkPolicy", "another-agentic-orchestrator"),
                r#"kubernetes.io/metadata.name: "bff""#,
            )
        },
    );
    plan.check(
        "bff only: and the labels of its pods",
        spec(&["-f", &bff_values]),
        |out| {
            has(
                &doc(out, "NetworkPolicy", "another-agentic-orchestrator"),
                "app.kubernetes.io/name: bff",
            )
        },
    );
    plan.check(
        "bff only: the edge is not a peer (its selector is nowhere in the policy)",
        spec(&["-f", &bff_values]),
        |out| {
            lacks(
                &doc(out, "NetworkPolicy", "another-agentic-orchestrator"),
                "app.kubernetes.io/component: edge",
            )
        },
    );
    plan.check(
        "bff only: the chat agent is not a peer",
        spec(&["-f", &bff_values]),
        |out| {
            lacks(
                &doc(out, "NetworkPolicy", "another-agentic-orchestrator"),
                "app.kubernetes.io/component: chat",
            )
        },
    );
    plan.check(
        "bff only: the coder is not a peer (agentCallers is empty)",
        spec(&["-f", &bff_values]),
        |out| {
            lacks(
                &doc(out, "NetworkPolicy", "another-agentic-orchestrator"),
                "app.kubernetes.io/name: coder",
            )
        },
    );
    plan.check(
        "bff only: the user is the BFF token's sub claim",
        spec(&["-f", &bff_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, r#"^    userClaim: "sub"$"#)
        },
    );
    plan.check(
        "bff only: the token's audience names the orchestrator",
        spec(&["-f", &bff_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, "^      - orchestrator$")
        },
    );
    plan.check(
        "bff only: the roles come from agentic_roles",
        spec(&["-f", &bff_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, r#"^    rolesClaim: "agentic_roles"$"#)
        },
    );
    {
        let values = file("values.yaml");
        plan.plain(
            "bff only: values.yaml turns the web and the edge on by default",
            move || {
                let values = read(&values)?;
                Ok(grep(
                    &["-qx"],
                    "  enabled: true",
                    &awk_out(
                        "/^web:/ { w = 1 } w && /^  enabled:/ { print; exit }",
                        &values,
                    )?,
                )?
                .0 && grep(
                    &["-qx"],
                    "  enabled: true",
                    &awk_out(
                        "/^edge:/ { e = 1 } e && /^  enabled:/ { print; exit }",
                        &values,
                    )?,
                )?
                .0)
            },
        );
    }
    // The settings that would point at a component the shape does not render are refused, naming the value.
    plan.refuses(
        "bff only: web.enabled as a string is refused",
        spec(&["--set-string", "web.enabled=false"]),
    );
    plan.refuses(
        "bff only: edge.enabled as a string is refused",
        spec(&["--set-string", "edge.enabled=false"]),
    );
    plan.refuses(
        "bff only: mobile app links with the web off are refused",
        spec(&[
            "--set",
            "web.enabled=false",
            "--set",
            "edge.enabled=false",
            "--set",
            "ingress.enabled=false",
            "--set",
            "mobileAppLinks.enabled=true",
            "--set",
            "networkPolicy.bff.namespace=bff",
            "--set-json",
            r#"networkPolicy.bff.matchLabels={"app.kubernetes.io/name":"bff"}"#,
        ]),
    );
    plan.refuses(
        "bff only: the Ingress with the edge off is refused",
        spec(&[
            "--set",
            "edge.enabled=false",
            "--set",
            "networkPolicy.bff.namespace=bff",
            "--set-json",
            r#"networkPolicy.bff.matchLabels={"app.kubernetes.io/name":"bff"}"#,
        ]),
    );
    plan.refuses(
        "bff only: tokens in the browser with the edge off are refused",
        spec(&[
            "--set",
            "edge.enabled=false",
            "--set",
            "ingress.enabled=false",
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "networkPolicy.bff.namespace=bff",
            "--set-json",
            r#"networkPolicy.bff.matchLabels={"app.kubernetes.io/name":"bff"}"#,
        ]),
    );
    plan.refuses(
        "bff only: the session Redis with the edge off is refused",
        spec(&[
            "--set",
            "edge.enabled=false",
            "--set",
            "ingress.enabled=false",
            "--set",
            "oauth2Proxy.sessionStore=redis",
            "--set",
            "networkPolicy.bff.namespace=bff",
            "--set-json",
            r#"networkPolicy.bff.matchLabels={"app.kubernetes.io/name":"bff"}"#,
        ]),
    );
    plan.refuses("bff only: the policies on, the edge off and no BFF are refused (nobody could call the orchestrator)", spec(&["--set", "edge.enabled=false", "--set", "ingress.enabled=false"]));
    plan.refuses("bff only: a BFF namespace without pod labels is refused (an empty selector admits the namespace)", spec(&["--set", "edge.enabled=false", "--set", "ingress.enabled=false", "--set", "networkPolicy.bff.namespace=bff"]));
    plan.refuses(
        "bff only: BFF pod labels without a namespace are refused",
        spec(&[
            "--set",
            "edge.enabled=false",
            "--set",
            "ingress.enabled=false",
            "--set-json",
            r#"networkPolicy.bff.matchLabels={"app.kubernetes.io/name":"bff"}"#,
        ]),
    );
    plan.accepts(
        "bff only: with the policies off, no BFF is needed",
        spec(&[
            "--set",
            "edge.enabled=false",
            "--set",
            "ingress.enabled=false",
            "--set",
            "networkPolicy.enabled=false",
        ]),
    );
}
