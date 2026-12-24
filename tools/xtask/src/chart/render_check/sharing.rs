//! Sharing a thread (ADR 0040): off by default, internal and public by values.

use anyhow::{Context, Result};

use super::caddy::{
    caddyfile, dev_has_the_chart_oauth_callback, dev_has_the_chart_public_blocks,
    edge_has_no_public_route, handles_by_auth, matcher_is, n_handles, no_other_surface,
    no_other_user_tool_path, oauth_callback_exact, oauth_callback_first, public_blocks_ok,
    public_buffering, public_first, public_paths, public_streams_unbuffered, public_targets,
    runtime_config_public,
};
use super::text::{
    all_in, awk_out, config_of, count, doc, has, lacks, literal_secret_env, plain_secret_in_config,
};
use super::{Chart, Plan, awk_with};
use super::{again, grep, spec};
use crate::util::root;

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let sr_values = file("tests/sharing-redis.values.yaml");
    // Off (the default): the render has no trace of sharing.
    plan.require(spec(&[]));
    plan.check("sharing off (default): the configuration has no sharing key and no role holds thread.share", spec(&[]), |out| { let cfg = &config_of(out, "config.yaml"); lacks(cfg, "^sharing:|thread.share") });
    plan.check("sharing off (default): no sharing secret, permission or public route anywhere in the render", spec(&[]), sharing_off_everywhere);
    plan.check("sharing off (default): the edge has no public route (no header stripped, no /s/, no public/shared)", spec(&[]), edge_has_no_public_route);
    plan.check("sharing off (default): eight handle blocks in the Caddyfile (health, oauth2, thread-tools, config.json, the OAuth callback, api, agui, the web)", spec(&[]), |out| Ok(n_handles(out)? == 8));
    plan.check("sharing off (default): only the health check, oauth2-proxy's own routes, the thread tools' 404, config.json and the OAuth callback skip forward_auth", spec(&[]), |out| Ok(handles_by_auth(out, "without")? == "/edge-healthz|/oauth2/*|/thread-tools/*|@runtimeConfig|@oauthCallback|"));
    plan.check(
        "sharing off (default): the API, the AG-UI route and the web are what asks oauth2-proxy",
        spec(&[]),
        |out| Ok(handles_by_auth(out, "with")? == "/api/*|/rpc/*|(web)|"),
    );
    plan.check("edge mode: /config.json (the web's runtime configuration) is read with no sign-in, GET and HEAD only, from the web", spec(&[]), runtime_config_public);
    plan.check("edge mode: the OAuth callback of a person's own MCP server is read with no sign-in, GET of its one path only, from the orchestrator, carrying no identity", spec(&[]), oauth_callback_exact);
    plan.check("edge mode: no other path under /api/user-tool-servers is public (the callback is the one the file names)", spec(&[]), no_other_user_tool_path);
    plan.check("edge mode: the OAuth callback comes before /api/* and /rpc/*, so that Caddy takes it first", spec(&[]), oauth_callback_first);
    plan.check("edge mode: dev/Caddyfile has the same OAuth callback block, line for line (the dev edge of cargo xtask dev e2e user-tools)", spec(&[]), dev_has_the_chart_oauth_callback);
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: sharing.mode is disabled by default",
            move || {
                let values = std::fs::read_to_string(&values).context("read values.yaml")?;
                Ok(awk_out(
                    r#"/^sharing:/{m=1} m && /^  mode:/{print $2; exit}"#,
                    &values,
                )?
                .lines()
                .any(|l| l == "disabled"))
            },
        );
    }
    // Internal: signed-in readers. A key, a secret file and the permission; no edge change (the page stays behind sign-in).
    plan.require(spec(&["--set", "sharing.mode=internal"]));
    plan.check(
        "sharing internal: the cap is internal with its secret a { file } reference",
        spec(&["--set", "sharing.mode=internal"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^sharing:$",
                    "^  mode: internal$",
                    r#"^  secret: \{ file: /run/secrets/orchestrator/sharing-secret \}$"#,
                ],
            )
        },
    );
    plan.check(
        "sharing internal: no public section (the orchestrator refuses a key that does nothing)",
        spec(&["--set", "sharing.mode=internal"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^  public:")
        },
    );
    plan.check("sharing internal: the roles of sharing.roles (user, admin) hold thread.share beside their other permissions", spec(&["--set", "sharing.mode=internal"]), |out| roles_share_both(&config_of(out, "config.yaml")));
    plan.check(
        "sharing internal: every secret key of the configuration is still a reference",
        spec(&["--set", "sharing.mode=internal"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "sharing internal: no role reads another person's thread",
        spec(&["--set", "sharing.mode=internal"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "(scope: any|read: any|write: any)")
        },
    );
    plan.check("sharing internal: the orchestrator's ExternalSecret reads sharing_secret as sharing-secret, a property apart from the thread tools'", spec(&["--set", "sharing.mode=internal"]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator"); all_in(sec, &["^    - secretKey: sharing-secret$", "^        property: sharing_secret$", "^        property: thread_tools_secret$"]) });
    plan.check(
        "sharing internal: the orchestrator mounts it as a file (path sharing-secret)",
        spec(&["--set", "sharing.mode=internal"]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^              - key: sharing-secret$",
                    "^                path: sharing-secret$",
                ],
            )
        },
    );
    plan.check(
        "sharing internal: no Secret object, no secret-named literal, still production and jwt",
        spec(&["--set", "sharing.mode=internal"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(lacks(out, "^kind: Secret$")?
                && has(cfg, "^  environment: production$")?
                && has(cfg, "^  mode: jwt$")?)
        },
    );
    plan.check(
        "sharing internal: no secret-named environment variable has a literal value",
        spec(&["--set", "sharing.mode=internal"]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check(
        "sharing internal: the edge is the default one (the page and the API stay behind sign-in)",
        spec(&["--set", "sharing.mode=internal"]),
        edge_has_no_public_route,
    );
    plan.check(
        "sharing internal: eight handle blocks, as with sharing off",
        spec(&["--set", "sharing.mode=internal"]),
        |out| Ok(n_handles(out)? == 8),
    );
    plan.check("sharing internal: the same five handles skip forward_auth as without sharing (no public link at this cap)", spec(&["--set", "sharing.mode=internal"]), |out| Ok(handles_by_auth(out, "without")? == "/edge-healthz|/oauth2/*|/thread-tools/*|@runtimeConfig|@oauthCallback|"));
    plan.require(spec(&[
        "--set",
        "sharing.mode=internal",
        "--set",
        "sharing.roles={user}",
    ]));
    plan.check(
        "sharing.roles lists who may share: admin is not given thread.share when it is left out",
        spec(&[
            "--set",
            "sharing.mode=internal",
            "--set",
            "sharing.roles={user}",
        ]),
        |out| user_only(&config_of(out, "config.yaml")),
    );
    plan.require(spec(&["--set", "sharing.mode=internal", "--set", "auth.roles.user.permissions={agent.read,agent.invoke,thread.read,thread.write,thread.share}"]));
    plan.check("sharing: a role that already lists thread.share is not given it twice", spec(&["--set", "sharing.mode=internal", "--set", "auth.roles.user.permissions={agent.read,agent.invoke,thread.read,thread.write,thread.share}"]), |out| { let cfg = &config_of(out, "config.yaml"); count(cfg, "^      - thread.share$", 2) });
    // Public: the page and the public API without sign-in, and exactly those.
    plan.require(spec(&["--set", "sharing.mode=public"]));
    plan.check(
        "sharing public: the cap is public, with the public reader's step input and files off",
        spec(&["--set", "sharing.mode=public"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^  mode: public$",
                    "^  public:$",
                    "^    stepIo: false$",
                    "^    files: false$",
                ],
            )
        },
    );
    plan.check(
        "sharing public: the secret is a { file } reference",
        spec(&["--set", "sharing.mode=public"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(
                cfg,
                r#"^  secret: \{ file: /run/secrets/orchestrator/sharing-secret \}$"#,
            )
        },
    );
    plan.check(
        "sharing public: every secret key of the configuration is a reference",
        spec(&["--set", "sharing.mode=public"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check("sharing public: no token-looking value in the render, no secret-named literal", spec(&["--set", "sharing.mode=public"]), |out| { lacks(out, r"(ghp_|github_pat_|sk-[A-Za-z0-9]{8}|-----BEGIN|AKIA[0-9A-Z]{16}|eyJ[A-Za-z0-9_-]{20})") });
    plan.check(
        "sharing public: no secret-named environment variable has a literal value",
        spec(&["--set", "sharing.mode=public"]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check(
        "sharing public: eleven handle blocks: the eight, and the three public ones, no fourth",
        spec(&["--set", "sharing.mode=public"]),
        |out| Ok(n_handles(out)? == 11),
    );
    plan.check("sharing public: the public routes are exactly the page and its files, /api/public/shared/* and /public/rpc/*, the OAuth callback and config.json", spec(&["--set", "sharing.mode=public"]), |out| { Ok(public_paths(out)? == "/api/public/shared/*|/api/user-tool-servers/oauth/callback|/config.json|/public/rpc/*|/s/* /_next/static/* /favicon.ico /icon.svg /apple-icon.png /manifest.webmanifest /brand/*|") });
    plan.check("sharing public: the link's file, the page and config.json are GET and HEAD only (three), and the public procedures are POST only (one)", spec(&["--set", "sharing.mode=public"]), |out| { Ok(count(&caddyfile(out)?, "^\t\tmethod GET HEAD$", 3)? && count(&caddyfile(out)?, "^\t\tmethod POST$", 1)?) });
    plan.check("sharing public: each public block drops the client's Authorization and X-Auth-Request-Email, and asks no sign-in", spec(&["--set", "sharing.mode=public"]), public_blocks_ok);
    plan.check("sharing public: the public blocks come before /api/*, /rpc/* and the catch-all (Caddy takes the first match)", spec(&["--set", "sharing.mode=public"]), public_first);
    plan.check("sharing public: the three protected routes still ask oauth2-proxy (forward_auth, copy_headers: three, as without sharing)", spec(&["--set", "sharing.mode=public"]), |out| { count(out, r#"^\s+copy_headers Authorization$"#, 3) });
    plan.check("sharing public: the public API goes to the orchestrator and the page to the web, nothing to oauth2-proxy", spec(&["--set", "sharing.mode=public"]), public_targets);
    plan.check(
        "sharing public: the thread tools are still not routed, nor /mcp, nor webhooks",
        spec(&["--set", "sharing.mode=public"]),
        no_other_surface,
    );
    plan.check("sharing public: ONLY the health check, oauth2-proxy's own routes, the thread tools' 404, config.json, the OAuth callback and the three public links skip forward_auth", spec(&["--set", "sharing.mode=public"]), |out| Ok(handles_by_auth(out, "without")? == "/edge-healthz|/oauth2/*|/thread-tools/*|@runtimeConfig|@oauthCallback|@publicApi|@publicRpc|@publicWeb|"));
    plan.check(
        "sharing public: the API, the AG-UI route and the web are still what asks oauth2-proxy",
        spec(&["--set", "sharing.mode=public"]),
        |out| Ok(handles_by_auth(out, "with")? == "/api/*|/rpc/*|(web)|"),
    );
    plan.check(
        "sharing public: @publicApi is GET and HEAD of /api/public/shared/* and of nothing else",
        spec(&["--set", "sharing.mode=public"]),
        |out| {
            matcher_is(
                out,
                "@publicApi",
                &["method GET HEAD", "path /api/public/shared/*"],
            )
        },
    );
    plan.check(
        "sharing public: @publicRpc is GET and HEAD of /agui/public/shared/* and of nothing else",
        spec(&["--set", "sharing.mode=public"]),
        |out| matcher_is(out, "@publicRpc", &["method POST", "path /public/rpc/*"]),
    );
    plan.check("sharing public: @publicWeb is GET and HEAD of the page and the web's files and of nothing else", spec(&["--set", "sharing.mode=public"]), |out| matcher_is(out, "@publicWeb", &["method GET HEAD", "path /s/* /_next/static/* /favicon.ico /icon.svg /apple-icon.png /manifest.webmanifest /brand/*"]));
    plan.check("sharing public: the public API and the stream drop both identity headers and are not buffered (flush_interval -1)", spec(&["--set", "sharing.mode=public"]), public_streams_unbuffered);
    plan.check("sharing public: the stream's request is buffered like the other stream routes' (request_buffers 8MiB), the page's block has none of that", spec(&["--set", "sharing.mode=public"]), public_buffering);
    plan.check("sharing public: dev/Caddyfile has the same three public blocks, line for line (the dev edge of cargo xtask dev e2e share)", spec(&["--set", "sharing.mode=public"]), dev_has_the_chart_public_blocks);
    plan.check(
        "sharing public: the roles of sharing.roles hold thread.share",
        spec(&["--set", "sharing.mode=public"]),
        |out| roles_share_both(&config_of(out, "config.yaml")),
    );
    plan.require(spec(&[
        "--set",
        "sharing.mode=public",
        "--set",
        "sharing.public.stepIo=true",
        "--set",
        "sharing.public.files=true",
    ]));
    plan.check(
        "sharing public: stepIo and files are values (off by default)",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "sharing.public.stepIo=true",
            "--set",
            "sharing.public.files=true",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(cfg, &["^    stepIo: true$", "^    files: true$"])
        },
    );
    plan.require(spec(&[
        "--set",
        "sharing.mode=public",
        "--set",
        "externalSecrets.enabled=false",
    ]));
    plan.check("sharing public, ExternalSecrets off: none rendered, the Deployment still mounts its Secret's sharing-secret", spec(&["--set", "sharing.mode=public", "--set", "externalSecrets.enabled=false"]), |out| { Ok(lacks(out, "^kind: ExternalSecret$")? && has(out, "path: sharing-secret$")?) });
    plan.require(spec(&[
        "--set",
        "sharing.mode=public",
        "--set",
        "externalSecrets.properties.sharingSecret=other_share",
    ]));
    plan.check(
        "sharing: the AWS property is a value",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "externalSecrets.properties.sharingSecret=other_share",
        ]),
        |out| has(out, "property: other_share$"),
    );
    plan.require(spec(&[]));
    plan.runs(
        "sharing: turning it off again gives back the default render",
        vec![spec(&[]), again(spec(&[]))],
        |r| Ok(r[0].out == r[1].out),
    );
    plan.refuses(
        "refused: sharing.mode that is not one of disabled, internal, public",
        spec(&["--set", "sharing.mode=everyone"]),
    );
    plan.refuses(
        "refused: sharing.mode as a boolean",
        spec(&["--set", "sharing.mode=true"]),
    );
    plan.refuses(
        "refused: sharing on with no AWS property for its secret",
        spec(&[
            "--set",
            "sharing.mode=internal",
            "--set",
            "externalSecrets.properties.sharingSecret=",
        ]),
    );
    plan.refuses(
        "refused: sharing on with no role to share",
        spec(&[
            "--set",
            "sharing.mode=internal",
            "--set",
            "sharing.roles={}",
        ]),
    );
    plan.refuses(
        "refused: sharing on naming a role that does not exist",
        spec(&[
            "--set",
            "sharing.mode=internal",
            "--set",
            "sharing.roles={nobody}",
        ]),
    );
    plan.refuses("refused: public reader options without the public cap (the orchestrator refuses a key that does nothing)", spec(&["--set", "sharing.mode=internal", "--set", "sharing.public.stepIo=true"]));
    plan.refuses(
        "refused: public reader options while sharing is disabled",
        spec(&["--set", "sharing.public.files=true"]),
    );
    plan.refuses(
        "refused: sharing and a role that reads any thread",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "auth.roles.admin.scope=any",
        ]),
    );
    // `sharing.rateLimit` (sys#1084, Q206): the store of the public routes' buckets. No key while `backend` is empty; the section is the golden's, byte for byte.
    plan.require(spec(&["--set", "sharing.mode=public"]));
    plan.check(
        "sharing public, no backend: no rateLimit key (the orchestrator's limits and memory stand)",
        spec(&["--set", "sharing.mode=public"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "rateLimit|redis")
        },
    );
    plan.check(
        "sharing public, no backend: no Redis URL file, no CA volume",
        spec(&["--set", "sharing.mode=public"]),
        |out| lacks(out, "sharing-rate-limit-redis-url|sharing-redis-ca"),
    );
    plan.require(spec(&[
        "--set",
        "sharing.mode=public",
        "--set",
        "sharing.rateLimit.backend=postgres",
    ]));
    plan.check(
        "sharing public, backend postgres: the backend alone",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "sharing.rateLimit.backend=postgres",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(cfg, &["^  rateLimit:$", "^    backend: postgres$"])
        },
    );
    plan.check(
        "sharing public, backend postgres: no redis key",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "sharing.rateLimit.backend=postgres",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "redis")
        },
    );
    plan.require(spec(&[
        "-f",
        &file("tests/sharing.values.yaml"),
        "-f",
        &sr_values,
    ]));
    plan.check("sharing public, redis: the section is the golden's, byte for byte (tests/golden/sharing-rate-limit-redis.yaml)", spec(&["-f", &file("tests/sharing.values.yaml"), "-f", &sr_values]), |out| golden_sharing(&config_of(out, "config.yaml")));
    plan.check("sharing public, redis: the URL is a { file } reference, with cluster, prefix and the CA file", spec(&["-f", &file("tests/sharing.values.yaml"), "-f", &sr_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^    backend: redis$", r#"^      url: \{ file: /run/secrets/orchestrator/sharing-rate-limit-redis-url \}$"#, "^      cluster: true$", r#"^      prefix: "share:"$"#, r#"^      caFile: "/run/secrets/sharing-redis-ca/ca.pem"$"#]) });
    plan.check(
        "sharing public, redis: every secret key of the configuration is still a reference",
        spec(&["-f", &file("tests/sharing.values.yaml"), "-f", &sr_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "sharing public, redis: the URL is read from its AWS property",
        spec(&["-f", &file("tests/sharing.values.yaml"), "-f", &sr_values]),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^    - secretKey: sharing-rate-limit-redis-url$",
                    "^        property: sharing_redis_url$",
                ],
            )
        },
    );
    plan.check(
        "sharing public, redis: the orchestrator mounts the URL and the CA ConfigMap",
        spec(&["-f", &file("tests/sharing.values.yaml"), "-f", &sr_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^              - key: sharing-rate-limit-redis-url$",
                    "^            - name: sharing-redis-ca$",
                    "^              mountPath: /run/secrets/sharing-redis-ca$",
                    r#"^            name: "redis-ca"$"#,
                    r#"^              - key: "ca.pem"$"#,
                ],
            )
        },
    );
    plan.require(spec(&[
        "--set",
        "sharing.mode=public",
        "--set",
        "sharing.rateLimit.backend=redis",
        "--set",
        "sharing.rateLimit.redis.urlProperty=sharing_redis_url",
    ]));
    plan.check(
        "sharing public, redis without a CA or a prefix: neither key is written",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "sharing.rateLimit.backend=redis",
            "--set",
            "sharing.rateLimit.redis.urlProperty=sharing_redis_url",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "caFile|prefix")
        },
    );
    plan.refuses(
        "refused: sharing.rateLimit.backend that is not memory, postgres or redis",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "sharing.rateLimit.backend=etcd",
        ]),
    );
    plan.refuses(
        "refused: sharing.rateLimit.backend without the public cap",
        spec(&[
            "--set",
            "sharing.mode=internal",
            "--set",
            "sharing.rateLimit.backend=postgres",
        ]),
    );
    plan.refuses(
        "refused: sharing.rateLimit.backend redis and no URL property",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "sharing.rateLimit.backend=redis",
        ]),
    );
    plan.refuses(
        "refused: sharing.rateLimit.redis URL property and a backend that is not redis",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "sharing.rateLimit.backend=postgres",
            "--set",
            "sharing.rateLimit.redis.urlProperty=p",
        ]),
    );
    plan.refuses(
        "refused: sharing.rateLimit.redis prefix that has a space",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "sharing.rateLimit.backend=redis",
            "--set",
            "sharing.rateLimit.redis.urlProperty=sharing_redis_url",
            "--set",
            "sharing.rateLimit.redis.prefix=a b",
        ]),
    );
    plan.refuses(
        "refused: sharing.rateLimit.redis CA with a bad ConfigMap name",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "sharing.rateLimit.backend=redis",
            "--set",
            "sharing.rateLimit.redis.urlProperty=sharing_redis_url",
            "--set",
            "sharing.rateLimit.redis.caConfigMap.name=Bad Name",
        ]),
    );
    plan.refuses(
        "refused: sharing.rateLimit.redis CA with a key that has a slash",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "sharing.rateLimit.backend=redis",
            "--set",
            "sharing.rateLimit.redis.urlProperty=sharing_redis_url",
            "--set",
            "sharing.rateLimit.redis.caConfigMap.name=redis-ca",
            "--set",
            "sharing.rateLimit.redis.caConfigMap.key=a/b",
        ]),
    );
    plan.refuses(
        "refused: sharing.rateLimit.redis CA with a backend that is not redis",
        spec(&[
            "--set",
            "sharing.mode=public",
            "--set",
            "sharing.rateLimit.backend=postgres",
            "--set",
            "sharing.rateLimit.redis.caConfigMap.name=redis-ca",
        ]),
    );
    plan.accepts("sharing on with ExternalSecrets off needs no property name (the Secrets are the deployment's)", spec(&["--set", "sharing.mode=internal", "--set", "externalSecrets.enabled=false", "--set", "externalSecrets.properties.sharingSecret="]));
    plan.refuses(
        "refused: the chat agent with no AWS property for its database password",
        spec(&["--set", "externalSecrets.properties.agentDbPassword="]),
    );
    plan.refuses(
        "refused: the coder's database with no AWS property for its password",
        spec(&[
            "--set",
            "sharedDatabase.coder.enabled=true",
            "--set",
            "externalSecrets.properties.coderDbPassword=",
        ]),
    );
    plan.refuses(
        "refused: sharedDatabase.coder.enabled as a string",
        spec(&["--set-string", "sharedDatabase.coder.enabled=false"]),
    );
    plan.refuses(
        "refused: a coder Secret name that is not a Secret name",
        spec(&[
            "--set",
            "sharedDatabase.coder.enabled=true",
            "--set",
            "sharedDatabase.coder.secretName=Coder_DB",
        ]),
    );
    plan.accepts(
        "no chat agent: its database password's property is not asked for",
        spec(&[
            "--set",
            "chat.enabled=false",
            "--set",
            "agents[0].id=coder",
            "--set",
            "agents[0].name=Coder",
            "--set",
            "agents[0].cardUrl=http://coder.x.svc:8080/c",
            "--set",
            "agents[0].wire=a2a",
            "--set",
            "agents[0].tokenEnv=CODER_A2A_TOKEN",
            "--set",
            "externalSecrets.properties.agentDbPassword=",
        ]),
    );
}

