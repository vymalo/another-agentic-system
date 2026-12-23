//! The browser agent (ADR 0057): `browser.enabled`, off by default.

use anyhow::{Context, Result};

use super::text::{
    all_in, awk_out, config_of, count, doc, has, images_ok, lacks, literal_secret_env,
};
use super::{Chart, Plan};
use super::{grep, spec};
use crate::util::root;

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let br_values = file("tests/browser.values.yaml");
    let ws_values = file("tests/web-search.values.yaml");
    plan.require(spec(&[]));
    plan.check("browser agent off: nothing of it is rendered (no pod, Service, policy, Secret, sidecar or token)", spec(&[]), |out| { lacks(out, "another-agentic-browser|obscura|BROWSER_A2A_TOKEN|browser_a2a_token") });
    plan.check(
        "browser agent off: the agents file does not list it",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "agents.yaml");
            lacks(cfg, "id: browser")
        },
    );
    plan.check("browser agent off: no pod may call a plain-http remote sub-agent (no A2A_ALLOW_INSECURE_REMOTES)", spec(&[]), |out| { lacks(out, "A2A_ALLOW_INSECURE_REMOTES") });
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: browser.chatSubagent is false by default",
            move || {
                let values = std::fs::read_to_string(&values).context("read values.yaml")?;
                Ok(awk_out(
                    r#"/^browser:/{m=1} m && /^  chatSubagent:/{print $2; exit}"#,
                    &values,
                )?
                .lines()
                .any(|l| l == "false"))
            },
        );
    }
    {
        let values = file("values.yaml");
        plan.plain("values.yaml pins obscura by tag and digest", move || { let values = std::fs::read_to_string(&values).context("read values.yaml")?; has(&values, "^      digest: sha256:772cf3bada266e81bc0fae0304074f4971a551e3766f412417f006273e202f0e$") });
    }
    plan.require(spec(&["-f", &br_values]));
    plan.check("browser agent on: six Deployments, six Services, six NetworkPolicies, five ExternalSecrets, still no Secret", spec(&["-f", &br_values]), |out| { Ok(count(out, "^kind: Deployment$", 6)? && count(out, "^kind: Service$", 6)? && count(out, "^kind: NetworkPolicy$", 6)? && count(out, "^kind: ExternalSecret$", 5)? && lacks(out, "^kind: Secret$")?) });
    plan.check(
        "browser agent on: every image is ours by commit or a tag with a digest",
        spec(&["-f", &br_values]),
        images_ok,
    );
    plan.check("browser agent on: obscura by tag and digest, the agent the chart's adam image", spec(&["-f", &br_values]), |out| { Ok(grep(&["-Fq"], &format!("image: \"{OBSCURA_IMAGE}\""), out)?.0 && count(out, r#"^ *image: "ghcr.io/vymalo/another-adam-rs/coder:sha-[0-9a-f]{7}@sha256:"#, 2)?) });
    plan.check(
        "browser agent on: no secret-named variable has a literal value",
        spec(&["-f", &br_values]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check(
        "browser agent on: one replica, Recreate (never two browsers on one database)",
        spec(&["-f", &br_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-browser");
            all_in(sec, &["^  replicas: 1$", "^    type: Recreate$"])
        },
    );
    plan.check("browser agent on: obscura is a native sidecar serving MCP on the loopback, no CDP, no stealth, no private network", spec(&["-f", &br_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-browser"); Ok(has(sec, "^          restartPolicy: Always$")? && grep(&["-Fq"], r#"args: ["mcp", "--http", "--host", "127.0.0.1", "--port", "9223"]"#, sec)?.0 && lacks(out, r#"--stealth|--allow-private-network|ALLOW_PRIVATE_NETWORK|"serve""#)?) });
    plan.check("browser agent on: obscura runs as 65532, read-only root, no escalation, every capability dropped", spec(&["-f", &br_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-browser"); Ok(has(&init_containers(sec)?, "runAsUser: 65532$")? && has(&init_containers(sec)?, "readOnlyRootFilesystem: true$")? && has(&init_containers(sec)?, "allowPrivilegeEscalation: false$")? && grep(&["-Fq"], r#"drop: ["ALL"]"#, &init_containers(sec)?)?.0) });
    plan.check("browser agent on: the agent runs as 10001, adam-agent, one worker, no service account token", spec(&["-f", &br_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-browser"); all_in(sec, &["runAsUser: 10001$", r#"command: \["tini", "--", "adam-agent"\]"#, "- name: WORKERS$", r#"value: "1"$"#, "automountServiceAccountToken: false$"]) });
    plan.check("browser agent on: the sidecar's bearer comes from the browser's Secret, to both containers", spec(&["-f", &br_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-browser"); Ok(count(sec, "key: OBSCURA_MCP_TOKEN$", 2)? && has(sec, "name: another-agentic-browser$")?) });
    plan.check(
        "browser agent on: its runs are in the chat agent's database (the agent role's Secret)",
        spec(&["-f", &br_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-browser");
            all_in(sec, &["name: another-agentic-db-agent$", "key: uri$"])
        },
    );
    plan.check(
        "browser agent on: the card is the Service",
        spec(&["-f", &br_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-browser");
            all_in(
                sec,
                &[r#"value: "http://another-agentic-browser.another-agentic-system.svc:8080/"$"#],
            )
        },
    );
    plan.check("browser agent on: startup and liveness on the agent's port, readiness on the agent's and the browser's", spec(&["-f", &br_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-browser"); all_in(sec, &["startupProbe:$", "livenessProbe:$", "exec 3<>/dev/tcp/127.0.0.1/8080 && exec 4<>/dev/tcp/127.0.0.1/9223"]) });
    plan.check(
        "browser agent on: requests and memory limits for both containers",
        spec(&["-f", &br_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-browser");
            Ok(count(sec, "^ +requests:$", 2)? && count(sec, "^ +limits:$", 2)?)
        },
    );
    plan.check(
        "browser agent on: its folder is files/browser: the instructions and the mcp.json",
        spec(&["-f", &br_values]),
        |out| {
            let sec = &doc(out, "ConfigMap", "another-agentic-browser-agent");
            all_in(
                sec,
                &[
                    r#"^  instructions.md: \|$"#,
                    r#"^  mcp.json: \|$"#,
                    "^    name: browser$",
                ],
            )
        },
    );
    plan.check("browser agent on: the mcp.json names the sidecar on the loopback, the bearer a variable, no value", spec(&["-f", &br_values]), |out| { let sec = &doc(out, "ConfigMap", "another-agentic-browser-agent"); all_in(sec, &[r#""url": "http://127.0.0.1:9223/mcp""#, r#""Authorization": "Bearer \$\{OBSCURA_MCP_TOKEN\}""#]) });
    plan.check("browser agent on: the allow-list leaves out evaluate, the cookies, the storage state and the bulk form fill", spec(&["-f", &br_values]), |out| { let sec = &doc(out, "ConfigMap", "another-agentic-browser-agent"); Ok(lacks(sec, r#""browser_(evaluate|get_cookies|set_cookie|storage_state|set_storage_state|fill_form)""#)? && has(sec, r#""browser_screenshot""#)?) });
    plan.check("browser agent on: its ExternalSecret reads its bearer, the model's key and the sidecar's token", spec(&["-f", &br_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-browser"); all_in(sec, &["property: browser_a2a_token$", "property: model_api_key$", "property: obscura_mcp_token$"]) });
    plan.check(
        "browser agent on: the sidecar's token is read by the browser's ExternalSecret alone",
        spec(&["-f", &br_values]),
        |out| count(out, "property: obscura_mcp_token$", 1),
    );
    plan.check("browser agent on: the agent and the orchestrator read the browser's bearer from the same property", spec(&["-f", &br_values]), |out| { same_property(out, ("another-agentic-browser", "A2A_BEARER_TOKENS"), ("another-agentic-orchestrator", "BROWSER_A2A_TOKEN")) });
    plan.check(
        "browser agent on: the orchestrator has the bearer variable",
        spec(&["-f", &br_values]),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "- name: BROWSER_A2A_TOKEN$",
            )
        },
    );
    plan.check("browser agent on: the agents file lists it last, as Browser, by its Service's card", spec(&["-f", &br_values]), |out| { let cfg = &config_of(out, "agents.yaml"); Ok(count(cfg, "^  id: ", 3)? && has(&last_lines(cfg, 5), "^  id: browser$")? && has(cfg, "^  name: Browser$")? && has(cfg, r"cardUrl: http://another-agentic-browser\.another-agentic-system\.svc:8080/\.well-known/agent-card\.json$")? && has(cfg, "tokenEnv: BROWSER_A2A_TOKEN$")?) });
    plan.check(
        "browser agent on: its policy covers ingress and egress",
        spec(&["-f", &br_values]),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-browser");
            all_in(sec, &["^    - Ingress$", "^    - Egress$"])
        },
    );
    plan.check(
        "browser agent on: in from the orchestrator, on 8080 only",
        spec(&["-f", &br_values]),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-browser");
            all_in(sec, &["component: orchestrator$", "port: 8080$"])
        },
    );
    plan.check(
        "browser agent on: not from the chat (its remote sub-agent, browser.chatSubagent, is off)",
        spec(&["-f", &br_values]),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-browser");
            Ok(!all_in(sec, &["component: chat$"])?)
        },
    );
    plan.check(
        "browser agent on: not from the coder by default (open question 69)",
        spec(&["-f", &br_values]),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-browser");
            Ok(!all_in(sec, &["app.kubernetes.io/name: coder$"])?)
        },
    );
    plan.check(
        "browser agent on: not from the edge, the web or oauth2-proxy",
        spec(&["-f", &br_values]),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-browser");
            Ok(!all_in(sec, &["component: (edge|web|oauth2-proxy)$"])?)
        },
    );
    plan.check("browser agent on: out to DNS and to the public internet on 443 and 80 except the special-purpose ranges", spec(&["-f", &br_values]), |out| { let sec = &doc(out, "NetworkPolicy", "another-agentic-browser"); all_in(sec, &["port: 53$", "cidr: 0.0.0.0/0", "10.0.0.0/8", "100.64.0.0/10", "127.0.0.0/8", "169.254.0.0/16", "172.16.0.0/12", "192.0.0.0/24", "192.168.0.0/16", "198.18.0.0/15", "cidr: ::/0", "fc00::/7", "fe80::/10", "64:ff9b::/96", "64:ff9b:1::/48", "2002::/16", "port: 443$", "port: 80$"]) });
    plan.check(
        "browser agent on: out to its database (the release's CNPG instances, 5432)",
        spec(&["-f", &br_values]),
        |out| {
            browser_egress_rule(
                &doc(out, "NetworkPolicy", "another-agentic-browser"),
                r#"cnpg.io/cluster: another-agentic-db\|"#,
                5432,
            )
        },
    );
    plan.check("browser agent on: out to the orchestrator's pods on 8080 (the thread tools), in a rule of its own", spec(&["-f", &br_values]), |out| browser_egress_rule(&doc(out, "NetworkPolicy", "another-agentic-browser"), r#"component: orchestrator\|"#, 8080));
    plan.check(
        "browser agent on: no other egress rule names the orchestrator or the database",
        spec(&["-f", &br_values]),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-browser");
            count(
                &awk_out("/^  egress:/,0", sec)?,
                "component: orchestrator$|cnpg.io/cluster:",
                2,
            )
        },
    );
    plan.check(
        "browser agent on: no IPv4-mapped range",
        spec(&["-f", &br_values]),
        |out| Ok(!grep(&["-q"], "::ffff:", out)?.0),
    );
    plan.check(
        "browser agent on: its policy is the only one that restricts egress",
        spec(&["-f", &br_values]),
        |out| count(out, "^    - Egress$", 1),
    );
    plan.check(
        "browser agent on: the orchestrator's policy lets it in (the thread tools)",
        spec(&["-f", &br_values]),
        |out| {
            has(
                &doc(out, "NetworkPolicy", "another-agentic-orchestrator"),
                "component: browser$",
            )
        },
    );
    plan.check("browser agent on: the chat's folder has no browser sub-agent (browser.chatSubagent is off)", spec(&["-f", &br_values]), |out| { let sec = &doc(out, "ConfigMap", "another-agentic-chat-agent"); lacks(sec, "subagent-browser") });
    plan.check(
        "browser agent on: the chat's Deployment names no browser bearer",
        spec(&["-f", &br_values]),
        |out| {
            lacks(
                &doc(out, "Deployment", "another-agentic-chat"),
                "BROWSER_A2A_TOKEN",
            )
        },
    );
    plan.check("browser agent on: no pod may call a plain-http remote sub-agent (browser.chatSubagent is off)", spec(&["-f", &br_values]), |out| { lacks(out, "A2A_ALLOW_INSECURE_REMOTES") });
    plan.check(
        "browser agent on: the chat's ExternalSecret reads no browser bearer",
        spec(&["-f", &br_values]),
        |out| {
            lacks(
                &doc(out, "ExternalSecret", "another-agentic-chat"),
                "BROWSER_A2A_TOKEN",
            )
        },
    );
    // The chat's remote sub-agent (ADR 0057, amended 2026-10-09): a tool `browser` of the chat, the browser's Service over plain http with
    // the browser's bearer, no `files:` key (a subagent's files are never shared into the chat's run, adam-rs ADR 0089 C4). Off by default; on, it changes the chat and the browser's policy, nothing else.
    plan.require(spec(&[
        "-f",
        &br_values,
        "--set",
        "browser.chatSubagent=true",
    ]));
    plan.check("chat sub-agent on: the chat's folder has subagents/browser.md, the browser's Service by its card, its bearer a variable, no files key", spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]), |out| { let sec = &doc(out, "ConfigMap", "another-agentic-chat-agent"); all_in(sec, &[r#"^  subagent-browser.md: \|$"#, r#"^    a2a: http://another-agentic-browser\.another-agentic-system\.svc:8080/\.well-known/agent-card\.json$"#, "^    auth: bearer:BROWSER_A2A_TOKEN$"]) });
    plan.check(
        "chat sub-agent on: ... sets no files key (it has no effect, adam logs a warning)",
        spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]),
        |out| {
            let sec = &doc(out, "ConfigMap", "another-agentic-chat-agent");
            lacks(sec, "^    files:")
        },
    );
    plan.check(
        "chat sub-agent on: ... and not the dev stack's address",
        spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]),
        |out| {
            let sec = &doc(out, "ConfigMap", "another-agentic-chat-agent");
            Ok(!grep(&["-Fq"], "http://browser:8080", sec)?.0)
        },
    );
    plan.check(
        "chat sub-agent on: the file is mounted at subagents/browser.md",
        spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-chat"),
                r#"\{ key: subagent-browser\.md, path: subagents/browser\.md \}"#,
            )
        },
    );
    plan.check("chat sub-agent on: the chat allows a plain-http remote sub-agent (A2A_ALLOW_INSECURE_REMOTES=true)", spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]), chat_insecure_remotes);
    plan.check(
        "chat sub-agent on: ... and no other pod does",
        spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]),
        |out| count(out, "- name: A2A_ALLOW_INSECURE_REMOTES$", 1),
    );
    plan.check(
        "chat sub-agent on: the chat's bearer for the browser is a key of the chat's Secret",
        spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]),
        chat_browser_bearer,
    );
    plan.check(
        "chat sub-agent on: the chat sends the bearer the browser accepts (one AWS property)",
        spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]),
        |out| {
            same_property(
                out,
                ("another-agentic-chat", "BROWSER_A2A_TOKEN"),
                ("another-agentic-browser", "A2A_BEARER_TOKENS"),
            )
        },
    );
    plan.check(
        "chat sub-agent on: the browser's policy lets the chat in",
        spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-browser");
            all_in(sec, &["component: chat$"])
        },
    );
    plan.check(
        "chat sub-agent on: ... and only the orchestrator and the chat, on 8080 only",
        spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-browser");
            Ok(count(&ingress_of(sec)?, "podSelector:$", 2)?
                && count(&ingress_of(sec)?, "port: ", 1)?
                && has(&ingress_of(sec)?, "port: 8080$")?)
        },
    );
    plan.check(
        "chat sub-agent on: every image is still pinned",
        spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]),
        images_ok,
    );
    plan.check(
        "chat sub-agent on: no secret-named variable has a literal value",
        spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.require(spec(&[
        "-f",
        &br_values,
        "--set",
        r#"browser.allowFrom[0].podSelector.matchLabels.app\.kubernetes\.io/name=coder"#,
    ]));
    plan.check(
        "browser agent on: who else may call it is a value (the coder's pods)",
        spec(&[
            "-f",
            &br_values,
            "--set",
            r#"browser.allowFrom[0].podSelector.matchLabels.app\.kubernetes\.io/name=coder"#,
        ]),
        |out| {
            has(
                &doc(out, "NetworkPolicy", "another-agentic-browser"),
                "app.kubernetes.io/name: coder$",
            )
        },
    );
    plan.require(spec(&["-f", &br_values, "--set", "browser.extraEgress[0].ports[0].port=4000", "--set", r#"browser.extraEgress[0].to[0].namespaceSelector.matchLabels.kubernetes\.io/metadata\.name=ai"#]));
    plan.check("browser agent on: more egress is a value (a model gateway in the cluster)", spec(&["-f", &br_values, "--set", "browser.extraEgress[0].ports[0].port=4000", "--set", r#"browser.extraEgress[0].to[0].namespaceSelector.matchLabels.kubernetes\.io/metadata\.name=ai"#]), |out| { has(&doc(out, "NetworkPolicy", "another-agentic-browser"), "kubernetes.io/metadata.name: ai$") });
    plan.require(spec(&["-f", &br_values, "--set", "chat.enabled=false", "--set-json", r#"agents=[{"id":"coder","name":"Adam","cardUrl":"http://c/","wire":"a2a","tokenEnv":"CODER_A2A_TOKEN"}]"#]));
    plan.check("browser agent on, chat off: the database agent and its role are still there, for the browser", spec(&["-f", &br_values, "--set", "chat.enabled=false", "--set-json", r#"agents=[{"id":"coder","name":"Adam","cardUrl":"http://c/","wire":"a2a","tokenEnv":"CODER_A2A_TOKEN"}]"#]), |out| { Ok(has(out, "^  name: another-agentic-db-agent$")? && has(out, "^      - name: agent$")? && lacks(out, "^  name: another-agentic-chat$")?) });
    plan.check("browser agent on, chat off: the policy lets in no chat", spec(&["-f", &br_values, "--set", "chat.enabled=false", "--set-json", r#"agents=[{"id":"coder","name":"Adam","cardUrl":"http://c/","wire":"a2a","tokenEnv":"CODER_A2A_TOKEN"}]"#]), |out| { lacks(&doc(out, "NetworkPolicy", "another-agentic-browser"), "component: chat$") });
    plan.require(spec(&["-f", &br_values, "--set-json", r#"agents=[{"id":"coder","name":"Adam","cardUrl":"http://c/","wire":"a2a","tokenEnv":"CODER_A2A_TOKEN"},{"id":"chat","name":"Chat","cardUrl":"http://c2/","wire":"a2a","tokenEnv":"CHAT_A2A_TOKEN"},{"id":"browser","name":"Web","cardUrl":"http://b/","wire":"a2a","tokenEnv":"BROWSER_A2A_TOKEN"}]"#]));
    plan.check("browser agent on, already in agents: listed once, as written", spec(&["-f", &br_values, "--set-json", r#"agents=[{"id":"coder","name":"Adam","cardUrl":"http://c/","wire":"a2a","tokenEnv":"CODER_A2A_TOKEN"},{"id":"chat","name":"Chat","cardUrl":"http://c2/","wire":"a2a","tokenEnv":"CHAT_A2A_TOKEN"},{"id":"browser","name":"Web","cardUrl":"http://b/","wire":"a2a","tokenEnv":"BROWSER_A2A_TOKEN"}]"#]), |out| { let cfg = &config_of(out, "agents.yaml"); Ok(count(cfg, "^  id: browser$", 1)? && has(cfg, "^  name: Web$")?) });
    // A port of its own for the sidecar reaches the folder's mcp.json, the sidecar's arguments and the readiness probe.
    plan.require(spec(&[
        "-f",
        &br_values,
        "--set",
        "browser.obscura.port=9300",
    ]));
    plan.check("browser agent, another sidecar port: the mcp.json, the sidecar and the readiness probe all say 9300", spec(&["-f", &br_values, "--set", "browser.obscura.port=9300"]), port_9300_everywhere);
    // Each workload's checksum of secrets is its own ExternalSecret's: another Secret's shape changes and the browser does not restart.
    plan.require(spec(&["-f", &br_values]));
    plan.require(spec(&["-f", &br_values, "-f", &ws_values]));
    plan.runs("browser agent: a change to another workload's Secret (the search pod's, the chat's) leaves its checksum of secrets as it was", vec![spec(&["-f", &br_values]), spec(&["-f", &br_values, "-f", &ws_values])], |r| { let before = secrets_checksum(&r[0].out); Ok(!before.is_empty() && before == secrets_checksum(&r[1].out)) });
    plan.require(spec(&[
        "-f",
        &br_values,
        "--set",
        "networkPolicy.enabled=false",
    ]));
    plan.check(
        "browser agent on, NetworkPolicies off: none is rendered",
        spec(&["-f", &br_values, "--set", "networkPolicy.enabled=false"]),
        |out| lacks(out, "^kind: NetworkPolicy$"),
    );
    plan.require(spec(&[
        "-f",
        &br_values,
        "--set",
        "externalSecrets.enabled=false",
    ]));
    plan.check("browser agent on, ExternalSecrets off: none is rendered, the Deployment still names its Secret", spec(&["-f", &br_values, "--set", "externalSecrets.enabled=false"]), |out| { Ok(lacks(out, "^kind: ExternalSecret$")? && has(out, "name: another-agentic-browser$")?) });
    plan.require(spec(&["-f", &br_values, "--set", "browser.enabled=false"]));
    plan.runs(
        "browser agent: turning it off again gives back the default render, byte for byte",
        vec![
            spec(&["-f", &br_values, "--set", "browser.enabled=false"]),
            spec(&[]),
        ],
        |r| Ok(r[0].out == r[1].out),
    );
    plan.refuses(
        "refused: browser.enabled as a string (the string false would be on)",
        spec(&["--set-string", "browser.enabled=false"]),
    );
    plan.refuses("refused: the browser agent with two replicas (a run steps on any worker: another pod's browser)", spec(&["-f", &br_values, "--set", "browser.replicas=2"]));
    plan.refuses(
        "refused: the browser agent with no model endpoint",
        spec(&["-f", &br_values, "--set", "model.baseUrl="]),
    );
    plan.refuses("refused: the browser agent with no model name", spec(&["-f", &br_values, "--set", "chat.model=", "--set", "chat.enabled=false", "--set-json", r#"agents=[{"id":"coder","name":"Adam","cardUrl":"http://c/","wire":"a2a","tokenEnv":"CODER_A2A_TOKEN"}]"#]));
    plan.refuses(
        "refused: the browser agent with no AWS property for the sidecar's bearer",
        spec(&[
            "-f",
            &br_values,
            "--set",
            "externalSecrets.properties.obscuraMcpToken=",
        ]),
    );
    plan.refuses(
        "refused: the browser agent with no property for its own bearer",
        spec(&[
            "-f",
            &br_values,
            "--set",
            "externalSecrets.agentTokens.BROWSER_A2A_TOKEN=",
        ]),
    );
    plan.refuses(
        "refused: obscura without a digest",
        spec(&["-f", &br_values, "--set", "browser.obscura.image.digest="]),
    );
    plan.refuses(
        "refused: obscura on the agent's port",
        spec(&["-f", &br_values, "--set", "browser.obscura.port=8080"]),
    );
    plan.refuses(
        "refused: browser.chatSubagent as a string",
        spec(&[
            "-f",
            &br_values,
            "--set-string",
            "browser.chatSubagent=false",
        ]),
    );
    plan.refused_saying(
        "browser.chatSubagent needs browser.enabled",
        "the chat's browser sub-agent with the browser off (it would call no Service)",
        spec(&["--set", "browser.chatSubagent=true"]),
    );
    plan.refused_saying("browser.chatSubagent needs chat.enabled", "the chat's browser sub-agent with the chat off (nobody would call it)", spec(&["-f", &br_values, "--set", "browser.chatSubagent=true", "--set", "chat.enabled=false", "--set-json", r#"agents=[{"id":"coder","name":"Adam","cardUrl":"http://c/","wire":"a2a","tokenEnv":"CODER_A2A_TOKEN"}]"#]));
    plan.refused_saying("browser.chatSubagent needs the browser's bearer", "the chat's browser sub-agent with no property for the browser's bearer (the chat would stop, exit 78)", spec(&["-f", &br_values, "--set", "browser.chatSubagent=true", "--set", "externalSecrets.agentTokens.BROWSER_A2A_TOKEN="]));
    plan.accepts(
        "the chat's browser sub-agent renders with the browser, the chat and the bearer",
        spec(&["-f", &br_values, "--set", "browser.chatSubagent=true"]),
    );
    plan.plain(
        "files/browser/instructions.md is dev/agents/browser/agent/instructions.md",
        || {
            same_file(
                "deploy/chart/files/browser/instructions.md",
                "dev/agents/browser/agent/instructions.md",
            )
        },
    );
    plan.plain(
        "files/browser/mcp.json is dev/agents/browser/agent/mcp.json",
        || {
            same_file(
                "deploy/chart/files/browser/mcp.json",
                "dev/agents/browser/agent/mcp.json",
            )
        },
    );
    plan.plain(
        "files/browser/chat-subagent.md is dev/agents/browser/chat-subagent.md",
        || {
            same_file(
                "deploy/chart/files/browser/chat-subagent.md",
                "dev/agents/browser/chat-subagent.md",
            )
        },
    );
    {
        let mcp = file("files/browser/mcp.json");
        plan.plain("the browser's screenshots and PDFs are shared files (obscura's entry says files: true, adam-rs ADR 0033)", move || { let mcp = std::fs::read_to_string(&mcp).context("read mcp.json")?; has(&mcp, r#"^      "files": true,$"#) });
    }
    plan.require(spec(&[]));
}

const OBSCURA_IMAGE: &str = "docker.io/h4ckf0r0day/obscura:0.2.4@sha256:772cf3bada266e81bc0fae0304074f4971a551e3766f412417f006273e202f0e";

/// The files of the chart and of the dev stack hold the same bytes.
fn same_file(one: &str, two: &str) -> Result<bool> {
    let read = |path: &str| std::fs::read(root().join(path));
    Ok(matches!((read(one), read(two)), (Ok(a), Ok(b)) if a == b))
}

/// The policy's `initContainers` lines, up to its containers.
fn init_containers(deployment: &str) -> Result<String> {
    awk_out("/^      initContainers:/,/^      containers:/", deployment)
}

fn ingress_of(policy: &str) -> Result<String> {
    awk_out("/^  ingress:/,/^  egress:/", policy)
}

/// `tail -n <n>`.
fn last_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..]
        .iter()
        .map(|line| format!("{line}\n"))
        .collect()
}

/// One rule of the browser policy's egress that goes to `peer` (a label line) on `port`, in that
/// rule alone.
fn browser_egress_rule(policy: &str, peer: &str, port: usize) -> Result<bool> {
    let rules = awk_out(
        r#"/^  egress:/ { e = 1; next } e && /^    - / { if (r != "") print r; r = "" } e { r = r $0 "|" } END { if (r != "") print r }"#,
        policy,
    )?;
    let to_peer = grep(&["-E"], peer, &rules)?.1;
    has(&to_peer, &format!(r"port: {port}\|"))
}

/// The property of the AWS secret that the ExternalSecret `name` reads as `key`: the second field of
/// the third line after the `secretKey`.
fn property_of(render: &str, name: &str, key: &str) -> Result<String> {
    let program = format!("/secretKey: {key}/ {{ getline; getline; getline; print $2 }}");
    let printed = awk_out(&program, &doc(render, "ExternalSecret", name))?;
    Ok(printed.trim_end_matches('\n').to_string())
}

/// Two ExternalSecrets, each with its key, read the same property, and there is one.
fn same_property(render: &str, one: (&str, &str), two: (&str, &str)) -> Result<bool> {
    let first = property_of(render, one.0, one.1)?;
    Ok(!first.is_empty() && first == property_of(render, two.0, two.1)?)
}

/// The browser Deployment's `checksum/secrets`.
fn secrets_checksum(render: &str) -> String {
    let deployment = doc(render, "Deployment", "another-agentic-browser");
    let sums: Vec<&str> = deployment
        .lines()
        .filter_map(|line| {
            line.trim_start_matches(' ')
                .strip_prefix("checksum/secrets: ")
        })
        .collect();
    sums.join("\n")
}

fn chat_insecure_remotes(render: &str) -> Result<bool> {
    let chat = doc(render, "Deployment", "another-agentic-chat");
    let after = grep(&["-A1", "-E"], "- name: A2A_ALLOW_INSECURE_REMOTES$", &chat)?.1;
    has(&after, r#"value: "true"$"#)
}

fn chat_browser_bearer(render: &str) -> Result<bool> {
    let chat = doc(render, "Deployment", "another-agentic-chat");
    let after = grep(&["-A4", "-E"], "- name: BROWSER_A2A_TOKEN$", &chat)?.1;
    has(&after, "name: another-agentic-chat$")
}

fn port_9300_everywhere(render: &str) -> Result<bool> {
    let folder = doc(render, "ConfigMap", "another-agentic-browser-agent");
    let deployment = doc(render, "Deployment", "another-agentic-browser");
    Ok(
        grep(&["-Fq"], r#""url": "http://127.0.0.1:9300/mcp""#, &folder)?.0
            && !grep(&["-Fq"], "9223", &folder)?.0
            && grep(&["-Fq"], r#""--port", "9300"]"#, &deployment)?.0
            && grep(&["-Fq"], "exec 4<>/dev/tcp/127.0.0.1/9300", &deployment)?.0,
    )
}
