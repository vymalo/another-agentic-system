//! `orchestrator.basePath` and `networkPolicy.callers`.

use super::text::{config_of, doc, has, lacks, line_after, matching, orch_peers, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let bff_values = file("tests/bff-only.values.yaml");
    // `/` by default: no `basePath` key, and the thread-tools URL of before. Another path: the key, the thread-tools URL under it, and
    // the probes still at the root. Only with the edge off (this chart's edge and web call the root), and only a path the router can nest.
    plan.require(spec(&[]));
    plan.check(
        "base path (default): the configuration has no basePath key",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^  basePath:")
        },
    );
    plan.check("base path (default): the thread-tools URL is the orchestrator's root", spec(&[]), |out| { let cfg = &config_of(out, "config.yaml"); has(cfg, r#"^  url: "http://another-agentic-orchestrator\.another-agentic-system\.svc:8080"$"#) });
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.basePath is / by default",
            move || {
                let values = read(&values)?;
                Ok(grep(&["-qx"], "  basePath: /", &values)?.0)
            },
        );
    }
    plan.require(spec(&[
        "-f",
        &bff_values,
        "--set",
        "orchestrator.basePath=/chat/v1",
    ]));
    plan.check(
        "base path /chat/v1: the configuration names it (server.basePath)",
        spec(&["-f", &bff_values, "--set", "orchestrator.basePath=/chat/v1"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, r#"^  basePath: "/chat/v1"$"#)
        },
    );
    plan.check("base path /chat/v1: the agents reach the thread tools under it", spec(&["-f", &bff_values, "--set", "orchestrator.basePath=/chat/v1"]), |out| { let cfg = &config_of(out, "config.yaml"); has(cfg, r#"^  url: "http://another-agentic-orchestrator\.another-agentic-system\.svc:8080/chat/v1"$"#) });
    plan.check(
        "base path /chat/v1: the probes stay at the root",
        spec(&["-f", &bff_values, "--set", "orchestrator.basePath=/chat/v1"]),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "^ +path: /healthz$",
            )
        },
    );
    plan.check(
        "base path /chat/v1: ... and the readiness probe too",
        spec(&["-f", &bff_values, "--set", "orchestrator.basePath=/chat/v1"]),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "^ +path: /readyz$",
            )
        },
    );
    plan.check(
        "base path /chat/v1: ... and none is under the base path",
        spec(&["-f", &bff_values, "--set", "orchestrator.basePath=/chat/v1"]),
        |out| {
            lacks(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "^ +path: /chat/v1",
            )
        },
    );
    // `grep -c` of nothing is 0, so a render that fails passes too.
    plan.runs(
        "base path /: the same render as the default (no key)",
        vec![spec(&[
            "-f",
            &bff_values,
            "--set",
            "orchestrator.basePath=/",
        ])],
        |r| Ok(matching(&r[0].out, "^      basePath:")? == 0),
    );
    plan.refused_saying(
        "orchestrator.basePath other than / needs edge.enabled: false",
        "a base path with the edge on (its routes call the root)",
        spec(&["--set", "orchestrator.basePath=/chat"]),
    );
    plan.refused_saying(
        "orchestrator.basePath must be / or a path",
        "the base path 'chat' (not a path the router nests)",
        spec(&[
            "-f",
            &bff_values,
            "--set-string",
            "orchestrator.basePath=chat",
        ]),
    );
    plan.refused_saying(
        "orchestrator.basePath must be / or a path",
        "the base path '/chat/' (not a path the router nests)",
        spec(&[
            "-f",
            &bff_values,
            "--set-string",
            "orchestrator.basePath=/chat/",
        ]),
    );
    plan.refused_saying(
        "orchestrator.basePath must be / or a path",
        "the base path '//chat' (not a path the router nests)",
        spec(&[
            "-f",
            &bff_values,
            "--set-string",
            "orchestrator.basePath=//chat",
        ]),
    );
    plan.refused_saying(
        "orchestrator.basePath must be / or a path",
        "the base path '/ch at' (not a path the router nests)",
        spec(&[
            "-f",
            &bff_values,
            "--set-string",
            "orchestrator.basePath=/ch at",
        ]),
    );
    plan.refused_saying(
        "orchestrator.basePath must be / or a path",
        "the base path '/chat?x' (not a path the router nests)",
        spec(&[
            "-f",
            &bff_values,
            "--set-string",
            "orchestrator.basePath=/chat?x",
        ]),
    );
    plan.refused_saying(
        "orchestrator.basePath must be / or a path",
        "the base path '/ch%61t' (not a path the router nests)",
        spec(&[
            "-f",
            &bff_values,
            "--set-string",
            "orchestrator.basePath=/ch%61t",
        ]),
    );
    plan.refused_saying(
        "orchestrator.basePath must be a string",
        "a base path that is not a string",
        spec(&["-f", &bff_values, "--set", "orchestrator.basePath=1"]),
    );
    // `networkPolicy.callers`: callers of the API port by any name, each a namespace and pod labels, beside or instead of `bff`. Empty by
    // default, so every render above (and `bff` alone) is unchanged; with the edge off, `bff` or one caller is required.
    plan.require(spec(&["-f", &bff_values, "--set-json", r#"networkPolicy.bff={"namespace":"","matchLabels":{}}"#, "--set-json", r#"networkPolicy.callers=[{"namespace":"platform-edge","matchLabels":{"app.kubernetes.io/name":"edge"}}]"#]));
    plan.check("callers: with no bff, the orchestrator's policy admits exactly the one caller", spec(&["-f", &bff_values, "--set-json", r#"networkPolicy.bff={"namespace":"","matchLabels":{}}"#, "--set-json", r#"networkPolicy.callers=[{"namespace":"platform-edge","matchLabels":{"app.kubernetes.io/name":"edge"}}]"#]), |out| Ok(orch_peers(out)? == 1));
    plan.check("callers: the caller's namespace and pod labels are its peer", spec(&["-f", &bff_values, "--set-json", r#"networkPolicy.bff={"namespace":"","matchLabels":{}}"#, "--set-json", r#"networkPolicy.callers=[{"namespace":"platform-edge","matchLabels":{"app.kubernetes.io/name":"edge"}}]"#]), |out| line_after(out, r#"kubernetes.io/metadata.name: "platform-edge"$"#, 3, "^              app.kubernetes.io/name: edge$"));
    plan.check("callers: the BFF is not a peer", spec(&["-f", &bff_values, "--set-json", r#"networkPolicy.bff={"namespace":"","matchLabels":{}}"#, "--set-json", r#"networkPolicy.callers=[{"namespace":"platform-edge","matchLabels":{"app.kubernetes.io/name":"edge"}}]"#]), |out| lacks(&doc(out, "NetworkPolicy", "another-agentic-orchestrator"), r#"kubernetes.io/metadata.name: "bff""#));
    plan.require(spec(&["-f", &bff_values, "--set-json", r#"networkPolicy.callers=[{"namespace":"platform-edge","matchLabels":{"app.kubernetes.io/name":"edge"}}]"#]));
    plan.check("callers: beside bff, the policy admits both", spec(&["-f", &bff_values, "--set-json", r#"networkPolicy.callers=[{"namespace":"platform-edge","matchLabels":{"app.kubernetes.io/name":"edge"}}]"#]), |out| Ok(orch_peers(out)? == 2));
    plan.check("callers: bff still renders with a caller beside it", spec(&["-f", &bff_values, "--set-json", r#"networkPolicy.callers=[{"namespace":"platform-edge","matchLabels":{"app.kubernetes.io/name":"edge"}}]"#]), |out| has(&doc(out, "NetworkPolicy", "another-agentic-orchestrator"), r#"kubernetes.io/metadata.name: "bff""#));
    plan.require(spec(&["--set-json", r#"networkPolicy.callers=[{"namespace":"platform-edge","matchLabels":{"app.kubernetes.io/name":"edge"}}]"#]));
    plan.check("callers: with the edge on, the caller is one more peer", spec(&["--set-json", r#"networkPolicy.callers=[{"namespace":"platform-edge","matchLabels":{"app.kubernetes.io/name":"edge"}}]"#]), |out| has(&doc(out, "NetworkPolicy", "another-agentic-orchestrator"), r#"kubernetes.io/metadata.name: "platform-edge""#));
    plan.refused_says(
        "needs networkPolicy.bff or networkPolicy.callers",
        "callers: the edge off with neither bff nor a caller",
        spec(&[
            "-f",
            &bff_values,
            "--set-json",
            r#"networkPolicy.bff={"namespace":"","matchLabels":{}}"#,
        ]),
    );
    plan.refused_says(
        "networkPolicy.callers[0].matchLabels must be a map of labels",
        "callers: a caller with no pod labels",
        spec(&[
            "--set-json",
            r#"networkPolicy.callers=[{"namespace":"platform-edge"}]"#,
        ]),
    );
    plan.refused_says(
        "networkPolicy.callers[0].namespace must be a Kubernetes namespace name",
        "callers: a caller with no namespace",
        spec(&[
            "--set-json",
            r#"networkPolicy.callers=[{"matchLabels":{"app":"edge"}}]"#,
        ]),
    );
    plan.refused_says(
        "networkPolicy.callers must be a list",
        "callers: a map instead of a list",
        spec(&[
            "--set-json",
            r#"networkPolicy.callers={"namespace":"platform-edge"}"#,
        ]),
    );
}