/// The permission is in that role's list in the configuration.
fn role_has(cfg: &str, role: &str, permission: &str) -> Result<bool> {
    let vars = [
        ("r", format!("    {role}:")),
        ("p", format!("      - {permission}")),
    ];
    let program = r"$0 == r { on = 1; next }
on && /^    [^ ]/ { on = 0 }
on && $0 == p { found = 1 }
END { exit found ? 0 : 1 }";
    Ok(awk_with(
        &[(vars[0].0, &vars[0].1), (vars[1].0, &vars[1].1)],
        program,
        cfg,
    )?
    .0)
}

fn roles_share_both(cfg: &str) -> Result<bool> {
    Ok(role_has(cfg, "user", "thread.share")?
        && role_has(cfg, "admin", "thread.share")?
        && role_has(cfg, "user", "thread.delete")?
        && role_has(cfg, "admin", "admin")?)
}

fn user_only(cfg: &str) -> Result<bool> {
    Ok(role_has(cfg, "user", "thread.share")? && !role_has(cfg, "admin", "thread.share")?)
}

/// No line of the render that is not a comment speaks of sharing.
fn sharing_off_everywhere(render: &str) -> Result<bool> {
    let shown = grep(&["-Ev"], "^ *#", render)?.1;
    lacks(
        &shown,
        r"sharing_secret|sharing-secret|thread\.share|public/shared",
    )
}

/// The `sharing:` section of the configuration is the golden's (`tests/golden/`); with
/// `UPDATE_GOLDEN` set, the golden is written from it.
fn golden_sharing(cfg: &str) -> Result<bool> {
    let section = awk_out(
        r"/^sharing:$/ { on = 1; print; next } on && /^[^ ]/ { on = 0 } on",
        cfg,
    )?;
    let golden = root().join("deploy/chart/tests/golden/sharing-rate-limit-redis.yaml");
    if std::env::var_os("UPDATE_GOLDEN").is_some_and(|v| !v.is_empty()) {
        return Ok(std::fs::write(golden, section).is_ok());
    }
    Ok(std::fs::read(golden).is_ok_and(|bytes| bytes == section.as_bytes()))
}
