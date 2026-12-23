//! Calls from the apps (ADR 0047): `orchestrator.cors.allowedOrigins`, empty by default.
//!
//! Empty: no `cors` key and no preflight route. With origins (only in browser mode): the orchestrator
//! answers CORS for exactly those, and the edge passes a preflight of /api or /agui (OPTIONS with
//! Origin and Access-Control-Request-Method, no credentials) to it without oauth2-proxy; everything
//! else is routed as before.

use anyhow::{Context, Result};

use super::caddy::{caddyfile, in_block, matcher_has, not_in_block};
use super::text::{all_in, config_of, count, has, lacks};
use super::{Chart, Plan};
use super::{awk, grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    plan.require(spec(&[]));
    plan.check(
        "cors off (default): the configuration has no cors section",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^  cors:")
        },
    );
    plan.check("cors off (default): no preflight route", spec(&[]), |out| {
        lacks(out, "@preflight")
    });
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.cors.allowedOrigins is empty by default",
            move || {
                let values = std::fs::read_to_string(&values).context("read values.yaml")?;
                Ok(grep(
                    &["-qx"],
                    r"    allowedOrigins: \[\]",
                    &grep(&["-A1"], "^  cors:", &values)?.1,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&["--set", "auth.browser.enabled=true"]));
    plan.require(spec(&[
        "--set",
        "auth.browser.enabled=true",
        "--set",
        "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
    ]));
    plan.check(
        "cors on: the orchestrator allows exactly the listed origins (server.cors)",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^  cors:$",
                    "^    allowedOrigins:$",
                    r#"^      - "tauri://localhost"$"#,
                    r#"^      - "http://tauri.localhost"$"#,
                ],
            )
        },
    );
    plan.check(
        "cors on: no wildcard origin anywhere",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(!has(cfg, r#"allowedOrigins:.*\*|- "\*""#)?)
        },
    );
    plan.check(
        "cors on: ... OPTIONS only",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
        ]),
        |out| matcher_has(out, "@preflight", "method OPTIONS"),
    );
    plan.check(
        "cors on: ... /api/* and /rpc/* only",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
        ]),
        |out| matcher_has(out, "@preflight", "path /api/* /rpc/*"),
    );
    plan.check(
        "cors on: ... with an Origin",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
        ]),
        |out| matcher_has(out, "@preflight", "header Origin *"),
    );
    plan.check(
        "cors on: ... and an Access-Control-Request-Method",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
        ]),
        |out| matcher_has(out, "@preflight", "header Access-Control-Request-Method *"),
    );
    plan.check(
        "cors on: the preflight goes to the orchestrator",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
        ]),
        |out| in_block(out, "@preflight", "another-agentic-orchestrator:8080"),
    );
    plan.check(
        "cors on: ... with no sign-in and no credential riding along",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
        ]),
        |out| not_in_block(out, "@preflight", "forward_auth|copy_headers|oauth2-proxy"),
    );
    plan.check(
        "cors on: ... Authorization removed",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
        ]),
        |out| in_block(out, "@preflight", "header_up -Authorization"),
    );
    plan.check(
        "cors on: the preflight route is declared before /api/* and /rpc/*",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
        ]),
        preflight_before_api,
    );
    plan.check("cors on: /api/* and /rpc/* are still behind forward_auth for what is neither DPoP nor a preflight", spec(&["--set", "auth.browser.enabled=true", "--set", "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}"]), |out| { count(out, r#"^\s+copy_headers Authorization$"#, 2) });
    plan.require(spec(&[
        "--set",
        "auth.browser.enabled=true",
        "--set-json",
        "orchestrator.cors.allowedOrigins=[]",
    ]));
    plan.runs(
        "cors: an empty list again gives back the browser render, byte for byte",
        vec![
            spec(&[
                "--set",
                "auth.browser.enabled=true",
                "--set-json",
                "orchestrator.cors.allowedOrigins=[]",
            ]),
            spec(&["--set", "auth.browser.enabled=true"]),
        ],
        |r| Ok(r[0].out == r[1].out),
    );
    plan.require(spec(&[]));
    plan.refuses("refused: orchestrator.cors.allowedOrigins without auth.browser.enabled (the apps send DPoP)", spec(&["--set", "orchestrator.cors.allowedOrigins={tauri://localhost}"]));
    plan.refuses(
        "refused: orchestrator.cors.allowedOrigins with a wildcard",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={*}",
        ]),
    );
    plan.refuses(
        "refused: orchestrator.cors.allowedOrigins with a path",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={https://a.example/app}",
        ]),
    );
    plan.refuses(
        "refused: orchestrator.cors.allowedOrigins with a trailing slash",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={https://a.example/}",
        ]),
    );
    plan.refuses(
        "refused: orchestrator.cors.allowedOrigins as a string",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set-string",
            "orchestrator.cors.allowedOrigins=tauri://localhost",
        ]),
    );
    // What the production orchestrator would refuse at startup (exit 78, a crashloop) is refused here instead.
    plan.refuses(
        "refused: orchestrator.cors.allowedOrigins with http:// off this machine",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={http://chat.example}",
        ]),
    );
    plan.refuses(
        "refused: orchestrator.cors.allowedOrigins with https's default port",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={https://chat.example:443}",
        ]),
    );
    plan.refuses(
        "refused: orchestrator.cors.allowedOrigins with http's default port",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "orchestrator.cors.allowedOrigins={http://localhost:80}",
        ]),
    );
    plan.accepts("orchestrator.cors.allowedOrigins takes http:// of this machine (a loopback port, a name under .localhost)", spec(&["--set", "auth.browser.enabled=true", "--set", "orchestrator.cors.allowedOrigins={http://127.0.0.1:1420,http://tauri.localhost,https://chat.example:8443}"]));
    // The issuer's origin is written into the web's policy header as it is (WEB_CSP_CONNECT_SRC): nothing but an origin gets there.
    plan.refuses(
        "refused: auth.browser.enabled with an issuer whose origin carries a ;",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "auth.issuer=https://id.example;script-src/realms/v",
        ]),
    );
    plan.refuses(
        "refused: auth.browser.enabled with an issuer whose origin carries a quote",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "auth.issuer=https://id.example'x/realms/v",
        ]),
    );
    plan.refuses(
        "refused: auth.browser.enabled with an issuer whose origin carries a space",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "auth.issuer=https://id.example x/realms/v",
        ]),
    );
}

/// The preflight route is declared before `/api/*` and `/rpc/*`.
fn preflight_before_api(render: &str) -> Result<bool> {
    let handles = grep(&["-E"], "^\thandle ", &caddyfile(render)?)?.1;
    Ok(awk(
        r#"{ o = o $2 "|" } END { exit (o ~ /@preflight.*\/api\/\*.*\/rpc\/\*/) ? 0 : 1 }"#,
        &handles,
    )?
    .0)
}
