//! Tokens in the browser (ADR 0054): `auth.browser.enabled`, off by default.
//!
//! Off: the render is the one of a chart that has never heard of it (the checks here say what is
//! absent). On: the web's pages are served with no sign-in, a DPoP request goes to the orchestrator
//! without oauth2-proxy, everything else on /api and /agui stays behind it.

use anyhow::{Context, Result};

use super::caddy::{
    all_public_first, browser_order, catch_all_is_web, dev_has_the_chart_public_blocks,
    dpop_blocks_ok, handles_by_auth, in_block, matcher_has, n_handles, no_other_surface,
    not_in_block, public_blocks_ok, runtime_config_public,
};
use super::text::workload;
use super::text::{
    all_in, awk_out, config_of, count, has, images_ok, lacks, literal_secret_env, matching,
    plain_secret_in_config,
};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    plan.require(spec(&[]));
    plan.check(
        "browser off (default): the configuration has no dpop and no browser section",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^  (dpop|browser):")
        },
    );
    plan.check(
        "browser off (default): no DPoP matcher and no public auth route in the render",
        spec(&[]),
        |out| lacks(out, "DPoP|dpop|public/auth"),
    );
    plan.check(
        "browser off (default): the web has no WEB_CSP_CONNECT_SRC",
        spec(&[]),
        |out| lacks(out, "WEB_CSP_CONNECT_SRC"),
    );
    plan.check(
        "browser off (default): eight handle blocks in the Caddyfile",
        spec(&[]),
        |out| Ok(n_handles(out)? == 8),
    );
    plan.check(
        "browser off (default): the web's catch-all goes to the web",
        spec(&[]),
        catch_all_is_web,
    );
    plan.check("browser off (default): ... after asking oauth2-proxy (forward_auth), a 401 sent to sign in", spec(&[]), |out| in_block(out, "", "forward_auth"));
    plan.check(
        "browser off (default): ... a 401 sent to /oauth2/start",
        spec(&[]),
        |out| in_block(out, "", "/oauth2/start"),
    );
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: auth.browser.enabled is false by default",
            move || {
                let values = std::fs::read_to_string(&values).context("read values.yaml")?;
                Ok(awk_out(
                    r#"/^  browser:/{m=1} m && /^    enabled:/{print $2; exit}"#,
                    &values,
                )?
                .lines()
                .any(|l| l == "false"))
            },
        );
    }
    plan.require(spec(&["--set", "auth.browser.enabled=true"]));
    plan.check("browser on: the orchestrator accepts DPoP for the host's origin only, within 60 s past and 5 s ahead", spec(&["--set", "auth.browser.enabled=true"]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^    publicOrigins:$", r#"^      - "https://agentic.servers.segning.pro"$"#, "^    maxAgeSeconds: 60$", "^    futureSkewSeconds: 5$"]) });
    plan.check(
        "browser on: exactly one public origin",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            count(cfg, r#"^      - "https://"#, 1)
        },
    );
    plan.check(
        "browser on: the web's client and scope are told (auth.browser), with offline_access",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^  browser:$",
                    r#"^    clientId: "another-agentic-web"$"#,
                    r#"^    scope: "openid email profile offline_access"$"#,
                ],
            )
        },
    );
    plan.check(
        "browser on: still a production, jwt, fail-closed configuration with the same audience",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^  environment: production$",
                    "^  mode: jwt$",
                    "^  defaultRole: null$",
                    "^      - another-agentic$",
                ],
            )
        },
    );
    plan.check(
        "browser on: every secret key of the configuration is still a reference",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check("browser on: eleven handle blocks: the eight, the public auth route and the two DPoP ones, no twelfth", spec(&["--set", "auth.browser.enabled=true"]), |out| Ok(n_handles(out)? == 11));
    plan.check("browser on: the handles that skip forward_auth are the five of before, the public auth route, the two DPoP routes and the web's pages, and no other", spec(&["--set", "auth.browser.enabled=true"]), |out| Ok(handles_by_auth(out, "without")? == "/edge-healthz|/oauth2/*|/thread-tools/*|@runtimeConfig|@oauthCallback|@publicAuth|@dpopApi|@dpopAgui|(web)|"));
    plan.check(
        "browser on: /api/* and /rpc/* are what still asks oauth2-proxy",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| Ok(handles_by_auth(out, "with")? == "/api/*|/rpc/*|"),
    );
    plan.check(
        "browser mode: /config.json is read with no sign-in too",
        spec(&["--set", "auth.browser.enabled=true"]),
        runtime_config_public,
    );
    plan.check(
        "browser on: the DPoP matcher of /api/*",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| matcher_has(out, "@dpopApi", "path /api/*"),
    );
    plan.check(
        "browser on: ... and its header is Authorization: DPoP *",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| matcher_has(out, "@dpopApi", r#"header Authorization "DPoP *""#),
    );
    plan.check(
        "browser on: the DPoP matcher of /rpc/*",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| matcher_has(out, "@dpopAgui", "path /rpc/*"),
    );
    plan.check(
        "browser on: ... and its header is Authorization: DPoP *",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| matcher_has(out, "@dpopAgui", r#"header Authorization "DPoP *""#),
    );
    plan.check("browser on: the DPoP routes go to the orchestrator, remove X-Auth-Request-Email and never touch Authorization or DPoP, no oauth2-proxy", spec(&["--set", "auth.browser.enabled=true"]), dpop_blocks_ok);
    plan.check(
        "browser on: ... the AG-UI one buffers 8MiB",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| in_block(out, "@dpopAgui", "request_buffers 8MiB"),
    );
    plan.check(
        "browser on: ... and streams",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| in_block(out, "@dpopAgui", "flush_interval -1"),
    );
    plan.check(
        "browser on: ... the API one streams",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| in_block(out, "@dpopApi", "flush_interval -1"),
    );
    plan.check(
        "browser on: /public/rpc/* is POST only",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| matcher_has(out, "@publicAuth", "method POST"),
    );
    plan.check(
        "browser on: ... exactly that path",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| matcher_has(out, "@publicAuth", "path /public/rpc/*"),
    );
    plan.check(
        "browser on: ... Authorization removed",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| in_block(out, "@publicAuth", "header_up -Authorization"),
    );
    plan.check(
        "browser on: ... X-Auth-Request-Email removed",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| in_block(out, "@publicAuth", "header_up -X-Auth-Request-Email"),
    );
    plan.check(
        "browser on: ... to the orchestrator",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| in_block(out, "@publicAuth", "another-agentic-orchestrator:8080"),
    );
    plan.check(
        "browser on: ... with no sign-in",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| not_in_block(out, "@publicAuth", "forward_auth|copy_headers|oauth2-proxy"),
    );
    plan.check(
        "browser on: those three routes are declared before /api/* and /rpc/*",
        spec(&["--set", "auth.browser.enabled=true"]),
        browser_order,
    );
    plan.check(
        "browser on: the web's catch-all goes to the web",
        spec(&["--set", "auth.browser.enabled=true"]),
        catch_all_is_web,
    );
    plan.check(
        "browser on: ... with no forward_auth, no redirect to sign in, no oauth2-proxy",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| {
            not_in_block(
                out,
                "",
                "forward_auth|/oauth2/start|copy_headers|oauth2-proxy",
            )
        },
    );
    plan.check(
        "browser on: ... Authorization removed",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| in_block(out, "", "header_up -Authorization"),
    );
    plan.check(
        "browser on: ... X-Auth-Request-Email removed",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| in_block(out, "", "header_up -X-Auth-Request-Email"),
    );
    plan.check("browser on: /api/* and /rpc/* are still behind forward_auth for what is not DPoP (two copy_headers, none for the web)", spec(&["--set", "auth.browser.enabled=true"]), |out| { count(out, r#"^\s+copy_headers Authorization$"#, 2) });
    plan.check("browser on: /oauth2/* is still routed to oauth2-proxy (a cookie of before ends where it began)", spec(&["--set", "auth.browser.enabled=true"]), |out| { has(out, r#"handle /oauth2/\*"#) });
    plan.check(
        "browser on: the thread tools are still answered 404 and no MCP or webhook route exists",
        spec(&["--set", "auth.browser.enabled=true"]),
        no_other_surface,
    );
    plan.check(
        "browser on: the web's CSP names the issuer's origin (scheme and host, no path)",
        spec(&["--set", "auth.browser.enabled=true"]),
        csp_origin_ok,
    );
    plan.check(
        "browser on: ... and it is the web's only variable (it holds no secret)",
        spec(&["--set", "auth.browser.enabled=true"]),
        web_one_env,
    );
    plan.check(
        "browser on: no Secret object",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| lacks(out, "^kind: Secret$"),
    );
    plan.check(
        "browser on: no secret-named environment variable has a literal value",
        spec(&["--set", "auth.browser.enabled=true"]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check(
        "browser on: every image is pinned",
        spec(&["--set", "auth.browser.enabled=true"]),
        images_ok,
    );
    plan.runs("browser on: the same NetworkPolicies (edge to web and to the orchestrator are already allowed; the browser's calls to the issuer are its own)", vec![spec(&["--set", "auth.browser.enabled=true"]), spec(&[])], |r| Ok(matching(&r[0].out, "^kind: NetworkPolicy$")? == matching(&r[1].out, "^kind: NetworkPolicy$")?));
    plan.runs(
        "browser on: the render is not the default one",
        vec![spec(&["--set", "auth.browser.enabled=true"]), spec(&[])],
        |r| Ok(r[0].out != r[1].out),
    );
    plan.require(spec(&[
        "--set",
        "auth.browser.enabled=true",
        "--set",
        "auth.browser.clientId=web-two",
        "--set",
        "auth.browser.scope=openid email",
    ]));
    plan.check(
        "browser on: the client id and the scope are values",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "auth.browser.clientId=web-two",
            "--set",
            "auth.browser.scope=openid email",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    r#"^    clientId: "web-two"$"#,
                    r#"^    scope: "openid email"$"#,
                ],
            )
        },
    );
    plan.require(spec(&[
        "--set",
        "auth.browser.enabled=true",
        "--set",
        "sharing.mode=public",
    ]));
    plan.check("browser on with public sharing: fourteen handle blocks (the eight, the three public links, the three of the browser)", spec(&["--set", "auth.browser.enabled=true", "--set", "sharing.mode=public"]), |out| Ok(n_handles(out)? == 14));
    plan.check("browser on with public sharing: the public links keep their own routes, stripped of identity", spec(&["--set", "auth.browser.enabled=true", "--set", "sharing.mode=public"]), public_blocks_ok);
    plan.check("browser on with public sharing: the handles that skip forward_auth are those of the two features and no other", spec(&["--set", "auth.browser.enabled=true", "--set", "sharing.mode=public"]), |out| Ok(handles_by_auth(out, "without")? == "/edge-healthz|/oauth2/*|/thread-tools/*|@runtimeConfig|@oauthCallback|@publicApi|@publicRpc|@publicWeb|@publicAuth|@dpopApi|@dpopAgui|(web)|"));
    plan.check(
        "browser on with public sharing: dev/Caddyfile still has the same three public blocks",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "sharing.mode=public",
        ]),
        dev_has_the_chart_public_blocks,
    );
    plan.check("browser on with public sharing: the public link routes come first, then the browser's, then /api/* and /rpc/*", spec(&["--set", "auth.browser.enabled=true", "--set", "sharing.mode=public"]), all_public_first);
    plan.require(spec(&["--set", "auth.browser.enabled=false"]));
    plan.runs(
        "browser: turning it off again gives back the default render, byte for byte",
        vec![spec(&["--set", "auth.browser.enabled=false"]), spec(&[])],
        |r| Ok(r[0].out == r[1].out),
    );
    plan.require(spec(&[]));
    plan.refuses(
        "refused: auth.browser.enabled as a string (the string false would be on)",
        spec(&["--set-string", "auth.browser.enabled=false"]),
    );
    plan.refuses(
        "refused: auth.browser.enabled with no client id",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "auth.browser.clientId=",
        ]),
    );
    plan.refuses(
        "refused: auth.browser.enabled with a scope that has no openid",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "auth.browser.scope=email profile",
        ]),
    );
    plan.refuses(
        "refused: auth.browser.enabled with an empty scope",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "auth.browser.scope=",
        ]),
    );
    plan.refuses(
        "refused: auth.browser.enabled with a scope that is a line of configuration",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            r#"auth.browser.scope=openid\nx: y"#,
        ]),
    );
    plan.refuses(
        "refused: auth.browser.enabled with no issuer",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "auth.issuer=",
        ]),
    );
    plan.accepts(
        "auth.browser's client id and scope are not checked while it is off",
        spec(&[
            "--set",
            "auth.browser.clientId=",
            "--set",
            "auth.browser.scope=",
        ]),
    );
}

/// The web's `WEB_CSP_CONNECT_SRC` is the issuer's origin.
fn csp_origin_ok(render: &str) -> Result<bool> {
    let web = workload(render, "another-agentic-web")?;
    let after = grep(&["-A1", "-F"], "name: WEB_CSP_CONNECT_SRC", &web)?.1;
    Ok(grep(&["-Fq"], r#"value: "https://auth.verif.fyi""#, &after)?.0)
}

fn web_one_env(render: &str) -> Result<bool> {
    count(
        &workload(render, "another-agentic-web")?,
        "^ +- name: [A-Z_]+$",
        1,
    )
}
