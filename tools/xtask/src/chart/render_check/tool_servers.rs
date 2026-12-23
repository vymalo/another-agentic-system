//! Web search and the tool servers (ADR 0042, ADR 0043).

use anyhow::Context;

use super::text::{
    all_in, awk_out, config_of, count, doc, has, images_ok, lacks, literal_secret_env,
    plain_secret_in_config,
};
use super::{Chart, Plan, WS_ON, awk, bare, grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let ws_values = file("tests/web-search.values.yaml");
    plan.require(spec(&[]));
    plan.check(
        "off by default: no search pod, Service, policy or Secret",
        spec(&[]),
        |out| lacks(out, "websearch|search-mcp|search_mcp|brave|searxng"),
    );
    plan.check(
        "off by default: no Context7 anywhere in the render",
        spec(&[]),
        |out| lacks(out, "context7"),
    );
    plan.check("off by default: the configuration has no toolServers key (the pinned image need not know it)", spec(&[]), |out| { let cfg = &config_of(out, "config.yaml"); lacks(cfg, "toolServers") });
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml pins the search image by a built sha-<7> tag (CI bumps it)",
            move || {
                let values = std::fs::read_to_string(&values).context("read values.yaml")?;
                has(
                    &awk_out(
                        r#"/^webSearch:/{w=1} w && /^    tag:/{print; exit}"#,
                        &values,
                    )?,
                    "^    tag: sha-[0-9a-f]{7}$",
                )
            },
        );
    }
    // The search pod alone: the tool servers stay off, so the configuration is the default one.
    plan.require(spec(&WS_ON));
    plan.check(
        "search pod on: six Deployments, six Services, six NetworkPolicies, five ExternalSecrets",
        spec(&WS_ON),
        |out| {
            Ok(count(out, "^kind: Deployment$", 6)?
                && count(out, "^kind: Service$", 6)?
                && count(out, "^kind: NetworkPolicy$", 6)?
                && count(out, "^kind: ExternalSecret$", 5)?)
        },
    );
    plan.check(
        "search pod on: still no Secret object",
        spec(&WS_ON),
        |out| lacks(out, "^kind: Secret$"),
    );
    plan.check(
        "search pod on: a Service another-agentic-websearch, ClusterIP, 8080",
        spec(&WS_ON),
        |out| {
            has(
                &doc(out, "Service", "another-agentic-websearch"),
                "port: 8080",
            )
        },
    );
    plan.check(
        "search pod on: its image is ours, by commit",
        spec(&WS_ON),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-websearch"),
                r#"image: "ghcr.io/vymalo/another-agentic-system/searxng-mcp:sha-abc1234""#,
            )
        },
    );
    plan.check(
        "search pod on: SearXNG is the provider",
        spec(&WS_ON),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-websearch"),
                r#"value: "searxng""#,
            )
        },
    );
    plan.check(
        "search pod on: ... at the address given",
        spec(&WS_ON),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-websearch"),
                r#"value: "http://searxng.search.svc:8080""#,
            )
        },
    );
    plan.check(
        "search pod on: no Brave anywhere in the render",
        spec(&WS_ON),
        |out| lacks(out, "brave|BRAVE"),
    );
    plan.check("search pod on: no secret-named variable has a literal value (the Brave key and the bearer are secretKeyRefs)", spec(&WS_ON), |out| { Ok(literal_secret_env(out).is_empty()) });
    plan.check(
        "search pod on: SEARCH_MCP_TOKEN comes from its own Secret",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-websearch");
            all_in(
                sec,
                &[
                    "name: SEARCH_MCP_TOKEN$",
                    "key: SEARCH_MCP_TOKEN$",
                    "name: another-agentic-websearch$",
                ],
            )
        },
    );
    plan.check(
        "search pod on: uid 1000, non-root, RuntimeDefault seccomp",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-websearch");
            all_in(
                sec,
                &[
                    "runAsUser: 1000$",
                    "runAsNonRoot: true$",
                    "type: RuntimeDefault$",
                ],
            )
        },
    );
    plan.check("search pod on: no escalation, all capabilities dropped, read-only root, no service account token", spec(&WS_ON), |out| { let sec = &doc(out, "Deployment", "another-agentic-websearch"); all_in(sec, &["allowPrivilegeEscalation: false$", r#"drop: \["ALL"\]$"#, "readOnlyRootFilesystem: true$", "automountServiceAccountToken: false$"]) });
    plan.check(
        "search pod on: startup, liveness and readiness probes, all on /healthz",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-websearch");
            count(sec, "path: /healthz$", 3)
        },
    );
    plan.check(
        "search pod on: resource requests and a memory limit",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-websearch");
            all_in(sec, &["requests:$", "limits:$", "memory: 256Mi$"])
        },
    );
    plan.check("search pod on: its ExternalSecret reads search_mcp_token from the AWS secret, on ssegning-aws", spec(&WS_ON), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-websearch"); all_in(sec, &["property: search_mcp_token$", "key: prod/another-agentic/env$", "name: ssegning-aws$"]) });
    plan.check("search pod on: no Brave key is read", spec(&WS_ON), |out| {
        count(out, "property: brave_api_key$", 0)
    });
    plan.check("search pod on: the orchestrator's ExternalSecret reads neither the Brave key nor the bearer", spec(&WS_ON), |out| { lacks(&doc(out, "ExternalSecret", "another-agentic-orchestrator"), "brave|search") });
    plan.check(
        "search pod on: its NetworkPolicy lets it reach our SearXNG",
        spec(&WS_ON),
        |out| {
            has(
                &doc(out, "NetworkPolicy", "another-agentic-websearch"),
                "app: searxng",
            )
        },
    );
    plan.check("search pod on: ... on 8080", spec(&WS_ON), |out| {
        has(
            &doc(out, "NetworkPolicy", "another-agentic-websearch"),
            "port: 8080",
        )
    });
    plan.require(spec(
        &[&WS_ON[..], &["--set", "webSearch.provider=brave"]].concat(),
    ));
    plan.check(
        "Brave by choice: the Brave key is read by one ExternalSecret",
        spec(&[&WS_ON[..], &["--set", "webSearch.provider=brave"]].concat()),
        |out| count(out, "property: brave_api_key$", 1),
    );
    plan.check(
        "Brave by choice: the provider is brave",
        spec(&[&WS_ON[..], &["--set", "webSearch.provider=brave"]].concat()),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-websearch"),
                r#"value: "brave""#,
            )
        },
    );
    plan.check(
        "Brave by choice: no SearXNG egress rule",
        spec(&[&WS_ON[..], &["--set", "webSearch.provider=brave"]].concat()),
        |out| {
            lacks(
                &doc(out, "NetworkPolicy", "another-agentic-websearch"),
                "app: searxng",
            )
        },
    );
    plan.require(spec(&WS_ON));
    plan.check(
        "search pod on, no tool server: the configuration is still the default one",
        spec(&WS_ON),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "toolServers")
        },
    );
    plan.check(
        "search pod on: every image is ours by commit or a tag with a digest",
        spec(&WS_ON),
        images_ok,
    );
    plan.check(
        "search pod on: its policy covers ingress and egress",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-websearch");
            all_in(sec, &["^    - Ingress$", "^    - Egress$"])
        },
    );
    plan.check(
        "search pod on: ingress from the orchestrator's pods",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-websearch");
            all_in(sec, &["app.kubernetes.io/component: orchestrator$"])
        },
    );
    plan.check(
        "search pod on: ingress from the coder (instance: coder), on 8080 only",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-websearch");
            all_in(sec, &["app.kubernetes.io/instance: coder$", "port: 8080$"])
        },
    );
    plan.check(
        "search pod on: not from the edge, the web or oauth2-proxy",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-websearch");
            Ok(!all_in(sec, &["component: (edge|web|oauth2-proxy)$"])?)
        },
    );
    plan.check(
        "search pod on: from the chat agent, whose researcher sub-agent searches (ADR 0050)",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-websearch");
            all_in(sec, &["app.kubernetes.io/component: chat$"])
        },
    );
    // The chat's folder: the sub-agents are files of the ConfigMap, the researcher's `mcp.json` names the search pod.
    plan.check(
        "search pod on: the chat's folder has its three sub-agents, and the researcher's mcp.json",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "ConfigMap", "another-agentic-chat-agent");
            all_in(
                sec,
                &[
                    r#"^  subagent-planner.md: \|$"#,
                    r#"^  subagent-writer.md: \|$"#,
                    r#"^  subagent-researcher.md: \|$"#,
                    r#"^  subagent-researcher-mcp.json: \|$"#,
                ],
            )
        },
    );
    plan.check("search pod on: the researcher's mcp.json is the search pod's Service on /mcp, the bearer a variable, no value", spec(&WS_ON), |out| { let sec = &doc(out, "ConfigMap", "another-agentic-chat-agent"); all_in(sec, &[r#""url": "http://another-agentic-websearch.another-agentic-system.svc:8080/mcp""#, r#""Authorization": "Bearer \$\{SEARCH_MCP_TOKEN\}""#]) });
    plan.check(
        "search pod on: the researcher keeps its tools pattern",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "ConfigMap", "another-agentic-chat-agent");
            all_in(sec, &[r#"tools: \["search__\*"\]"#])
        },
    );
    plan.check("search pod on: the chat has the bearer from its own Secret, and the sub-agent files at their paths", spec(&WS_ON), |out| { let sec = &doc(out, "Deployment", "another-agentic-chat"); all_in(sec, &["name: SEARCH_MCP_TOKEN$", "key: SEARCH_MCP_TOKEN$", "path: subagents/planner.md }$", "path: subagents/writer.md }$", "path: subagents/researcher/instructions.md }$", "path: subagents/researcher/mcp.json }$"]) });
    plan.check(
        "search pod on: the chat's ExternalSecret reads search_mcp_token",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-chat");
            all_in(
                sec,
                &[
                    "secretKey: SEARCH_MCP_TOKEN$",
                    "property: search_mcp_token$",
                ],
            )
        },
    );
    plan.check("search pod on: egress to DNS, and to the public internet except private and special-purpose ranges and the metadata address", spec(&WS_ON), |out| { let sec = &doc(out, "NetworkPolicy", "another-agentic-websearch"); all_in(sec, &["port: 53$", "cidr: 0.0.0.0/0", "10.0.0.0/8", "100.64.0.0/10", "127.0.0.0/8", "169.254.0.0/16", "172.16.0.0/12", "192.0.0.0/24", "192.168.0.0/16", "198.18.0.0/15", "port: 443$"]) });
    plan.check(
        "search pod on: the IPv6 exceptions include both NAT64 prefixes and 6to4",
        spec(&WS_ON),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-websearch");
            all_in(
                sec,
                &[
                    "cidr: ::/0",
                    "fc00::/7",
                    "fe80::/10",
                    "64:ff9b::/96",
                    "64:ff9b:1::/48",
                    "2002::/16",
                ],
            )
        },
    );
    plan.check(
        "search pod on: no IPv4-mapped range, which the API server refuses in an ipBlock",
        spec(&WS_ON),
        |out| Ok(!grep(&["-q"], "::ffff:", out)?.0),
    );
    plan.check(
        "search pod on: its policy is the only one that restricts egress",
        spec(&WS_ON),
        |out| count(out, "^    - Egress$", 1),
    );
    plan.require(spec(
        &[&WS_ON[..], &["--set", "networkPolicy.enabled=false"]].concat(),
    ));
    plan.check(
        "search pod on, NetworkPolicies off: none is rendered",
        spec(&[&WS_ON[..], &["--set", "networkPolicy.enabled=false"]].concat()),
        |out| lacks(out, "^kind: NetworkPolicy$"),
    );
    plan.require(spec(&[&WS_ON[..], &["--set", r#"webSearch.allowFrom[0].namespaceSelector.matchLabels.kubernetes\.io/metadata\.name=agents"#]].concat()));
    plan.check("search pod on: who may call it besides the orchestrator is a value (a namespace here, no longer the coder)", spec(&[&WS_ON[..], &["--set", r#"webSearch.allowFrom[0].namespaceSelector.matchLabels.kubernetes\.io/metadata\.name=agents"#]].concat()), |out| { let sec = &doc(out, "NetworkPolicy", "another-agentic-websearch"); Ok(has(sec, "kubernetes.io/metadata.name: agents$")? && lacks(sec, "instance: coder")?) });
    plan.require(spec(
        &[
            &WS_ON[..],
            &[
                "--set",
                "webSearch.egressExcept={10.0.0.0/8,203.0.113.0/24}",
                "--set",
                "webSearch.egressExceptV6={}",
            ],
        ]
        .concat(),
    ));
    plan.check("search pod on: the egress exceptions are values (a node range is added, the IPv6 list can be emptied)", spec(&[&WS_ON[..], &["--set", "webSearch.egressExcept={10.0.0.0/8,203.0.113.0/24}", "--set", "webSearch.egressExceptV6={}"]].concat()), |out| { let sec = &doc(out, "NetworkPolicy", "another-agentic-websearch"); Ok(has(sec, "203.0.113.0/24$")? && lacks(sec, "192.168.0.0/16")? && lacks(sec, "fc00::/7")?) });
    plan.require(spec(
        &[&WS_ON[..], &["--set", "externalSecrets.enabled=false"]].concat(),
    ));
    plan.check("search pod on, ExternalSecrets off: none is rendered, the Deployment still names its Secret", spec(&[&WS_ON[..], &["--set", "externalSecrets.enabled=false"]].concat()), |out| { Ok(lacks(out, "^kind: ExternalSecret$")? && has(out, "name: another-agentic-websearch$")?)
});
    // Both tool servers, through the orchestrator.
    plan.require(spec(&["-f", &ws_values]));
    plan.check(
        "tool servers on: the configuration lists websearch and context7 under toolServers",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(cfg, &["^toolServers:$", "id: websearch$", "id: context7$"])
        },
    );
    plan.check(
        "tool servers on: no defaultFor unless set (an image from before the key refuses it)",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "defaultFor")
        },
    );
    plan.check(
        "tool servers on: websearch is the search pod's Service, by its name, on /mcp",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(
                cfg,
                "url: http://another-agentic-websearch.another-agentic-system.svc:8080/mcp$",
            )
        },
    );
    plan.check(
        "tool servers on: context7 is the hosted https endpoint",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, "url: https://mcp.context7.com/mcp$")
        },
    );
    plan.check(
        "tool servers on: each bearer is a file under the orchestrator's secrets",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "file: /run/secrets/orchestrator/search-mcp-token$",
                    "file: /run/secrets/orchestrator/context7-api-key$",
                ],
            )
        },
    );
    plan.check(
        "tool servers on: every secret key of the config is still a reference",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "tool servers on: no URL carries a credential, a query or a fragment",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(!has(cfg, "url: https?://[^ ]*[@?#]")?)
        },
    );
    plan.check(
        "tool servers on: the tools the relay may expose are each server's own",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "- web_search$",
                    "- fetch$",
                    "- resolve-library-id$",
                    "- query-docs$",
                ],
            )
        },
    );
    plan.check(
        "tool servers on: an icon is a data URI, never a URL",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(has(cfg, r"icon: data:image/svg\+xml;base64,")? && lacks(cfg, "icon: https?:")?)
        },
    );
    plan.check(
        "tool servers on: the agents they are offered to are listed",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(cfg, &["- chat$", "- coder$"])
        },
    );
    plan.check("tool servers on: the orchestrator's ExternalSecret reads search_mcp_token and context7_api_key", spec(&["-f", &ws_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator"); all_in(sec, &["property: search_mcp_token$", "property: context7_api_key$"]) });
    plan.check("tool servers on: ... as the keys search-mcp-token and context7-api-key, which it mounts as files", spec(&["-f", &ws_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator"); all_in(sec, &["secretKey: search-mcp-token$", "secretKey: context7-api-key$"]) });
    plan.check("tool servers on: the search pod's bearer is one property read by the orchestrator, the search pod and the chat agent", spec(&["-f", &ws_values]), |out| { count(out, "property: search_mcp_token$", 3) });
    plan.check(
        "tool servers on: no Brave key is read",
        spec(&["-f", &ws_values]),
        |out| count(out, "property: brave_api_key$", 0),
    );
    plan.check(
        "tool servers on: the orchestrator mounts both keys as files",
        spec(&["-f", &ws_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-orchestrator");
            all_in(sec, &["path: search-mcp-token$", "path: context7-api-key$"])
        },
    );
    plan.check(
        "tool servers on: and passes no key as a variable (the agents' bearers are the only ones)",
        spec(&["-f", &ws_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-orchestrator");
            Ok(!all_in(
                sec,
                &["name: (SEARCH_MCP_TOKEN|CONTEXT7_API_KEY|BRAVE_API_KEY)$"],
            )?)
        },
    );
    plan.check(
        "tool servers on: no secret-named variable has a literal value",
        spec(&["-f", &ws_values]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check("tool servers on: no token-looking value", spec(&["-f", &ws_values]), |out| { lacks(out, "(ghp_|github_pat_|gho_|sk-[A-Za-z0-9]{8}|-----BEGIN|AKIA[0-9A-Z]{16}|xox[bp]-|eyJ[A-Za-z0-9_-]{20})") });
    plan.check(
        "tool servers on: still the production configuration, fail closed",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^  environment: production$",
                    "^  mode: jwt$",
                    "^  defaultRole: null$",
                ],
            )
        },
    );
    plan.check(
        "tool servers on: the roles still hold thread.delete (ADR 0043)",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            count(cfg, r"^ +- thread\.delete$", 2)
        },
    );
    plan.check(
        "tool servers on: still no MCP or webhook surface",
        spec(&["-f", &ws_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^    - (mcp|webhook-generic|webhook-github)$")
        },
    );
    // Context7 alone: no search pod needed, and no search key anywhere.
    plan.require(spec(&[
        "--set",
        "orchestrator.toolServers.context7.enabled=true",
    ]));
    plan.check(
        "Context7 alone: its server in the configuration, no websearch",
        spec(&["--set", "orchestrator.toolServers.context7.enabled=true"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(has(cfg, "id: context7$")? && lacks(cfg, "websearch")?)
        },
    );
    plan.check(
        "Context7 alone: nothing of the search pod or its key in the render",
        spec(&["--set", "orchestrator.toolServers.context7.enabled=true"]),
        |out| lacks(out, "websearch|search-mcp|search_mcp|brave"),
    );
    plan.check("Context7 alone: its key is read by the orchestrator's ExternalSecret, still four ExternalSecrets", spec(&["--set", "orchestrator.toolServers.context7.enabled=true"]), |out| { Ok(count(out, "property: context7_api_key$", 1)? && count(out, "^kind: ExternalSecret$", 4)?)
});
    // An external MCP search server (ADR 0114): attached by URL, with no search pod.
    plan.require(spec(&[
        "--set",
        "orchestrator.toolServers.websearch.enabled=true",
        "--set",
        "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
        "--set",
        "orchestrator.toolServers.websearch.tools={web_search}",
        "--set",
        "orchestrator.toolServers.websearch.agents={chat}",
    ]));
    plan.check(
        "external search: websearch is the URL given, on the same id",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "orchestrator.toolServers.websearch.tools={web_search}",
            "--set",
            "orchestrator.toolServers.websearch.agents={chat}",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &["id: websearch$", "url: http://foundya.search.svc:8080/mcp$"],
            )
        },
    );
    plan.check(
        "external search: only the tools named are exposed",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "orchestrator.toolServers.websearch.tools={web_search}",
            "--set",
            "orchestrator.toolServers.websearch.agents={chat}",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(has(cfg, "- web_search$")? && lacks(cfg, "- fetch$")?)
        },
    );
    plan.check(
        "external search: the bearer is still the file of the orchestrator's secret",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "orchestrator.toolServers.websearch.tools={web_search}",
            "--set",
            "orchestrator.toolServers.websearch.agents={chat}",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, "file: /run/secrets/orchestrator/search-mcp-token$")
        },
    );
    plan.check(
        "external search: no search pod, Service, policy or Brave key",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "orchestrator.toolServers.websearch.tools={web_search}",
            "--set",
            "orchestrator.toolServers.websearch.agents={chat}",
        ]),
        |out| lacks(out, "another-agentic-websearch|brave|searxng"),
    );
    plan.check(
        "external search: the orchestrator's ExternalSecret reads search_mcp_token",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "orchestrator.toolServers.websearch.tools={web_search}",
            "--set",
            "orchestrator.toolServers.websearch.agents={chat}",
        ]),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "secretKey: search-mcp-token$",
                    "property: search_mcp_token$",
                ],
            )
        },
    );
    // A tool server that wants no bearer: the AWS property is empty, so no key is read, mounted or named, and the orchestrator sends no Authorization header.
    plan.require(spec(&[
        "--set",
        "orchestrator.toolServers.websearch.enabled=true",
        "--set",
        "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
        "--set",
        "orchestrator.toolServers.websearch.tools={web_search}",
        "--set",
        "externalSecrets.properties.searchMcpToken=",
    ]));
    plan.check(
        "no bearer: websearch is still attached, on its URL",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "orchestrator.toolServers.websearch.tools={web_search}",
            "--set",
            "externalSecrets.properties.searchMcpToken=",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &["id: websearch$", "url: http://foundya.search.svc:8080/mcp$"],
            )
        },
    );
    plan.check(
        "no bearer: the entry has no bearer key",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "orchestrator.toolServers.websearch.tools={web_search}",
            "--set",
            "externalSecrets.properties.searchMcpToken=",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "bearer|search-mcp-token")
        },
    );
    plan.check(
        "no bearer: the orchestrator's ExternalSecret has no search property or key",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "orchestrator.toolServers.websearch.tools={web_search}",
            "--set",
            "externalSecrets.properties.searchMcpToken=",
        ]),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator");
            lacks(sec, "search_mcp_token|search-mcp-token|property: *$")
        },
    );
    plan.check(
        "no bearer: nothing of the search token anywhere in the render",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "orchestrator.toolServers.websearch.tools={web_search}",
            "--set",
            "externalSecrets.properties.searchMcpToken=",
        ]),
        |out| lacks(out, "search-mcp-token|search_mcp_token|SEARCH_MCP_TOKEN"),
    );
    plan.check(
        "no bearer: the orchestrator mounts no search-mcp-token file",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "orchestrator.toolServers.websearch.tools={web_search}",
            "--set",
            "externalSecrets.properties.searchMcpToken=",
        ]),
        |out| lacks(out, "path: search-mcp-token$"),
    );
    // With a property named, the bearer path is unchanged (the cases above); one entry without it leaves the other's bearer alone.
    plan.require(spec(&[
        "--set",
        "orchestrator.toolServers.websearch.enabled=true",
        "--set",
        "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
        "--set",
        "externalSecrets.properties.searchMcpToken=",
        "--set",
        "orchestrator.toolServers.context7.enabled=true",
    ]));
    plan.check(
        "no bearer on one server: context7 keeps its key file, websearch has none",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "externalSecrets.properties.searchMcpToken=",
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(count(cfg, "bearer:", 1)?
                && has(cfg, "file: /run/secrets/orchestrator/context7-api-key$")?
                && lacks(cfg, "search-mcp-token")?)
        },
    );
    plan.check(
        "no bearer on one server: only context7's property is read",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "externalSecrets.properties.searchMcpToken=",
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
        ]),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "secretKey: context7-api-key$",
                    "property: context7_api_key$",
                ],
            )
        },
    );
    plan.require(spec(&[
        "--set",
        "orchestrator.toolServers.context7.enabled=true",
        "--set",
        "externalSecrets.properties.context7ApiKey=",
    ]));
    plan.check(
        "no bearer on Context7: no bearer key, no key file, no property",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "externalSecrets.properties.context7ApiKey=",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(lacks(cfg, "bearer|context7-api-key")?
                && lacks(out, "context7_api_key|context7-api-key")?)
        },
    );
    // The MCP revision of a tool server: left out when unset (an image from before the key refuses it), written when set.
    plan.check(
        "external search: no protocol unless set (the key is left out)",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "externalSecrets.properties.context7ApiKey=",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "protocol:")
        },
    );
    plan.require(spec(&[
        "--set",
        "orchestrator.toolServers.websearch.enabled=true",
        "--set",
        "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
        "--set-string",
        "orchestrator.toolServers.websearch.protocol=2026-07-28",
        "--set",
        "orchestrator.toolServers.context7.enabled=true",
        "--set-string",
        "orchestrator.toolServers.context7.protocol=legacy",
    ]));
    plan.check("tool server protocol: websearch is 2026-07-28 and context7 is legacy, each on its own entry", spec(&["--set", "orchestrator.toolServers.websearch.enabled=true", "--set", "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp", "--set-string", "orchestrator.toolServers.websearch.protocol=2026-07-28", "--set", "orchestrator.toolServers.context7.enabled=true", "--set-string", "orchestrator.toolServers.context7.protocol=legacy"]), |out| { let cfg = &config_of(out, "config.yaml"); Ok(awk(r#"/id: websearch$/{w=1} /id: context7$/{w=0} w&&/protocol: .?2026-07-28.?$/{n++} END{exit n!=1}"#, cfg)?.0 && awk(r#"/id: context7$/{c=1} c&&/protocol: legacy$/{n++} END{exit n!=1}"#, cfg)?.0) });
    // The properties and a server's settings are values.
    plan.require(spec(&[
        "-f",
        &ws_values,
        "--set",
        "externalSecrets.properties.searchMcpToken=other_token",
        "--set",
        "externalSecrets.properties.context7ApiKey=other_c7",
        "--set",
        "externalSecrets.properties.braveApiKey=other_brave",
        "--set",
        "webSearch.provider=brave",
    ]));
    plan.check(
        "the three new AWS properties are values (a rename is a values change)",
        spec(&[
            "-f",
            &ws_values,
            "--set",
            "externalSecrets.properties.searchMcpToken=other_token",
            "--set",
            "externalSecrets.properties.context7ApiKey=other_c7",
            "--set",
            "externalSecrets.properties.braveApiKey=other_brave",
            "--set",
            "webSearch.provider=brave",
        ]),
        |out| {
            all_in(
                out,
                &[
                    "property: other_token$",
                    "property: other_c7$",
                    "property: other_brave$",
                ],
            )
        },
    );
    plan.require(spec(&[
        "--set",
        "orchestrator.toolServers.context7.enabled=true",
        "--set",
        "orchestrator.toolServers.context7.url=https://context7.example.org/mcp",
        "--set",
        "orchestrator.toolServers.context7.agents={chat}",
        "--set",
        "orchestrator.toolServers.context7.timeoutSecs=30",
    ]));
    plan.check(
        "a tool server's URL, agents and timeout are values",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.url=https://context7.example.org/mcp",
            "--set",
            "orchestrator.toolServers.context7.agents={chat}",
            "--set",
            "orchestrator.toolServers.context7.timeoutSecs=30",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &["url: https://context7.example.org/mcp$", "timeoutSecs: 30$"],
            )
        },
    );
    plan.runs(
        "tool server timeouts of 1 and 600 are accepted",
        vec![
            bare(
                "x",
                "a",
                &[
                    "--set",
                    "orchestrator.toolServers.context7.enabled=true",
                    "--set",
                    "orchestrator.toolServers.context7.timeoutSecs=1",
                ],
            ),
            bare(
                "x",
                "a",
                &[
                    "--set",
                    "orchestrator.toolServers.context7.enabled=true",
                    "--set",
                    "orchestrator.toolServers.context7.timeoutSecs=600",
                ],
            ),
        ],
        |r| Ok(r.iter().all(|r| r.ok)),
    );
    plan.accepts(
        "a disabled tool server's settings are not checked (nothing of it is written)",
        spec(&["--set", "orchestrator.toolServers.context7.timeoutSecs=900"]),
    );
    // A server attached to every new thread of an agent (`defaultFor`): written only when set, and only on its own entry (the keys
    // of an entry are sorted, so `defaultFor` comes before its `id`).
    plan.require(spec(&[
        "--set",
        "orchestrator.toolServers.websearch.enabled=true",
        "--set",
        "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
        "--set",
        "orchestrator.toolServers.websearch.defaultFor={chat}",
        "--set",
        "orchestrator.toolServers.context7.enabled=true",
    ]));
    plan.check("attached by default: websearch's entry names chat under defaultFor, context7's has none", spec(&["--set", "orchestrator.toolServers.websearch.enabled=true", "--set", "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp", "--set", "orchestrator.toolServers.websearch.defaultFor={chat}", "--set", "orchestrator.toolServers.context7.enabled=true"]), |out| { let cfg = &config_of(out, "config.yaml"); Ok(count(cfg, "defaultFor:", 1)? && awk(r#"/defaultFor:$/{d=1;next} d&&/- chat$/{p=1} {d=0} /id: websearch$/{if(p)n++} /id: /{p=0} END{exit n!=1}"#, cfg)?.0) });
    plan.require(spec(&[
        "--set",
        "orchestrator.toolServers.websearch.enabled=true",
        "--set",
        "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
        "--set",
        "orchestrator.toolServers.websearch.defaultFor={*}",
    ]));
    plan.check(
        "attached by default for every agent: websearch's defaultFor is the one star",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
            "--set",
            "orchestrator.toolServers.websearch.defaultFor={*}",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(awk(
                r#"/defaultFor:$/{d=1;next} d&&/- ("\*"|.\*.|\*)$/{n++} {d=0} END{exit n!=1}"#,
                cfg,
            )?
            .0)
        },
    );
    plan.require(spec(&[]));
}
