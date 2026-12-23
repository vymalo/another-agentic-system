//! Refusals: what `_validate.tpl` stops.

use super::text::{config_of, has, lacks, line_after};
use super::{Base, Chart, Plan, Spec, WS_ON, bare, grep, spec};

const REL_DIGEST: &str = "sha256:3333333333333333333333333333333333333333333333333333333333333333";

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let ws_values = file("tests/web-search.values.yaml");
    plan.refuses(
        "refused: a tool server attached by default for an agent the chart does not list",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.defaultFor={ghost}",
        ]),
    );
    plan.refuses(
        "refused: a tool server attached by default for an agent its agents list leaves out",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.agents={coder}",
            "--set",
            "orchestrator.toolServers.context7.defaultFor={chat}",
        ]),
    );
    plan.refuses(
        "refused: a tool server attached by default for every agent and for an agent beside it",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.defaultFor={*,chat}",
        ]),
    );
    plan.refuses(
        "refused: a tool server attached by default for the same agent twice",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.defaultFor={chat,chat}",
        ]),
    );
    // A values file without a host: nothing of the base under it.
    plan.refuses(
        "refused: no host",
        Spec {
            base: Base::NoHost,
            ..bare("x", "", &[])
        },
    );
    plan.refuses(
        "refused: a host with a scheme",
        spec(&["--set", "host=https://agentic.example.org"]),
    );
    plan.refuses("refused: no issuer", spec(&["--set", "auth.issuer="]));
    plan.refuses(
        "refused: a plain http issuer",
        spec(&["--set", "auth.issuer=http://auth.example.org/realms/x"]),
    );
    plan.refuses(
        "refused: an issuer with a trailing slash",
        spec(&["--set", "auth.issuer=https://auth.example.org/realms/x/"]),
    );
    plan.refuses("refused: no client id", spec(&["--set", "auth.clientId="]));
    plan.check(
        "no auth.jwksUrl by default: the render has no jwksUrl key",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "jwksUrl")
        },
    );
    plan.require(spec(&[
        "--set",
        "auth.jwksUrl=http://another-idp.another-authz.svc.cluster.local:8100/jwks.json",
    ]));
    plan.check("auth.jwksUrl is written as auth.jwt.jwksUrl, beside the public issuer", spec(&["--set", "auth.jwksUrl=http://another-idp.another-authz.svc.cluster.local:8100/jwks.json"]), |out| { let cfg = &config_of(out, "config.yaml"); line_after(cfg, r#"^    issuer: "https://"#, 1, r#"^        jwksUrl: "http://another-idp.another-authz.svc.cluster.local:8100/jwks.json"$|^ *jwksUrl: "http://another-idp.another-authz.svc.cluster.local:8100/jwks.json"$"#) });
    plan.check(
        "auth.jwksUrl leaves the issuer public",
        spec(&[
            "--set",
            "auth.jwksUrl=http://another-idp.another-authz.svc.cluster.local:8100/jwks.json",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, r#"^    issuer: "https://"#)
        },
    );
    plan.require(spec(&[
        "--set",
        "auth.jwksUrl=http://another-idp.another-authz.svc:8100/jwks.json",
    ]));
    plan.accepts(
        "auth.jwksUrl takes the short cluster-local name",
        spec(&[
            "--set",
            "auth.jwksUrl=http://another-idp.another-authz.svc:8100/jwks.json",
        ]),
    );
    plan.accepts(
        "auth.jwksUrl takes https",
        spec(&["--set", "auth.jwksUrl=https://id.example.org/jwks.json"]),
    );
    plan.refused_says(
        "auth.jwksUrl must be https, or http to a cluster-local name",
        "a plain http jwksUrl at a public name",
        spec(&["--set", "auth.jwksUrl=http://id.example.org/jwks.json"]),
    );
    plan.refused_says(
        "auth.jwksUrl must be https, or http to a cluster-local name",
        "a jwksUrl with a name that only ends like a cluster-local one",
        spec(&["--set", "auth.jwksUrl=http://idp.svc.example.org/jwks.json"]),
    );
    plan.refused_says(
        "auth.jwksUrl must be https, or http to a cluster-local name",
        "a jwksUrl at an address",
        spec(&["--set", "auth.jwksUrl=http://10.0.0.5:8100/jwks.json"]),
    );
    plan.refused_says(
        "auth.jwksUrl must be https, or http to a cluster-local name",
        "a jwksUrl with credentials",
        spec(&[
            "--set",
            "auth.jwksUrl=http://u:p@idp.authz.svc:8100/jwks.json",
        ]),
    );
    plan.require(spec(&[]));
    plan.refuses(
        "refused: a role that reads any thread",
        spec(&["--set", "auth.roles.admin.scope=any"]),
    );
    plan.refuses(
        "refused: a role that reads any thread, in the long form",
        spec(&["--set", "auth.roles.admin.scope.read=any"]),
    );
    plan.refuses(
        "refused: no roles claim",
        spec(&["--set", "auth.rolesClaim="]),
    );
    plan.refuses(
        "refused: an MCP surface",
        spec(&["--set", "orchestrator.surfaces={agui,mcp}"]),
    );
    plan.refuses(
        "refused: a webhook surface",
        spec(&["--set", "orchestrator.surfaces={agui,webhook-github}"]),
    );
    plan.refuses(
        "refused: no agui surface",
        spec(&["--set", "orchestrator.surfaces={thread-tools}"]),
    );
    plan.refuses(
        "refused: a first-party image tag that is latest",
        spec(&["--set", "orchestrator.image.tag=latest"]),
    );
    plan.refuses(
        "refused: a first-party image tag that is not a commit",
        spec(&["--set", "web.image.tag=v1.2.3"]),
    );
    plan.refuses(
        "refused: a third-party image without a digest",
        spec(&["--set", "edge.image.digest="]),
    );
    plan.refuses(
        "refused: a third-party image with a short digest",
        spec(&["--set", "oauth2Proxy.image.digest=sha256:abc"]),
    );
    // A release (ADR 0106): the packaged chart names X.Y.Z and its digest (`cargo xtask chart release-pin`); a version without a digest, or a moving X.Y, is refused.
    plan.refuses(
        "refused: a first-party release version without its digest",
        spec(&["--set", "orchestrator.image.tag=1.2.3"]),
    );
    plan.refuses(
        "refused: a first-party release version with a short digest",
        spec(&[
            "--set",
            "web.image.tag=1.2.3",
            "--set",
            "web.image.digest=sha256:abc",
        ]),
    );
    plan.refuses(
        "refused: a first-party image on a moving X.Y, even with a digest",
        spec(&[
            "--set",
            "web.image.tag=1.2",
            "--set",
            &format!("web.image.digest={REL_DIGEST}"),
        ]),
    );
    plan.runs("a first-party release version with its digest renders as repository:X.Y.Z@digest", vec![bare("x", "a", &["--set", "orchestrator.image.tag=1.2.3", "--set", &format!("orchestrator.image.digest={REL_DIGEST}"), "--set", "web.image.tag=1.2.3", "--set", &format!("web.image.digest={REL_DIGEST}")])], |r| Ok(r[0].ok && ["orchestrator", "web"].iter().try_fold(true, |all, image| { let line = format!("          image: \"ghcr.io/vymalo/another-agentic-system/{image}:1.2.3@{REL_DIGEST}\""); Ok::<_, anyhow::Error>(all && grep(&["-Fqx"], &line, &r[0].out)?.0) })?));
    plan.refuses(
        "refused: the chat agent without a model name",
        spec(&["--set", "chat.model="]),
    );
    plan.refuses(
        "refused: the chat agent without a model endpoint",
        spec(&["--set", "model.baseUrl="]),
    );
    plan.refuses(
        "refused: the address both written and kept in the AWS secret",
        spec(&["--set", "model.baseUrlFromSecret=true"]),
    );
    plan.refuses(
        "refused: the address from the AWS secret with no property for it",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
            "--set",
            "externalSecrets.properties.modelBaseUrl=",
        ]),
    );
    plan.refuses(
        "refused: model.baseUrlFromSecret as a string (the string false would be on)",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set-string",
            "model.baseUrlFromSecret=false",
        ]),
    );
    plan.refuses(
        "refused: a title model with no tasks endpoint",
        spec(&[
            "--set",
            "orchestrator.tasks.baseUrl=",
            "--set",
            "chat.enabled=false",
            "--set",
            "agents[0].id=coder",
            "--set",
            "agents[0].name=Coder",
            "--set",
            "agents[0].cardUrl=http://coder.x.svc:8080/c",
        ]),
    );
    plan.accepts("the address from the AWS secret with ExternalSecrets off needs no property name (the Secrets are the deployment's)", spec(&["--set", "model.baseUrl=", "--set", "model.baseUrlFromSecret=true", "--set", "externalSecrets.enabled=false", "--set", "externalSecrets.properties.modelBaseUrl="]));
    plan.accepts("the address from the AWS secret is accepted alone (the refusals above are the two ways it is not)", spec(&["--set", "model.baseUrl=", "--set", "model.baseUrlFromSecret=true"]));
    plan.refuses(
        "refused: a title model without any endpoint",
        spec(&[
            "--set",
            "orchestrator.tasks.baseUrl=",
            "--set",
            "model.baseUrl=",
            "--set",
            "chat.enabled=false",
            "--set",
            "agents[0].id=coder",
            "--set",
            "agents[0].name=Coder",
            "--set",
            "agents[0].cardUrl=http://coder.x.svc:8080/c",
        ]),
    );
    plan.refuses(
        "refused: an agent whose bearer has no AWS property",
        spec(&["--set", "agents[1].tokenEnv=NOPE_TOKEN"]),
    );
    plan.refuses("refused: no agents", spec(&["--set", "agents=null"]));
    plan.refuses(
        "refused: no AWS secret",
        spec(&["--set", "externalSecrets.key="]),
    );
    plan.refuses(
        "refused: no database",
        spec(&["--set", "database.instances=0"]),
    );
    plan.refuses(
        "refused: the search pod with the placeholder image tag (no image has been built)",
        spec(&[
            "--set",
            "webSearch.enabled=true",
            "--set",
            "webSearch.image.tag=sha-0000000",
        ]),
    );
    plan.refuses(
        "refused: the search pod on a tag that is not a commit",
        spec(&[
            "--set",
            "webSearch.enabled=true",
            "--set",
            "webSearch.image.tag=latest",
        ]),
    );
    plan.refuses(
        "refused: the search pod on SearXNG with no address",
        spec(&[
            "--set",
            "webSearch.enabled=true",
            "--set",
            "webSearch.image.tag=sha-abc1234",
        ]),
    );
    plan.refuses(
        "refused: the search pod on SearXNG with no egress peer",
        spec(&[
            "--set",
            "webSearch.enabled=true",
            "--set",
            "webSearch.image.tag=sha-abc1234",
            "--set",
            "webSearch.searxngUrl=http://searxng.search.svc:8080",
        ]),
    );
    plan.refuses(
        "refused: the search pod on an unknown provider",
        spec(&[&WS_ON[..], &["--set", "webSearch.provider=bing"]].concat()),
    );
    plan.refuses(
        "refused: the search pod on Brave with no AWS property for the key",
        spec(&[
            "--set",
            "webSearch.enabled=true",
            "--set",
            "webSearch.image.tag=sha-abc1234",
            "--set",
            "webSearch.provider=brave",
            "--set",
            "externalSecrets.properties.braveApiKey=",
        ]),
    );
    plan.refuses(
        "refused: the search pod with no AWS property for the bearer",
        spec(&[
            "--set",
            "webSearch.enabled=true",
            "--set",
            "webSearch.image.tag=sha-abc1234",
            "--set",
            "externalSecrets.properties.searchMcpToken=",
        ]),
    );
    plan.refuses(
        "refused: the websearch tool server without the search pod",
        spec(&["--set", "orchestrator.toolServers.websearch.enabled=true"]),
    );
    plan.refuses(
        "refused: the websearch tool server with no property for its bearer",
        spec(&[
            "-f",
            &ws_values,
            "--set",
            "externalSecrets.properties.searchMcpToken=",
        ]),
    );
    plan.refuses(
        "refused: the websearch URL together with the search pod (one source of search)",
        spec(
            &[
                &WS_ON[..],
                &[
                    "--set",
                    "orchestrator.toolServers.websearch.enabled=true",
                    "--set",
                    "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
                ],
            ]
            .concat(),
        ),
    );
    // A URL left behind by a tool server that is off is not read: it does not stand against the search pod.
    plan.accepts(
        "the websearch URL of a tool server that is off does not stop the search pod",
        spec(
            &[
                &WS_ON[..],
                &[
                    "--set",
                    "orchestrator.toolServers.websearch.enabled=false",
                    "--set",
                    "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp",
                ],
            ]
            .concat(),
        ),
    );
    plan.refuses(
        "refused: the websearch URL with a credential in it",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://user:pw@foundya.search.svc:8080/mcp",
        ]),
    );
    plan.refuses(
        "refused: the websearch URL with a query",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=http://foundya.search.svc:8080/mcp?key=x",
        ]),
    );
    plan.refuses(
        "refused: the websearch URL that is not http(s)",
        spec(&[
            "--set",
            "orchestrator.toolServers.websearch.enabled=true",
            "--set",
            "orchestrator.toolServers.websearch.url=ftp://foundya.search.svc/mcp",
        ]),
    );
    plan.refused_says(
        "protocol must be",
        "a tool server protocol that is not a revision the orchestrator knows",
        spec(&[
            "-f",
            &ws_values,
            "--set-string",
            "orchestrator.toolServers.websearch.protocol=2025-06-18",
        ]),
    );
    plan.refused_says(
        "protocol must be",
        "a tool server protocol that is not a string",
        spec(&[
            "-f",
            &ws_values,
            "--set",
            "orchestrator.toolServers.websearch.protocol=true",
        ]),
    );
    plan.refuses(
        "refused: the Context7 tool server over plain http (the key would travel in clear)",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.url=http://mcp.context7.com/mcp",
        ]),
    );
    plan.refuses(
        "refused: a Context7 URL with a credential in it",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.url=https://user:key@mcp.context7.com/mcp",
        ]),
    );
    plan.refuses(
        "refused: a Context7 URL with a query",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.url=https://mcp.context7.com/mcp?key=x",
        ]),
    );
    plan.refuses("refused: a tool server without the thread-tools surface (the relay is one of its providers)", spec(&["--set", "orchestrator.toolServers.context7.enabled=true", "--set", "orchestrator.surfaces={agui}"]));
    // What the pinned orchestrator refuses at startup (exit 78, an outage with Recreate) is refused by the render.
    plan.refuses("refused: a tool server offered to an agent that is not in agents (the orchestrator exits 78)", spec(&["--set", "orchestrator.toolServers.context7.enabled=true", "--set", "orchestrator.toolServers.context7.agents={researcher}"]));
    plan.refuses(
        "refused: a tool server's agent listed twice",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.agents={chat,chat}",
        ]),
    );
    plan.refuses(
        "refused: a tool server timeout of 900 s (1 to 600)",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.timeoutSecs=900",
        ]),
    );
    plan.refuses(
        "refused: a tool server timeout of 0 (not silently dropped)",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.timeoutSecs=0",
        ]),
    );
    plan.refuses(
        "refused: a fractional tool server timeout",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set-json",
            "orchestrator.toolServers.context7.timeoutSecs=1.5",
        ]),
    );
    plan.refuses(
        "refused: a tool server with an empty name",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.name=",
        ]),
    );
    plan.refuses(
        "refused: a tool server with a blank name",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.name= ",
        ]),
    );
    plan.refuses("refused: a tool server with a name over 80 characters", spec(&["--set", "orchestrator.toolServers.context7.enabled=true", "--set", "orchestrator.toolServers.context7.name=0123456789012345678901234567890123456789012345678901234567890123456789012345678901"]));
    plan.refuses(
        "refused: a tool name that starts with an underscore",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.tools={_x}",
        ]),
    );
    plan.refuses(
        "refused: a tool name the relay cannot expose",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.tools={a b}",
        ]),
    );
    plan.refuses(
        "refused: a tool listed twice",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.tools={query-docs,query-docs}",
        ]),
    );
    plan.refuses(
        "refused: a tool server icon at a URL (never fetched)",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.icon=https://example.org/icon.svg",
        ]),
    );
    plan.refuses(
        "refused: a tool server icon that is not base64",
        spec(&[
            "--set",
            "orchestrator.toolServers.context7.enabled=true",
            "--set",
            "orchestrator.toolServers.context7.icon=data:image/svg+xml;base64,not base64!",
        ]),
    );
}
