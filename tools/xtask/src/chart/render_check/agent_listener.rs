//! The agents' listener.

use super::policy::{agent_rule_all, api_rule_has, api_rule_lacks, same_objects};
use super::text::{all_in, awk_out, config_of, doc, has, lacks, line_after, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let internal_values = file("tests/internal.values.yaml");
    let bff_values = file("tests/bff-only.values.yaml");
    plan.require(spec(&[]));
    plan.check(
        "agents' listener off by default: no agents port anywhere",
        spec(&[]),
        |out| lacks(out, "name: agents$|port: 8082$|containerPort: 8082$"),
    );
    plan.check(
        "agents' listener off by default: the config has no server.agentListener key",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^  agentListener:$")
        },
    );
    plan.check("agents' listener off by default: the thread tools are on the API port", spec(&[]), |out| { let cfg = &config_of(out, "config.yaml"); has(cfg, r#"^  url: "http://another-agentic-orchestrator\.another-agentic-system\.svc:8080"$"#) });
    plan.check(
        "agents' listener off by default: the chat and the coder reach the API port, as before",
        spec(&[]),
        |out| api_rule_has(out, "app.kubernetes.io/component: chat"),
    );
    {
        let values = file("values.yaml");
        plan.plain("values.yaml: orchestrator.agentListener is off on port 8082 by default", move || { let values = read(&values)?; Ok(grep(&["-qx"], "false 8082", &awk_out("/^  agentListener:/{i=1} i && /^    enabled:/{e=$2} i && /^    port:/{print e, $2; exit}", &values)?)?.0) });
    }
    plan.check(
        "agents' listener off by default: the coder reaches the API port, as before",
        spec(&[]),
        |out| api_rule_has(out, "app.kubernetes.io/name: coder"),
    );
    plan.require(spec(&[
        "--set",
        "orchestrator.agentListener.enabled=true",
        "--set",
        "browser.enabled=true",
    ]));
    plan.check(
        "agents' listener on: the config declares it on its port",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "browser.enabled=true",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &["^  agentListener:$", r#"^    listen: "0\.0\.0\.0:8082"$"#],
            )
        },
    );
    plan.check("agents' listener on: the agents are told the agents' port, at its root", spec(&["--set", "orchestrator.agentListener.enabled=true", "--set", "browser.enabled=true"]), |out| { let cfg = &config_of(out, "config.yaml"); has(cfg, r#"^  url: "http://another-agentic-orchestrator\.another-agentic-system\.svc:8082"$"#) });
    plan.check("agents' listener on: the thread tools accept the agents' port as Host", spec(&["--set", "orchestrator.agentListener.enabled=true", "--set", "browser.enabled=true"]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &[r#"^    - "another-agentic-orchestrator\.another-agentic-system\.svc:8082"$"#, r#"^    - "another-agentic-orchestrator\.another-agentic-system\.svc\.cluster\.local:8082"$"#]) });
    plan.check(
        "agents' listener on: the orchestrator's Service carries the agents port",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "browser.enabled=true",
        ]),
        |out| line_after(out, "^    - name: agents$", 1, "^      port: 8082$"),
    );
    plan.check(
        "agents' listener on: the container declares the port",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "browser.enabled=true",
        ]),
        |out| {
            line_after(
                out,
                "^            - name: agents$",
                1,
                "^              containerPort: 8082$",
            )
        },
    );
    plan.check(
        "agents' listener on: the API port's rule admits the edge",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "browser.enabled=true",
        ]),
        |out| api_rule_has(out, "app.kubernetes.io/component: edge"),
    );
    plan.check(
        "agents' listener on: the API port's rule admits no agent (chat, browser, coder)",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "browser.enabled=true",
        ]),
        |out| {
            api_rule_lacks(
                out,
                "component: chat|component: browser|app.kubernetes.io/name: coder",
            )
        },
    );
    plan.check(
        "agents' listener on: the agents' port's rule admits the chat, the browser and the coder",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "browser.enabled=true",
        ]),
        |out| {
            agent_rule_all(
                out,
                &[
                    "app.kubernetes.io/component: chat",
                    "app.kubernetes.io/component: browser",
                    "app.kubernetes.io/name: coder",
                    "^          port: 8082$",
                ],
            )
        },
    );
    plan.check(
        "agents' listener on: the browser's egress to the orchestrator is the agents' port",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "browser.enabled=true",
        ]),
        |out| {
            has(
                &doc(out, "NetworkPolicy", "another-agentic-browser"),
                "^          port: 8082$",
            )
        },
    );
    plan.require(spec(&["--set", "orchestrator.agentListener.enabled=true"]));
    {
        let agent_listener = file("tests/golden/agent-listener.yaml");
        plan.check("agents' listener on: the Service and the policy are the golden's (tests/golden/agent-listener.yaml)", spec(&["--set", "orchestrator.agentListener.enabled=true"]), move |out| { let agent_listener = read(&agent_listener)?; same_objects(out, &agent_listener) });
    }
    plan.require(spec(&[
        "--set",
        "orchestrator.agentListener.enabled=true",
        "--set",
        "orchestrator.agentListener.port=9100",
        "-f",
        &bff_values,
        "--set",
        "orchestrator.basePath=/chat",
    ]));
    plan.check("agents' listener on another port with a base path: the agents' URL has the port and no base path", spec(&["--set", "orchestrator.agentListener.enabled=true", "--set", "orchestrator.agentListener.port=9100", "-f", &bff_values, "--set", "orchestrator.basePath=/chat"]), |out| { let cfg = &config_of(out, "config.yaml"); has(cfg, r#"^  url: "http://another-agentic-orchestrator\.another-agentic-system\.svc:9100"$"#) });
    plan.check(
        "agents' listener on another port: the Service names it",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "orchestrator.agentListener.port=9100",
            "-f",
            &bff_values,
            "--set",
            "orchestrator.basePath=/chat",
        ]),
        |out| line_after(out, "^    - name: agents$", 1, "^      port: 9100$"),
    );
    plan.require(spec(&[
        "--set",
        "orchestrator.agentListener.enabled=true",
        "--set",
        "networkPolicy.agentCallers[0].namespace=agents-ns",
        "--set",
        r#"networkPolicy.agentCallers[0].matchLabels.app\.kubernetes\.io/component=agent"#,
    ]));
    plan.check(
        "agentCallers: an agent of another namespace is a peer of the agents' port",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "networkPolicy.agentCallers[0].namespace=agents-ns",
            "--set",
            r#"networkPolicy.agentCallers[0].matchLabels.app\.kubernetes\.io/component=agent"#,
        ]),
        |out| {
            agent_rule_all(
                out,
                &[
                    r#"kubernetes.io/metadata.name: "agents-ns""#,
                    "app.kubernetes.io/component: agent$",
                ],
            )
        },
    );
    plan.refused_says(
        "networkPolicy.orchestratorFrom is gone",
        "agents' listener: the key of before",
        spec(&[
            "--set",
            "networkPolicy.orchestratorFrom[0].matchLabels.app=x",
        ]),
    );
    plan.refused_says(
        "orchestrator.agentListener.enabled needs the thread-tools surface",
        "agents' listener: without the thread tools",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "orchestrator.surfaces={agui}",
        ]),
    );
    plan.refused_says(
        "orchestrator.agentListener.port must not be 8080",
        "agents' listener: on the API port",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "orchestrator.agentListener.port=8080",
        ]),
    );
    plan.refused_says(
        "orchestrator.agentListener.port must not be orchestrator.internal.port (8081)",
        "agents' listener: on the run routes' port",
        spec(&[
            "-f",
            &internal_values,
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "orchestrator.agentListener.port=8081",
        ]),
    );
    plan.refused_says(
        "orchestrator.agentListener.port must be a port number from 1 to 65535",
        "agents' listener: a port that is not one",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "orchestrator.agentListener.port=70000",
        ]),
    );
    plan.refused_says(
        "orchestrator.agentListener.enabled must be true or false",
        "agents' listener: a switch that is text",
        spec(&["--set-string", "orchestrator.agentListener.enabled=yes"]),
    );
    plan.refused_says(
        "networkPolicy.agentCallers[0].matchLabels must name at least one label",
        "agentCallers: an empty selector",
        spec(&["--set", "networkPolicy.agentCallers[0].namespace=x"]),
    );
    plan.refused_says(
        "networkPolicy.agentCallers[0].podSelector is not a setting",
        "agentCallers: a raw peer of before",
        spec(&[
            "--set",
            "networkPolicy.agentCallers[0].podSelector.matchLabels.app=x",
            "--set",
            "networkPolicy.agentCallers[0].matchLabels.app=x",
        ]),
    );
    plan.refused_says(
        "networkPolicy.agentCallers[0].namespace must be a Kubernetes namespace name",
        "agentCallers: a namespace that is not one",
        spec(&[
            "--set",
            "networkPolicy.agentCallers[0].namespace=Not_A_Namespace",
            "--set",
            "networkPolicy.agentCallers[0].matchLabels.app=x",
        ]),
    );
    plan.require(spec(&[
        "--set",
        "orchestrator.agentListener.enabled=true",
        "--set",
        "orchestrator.agentListener.tls.secretName=agent-listener-tls",
    ]));
    plan.check(
        "agents' listener with tls: the config names the certificate and the key",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "orchestrator.agentListener.tls.secretName=agent-listener-tls",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^    tls:$",
                    r#"^      certFile: /run/secrets/agent-tls/tls\.crt$"#,
                    r#"^      keyFile: /run/secrets/agent-tls/tls\.key$"#,
                ],
            )
        },
    );
    plan.check("agents' listener with tls: the agents are told https, at the agents' port", spec(&["--set", "orchestrator.agentListener.enabled=true", "--set", "orchestrator.agentListener.tls.secretName=agent-listener-tls"]), |out| { let cfg = &config_of(out, "config.yaml"); has(cfg, r#"^  url: "https://another-agentic-orchestrator\.another-agentic-system\.svc:8082"$"#) });
    plan.check(
        "agents' listener with tls: the pod mounts the Secret read-only",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "orchestrator.agentListener.tls.secretName=agent-listener-tls",
        ]),
        |out| {
            all_in(
                out,
                &[
                    r#"secretName: "agent-listener-tls""#,
                    "^              mountPath: /run/secrets/agent-tls$",
                ],
            )
        },
    );
    plan.require(spec(&["--set", "orchestrator.agentListener.enabled=true"]));
    plan.check(
        "agents' listener without tls: no tls key, no mount, http as before",
        spec(&["--set", "orchestrator.agentListener.enabled=true"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(lacks(cfg, "^    tls:$")?
                && lacks(out, "agent-tls")?
                && has(cfg, r#"^  url: "http://another-agentic-orchestrator"#)?)
        },
    );
    plan.refused_says(
        "orchestrator.agentListener.tls.secretName needs orchestrator.agentListener.enabled: true",
        "agents' listener: a certificate with no listener",
        spec(&[
            "--set",
            "orchestrator.agentListener.tls.secretName=agent-listener-tls",
        ]),
    );
    plan.refused_says(
        "orchestrator.agentListener.tls.secretName must be a text",
        "agents' listener: a certificate name that is not text",
        spec(&[
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set-json",
            "orchestrator.agentListener.tls.secretName=5",
        ]),
    );
}
