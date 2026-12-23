//! The Platform API under /v1.

use anyhow::Result;

use super::caddy::{caddyfile, in_block, matcher_is, not_in_block};
use super::text::{awk_out, count, doc, has, lacks, read};
use super::{Chart, Plan};
use super::{awk, grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let bff_values = file("tests/bff-only.values.yaml");
    let edge_values = file("tests/edge-stamp.values.yaml");
    let ext_values = file("tests/web-external-edge.values.yaml");
    let ext: [&str; 6] = ["-f", &bff_values, "-f", &edge_values, "-f", &ext_values];
    let pf_url: [&str; 2] = [
        "--set",
        "web.platformApiUrl=https://agentic.servers.segning.pro",
    ];
    let pf_up: [&str; 2] = [
        "--set",
        "edge.platformApiUpstream=aap-operator-api.platform.svc:8080",
    ];
    let pf: [&str; 4] = [
        "--set",
        "web.platformApiUrl=https://agentic.servers.segning.pro",
        "--set",
        "edge.platformApiUpstream=aap-operator-api.platform.svc:8080",
    ];
    // Off by default. On, the edge sends `/v1/*` on the app's own host to the Platform API's Service behind the sign-in of `/rpc`, and the web's
    // /config.json names that host; nothing else of the platform is reachable.
    // pf_block <matcher>: the block has the upstream, keeps the body limit of /rpc and drops the identity header and the cookie.
    plan.require(spec(&[]));
    {
        let values = file("values.yaml");
        plan.plain(
            "platform API off (default): both values are empty",
            move || {
                let values = read(&values)?;
                Ok(grep(&["-qx"], r#"  platformApiUrl: """#, &values)?.0
                    && grep(&["-qx"], r#"  platformApiUpstream: """#, &values)?.0)
            },
        );
    }
    plan.check(
        "platform API off (default): no /v1 route and no platformApiUrl anywhere",
        spec(&[]),
        |out| lacks(out, "(/v1[/ *]|platformApiUrl|@platform)"),
    );
    plan.require(spec(&pf));
    plan.check(
        "platform API on: the /v1 handle is behind forward_auth",
        spec(&pf),
        |out| {
            in_block(
                out,
                "/v1/*",
                "forward_auth another-agentic-oauth2-proxy:4180",
            )
        },
    );
    plan.check(
        "platform API on: ... copying Authorization from it",
        spec(&pf),
        |out| in_block(out, "/v1/*", "copy_headers Authorization"),
    );
    plan.check("platform API on: ... to the platform, with /rpc's buffering, without the identity header and the session cookie", spec(&pf), |out| pf_block(out, "/v1/*"));
    plan.check("platform API on: a raw target that is not plain /v1 segments is refused (dot segments, encodings, doubled slashes)", spec(&pf), pf_refuses);
    plan.check(
        "platform API on: the platform is named by the /v1 handle alone",
        spec(&pf),
        |out| pf_only(out, 1),
    );
    plan.check(
        "platform API on, cookie mode: no DPoP route for /v1",
        spec(&pf),
        |out| Ok(!grep(&["-q"], "@platformDpop", out)?.0),
    );
    plan.check(
        "platform API on: /config.json names the app's own host, nothing else",
        spec(&pf),
        |out| {
            has(
                &doc(out, "ConfigMap", "another-agentic-web-config"),
                r#"^    \{"platformApiUrl":"https://agentic\.servers\.segning\.pro"\}$"#,
            )
        },
    );
    plan.check(
        "platform API on: the web mounts it and restarts when it changes",
        spec(&pf),
        |out| {
            Ok(grep(&["-q"], "mountPath: /srv/config.json", out)?.0
                && grep(&["-q"], "^        checksum/config: ", out)?.0)
        },
    );
    plan.check(
        "platform API on: the web's content security policy is not widened",
        spec(&pf),
        |out| lacks(out, "WEB_CSP_CONNECT_SRC"),
    );
    plan.require(spec(
        &[&pf[..], &["--set", "auth.browser.enabled=true"][..]].concat(),
    ));
    plan.check("platform API on, tokens in the browser: a DPoP request goes straight to the platform, which verifies it", spec(&[&pf[..], &["--set", "auth.browser.enabled=true"][..]].concat()), |out| pf_block(out, "@platformDpop"));
    plan.check("platform API on, tokens in the browser: ... keeping Authorization, asking oauth2-proxy nothing", spec(&[&pf[..], &["--set", "auth.browser.enabled=true"][..]].concat()), |out| not_in_block(out, "@platformDpop", "(header_up -Authorization|header_up -DPoP|forward_auth|oauth2-proxy)"));
    plan.check(
        "platform API on, tokens in the browser: ... only under /v1, only for the DPoP scheme",
        spec(&[&pf[..], &["--set", "auth.browser.enabled=true"][..]].concat()),
        |out| {
            matcher_is(
                out,
                "@platformDpop",
                &["path /v1/*", r#"header Authorization "DPoP *""#],
            )
        },
    );
    plan.check("platform API on, tokens in the browser: any other /v1 request is still behind forward_auth", spec(&[&pf[..], &["--set", "auth.browser.enabled=true"][..]].concat()), |out| in_block(out, "/v1/*", "forward_auth another-agentic-oauth2-proxy:4180"));
    plan.check("platform API on, tokens in the browser: the raw target is still checked, before the DPoP route", spec(&[&pf[..], &["--set", "auth.browser.enabled=true"][..]].concat()), |out| Ok(awk("/handle @platformRefused/ { r = NR } /handle @platformDpop/ { d = NR } END { exit !(r && d && r < d) }", out)?.0));
    plan.check("platform API on, tokens in the browser: the platform is named by the two /v1 handles alone", spec(&[&pf[..], &["--set", "auth.browser.enabled=true"][..]].concat()), |out| pf_only(out, 2));
    plan.require(spec(
        &[
            &ext[..],
            &["--set", "web.platformApiUrl=https://api.example.org"][..],
        ]
        .concat(),
    ));
    plan.check("platform API behind an external edge: /config.json names it beside the API origin, and that edge routes /v1", spec(&[&ext[..], &["--set", "web.platformApiUrl=https://api.example.org"][..]].concat()), |out| has(&doc(out, "ConfigMap", "another-agentic-web-config"), r#"^    \{"apiOrigin":"https://api\.example\.org",.*"platformApiUrl":"https://api\.example\.org",.*\}$"#));
    plan.check(
        "platform API behind an external edge: this chart renders no route to the platform",
        spec(
            &[
                &ext[..],
                &["--set", "web.platformApiUrl=https://api.example.org"][..],
            ]
            .concat(),
        ),
        |out| Ok(!grep(&["-q"], "another-agentic-edge", out)?.0),
    );
    plan.refused_says(
        "web.platformApiUrl needs edge.platformApiUpstream",
        "platform API: an address without an upstream",
        spec(&pf_url),
    );
    plan.refused_says(
        "edge.platformApiUpstream needs web.platformApiUrl",
        "platform API: an upstream without an address",
        spec(&pf_up),
    );
    plan.refused_says(
        "web.platformApiUrl must be https://agentic.servers.segning.pro",
        "platform API: another host than the app's",
        spec(
            &[
                &pf_up[..],
                &["--set", "web.platformApiUrl=https://platform.example.org"][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "web.platformApiUrl must be https://agentic.servers.segning.pro",
        "platform API: an http address",
        spec(
            &[
                &pf_up[..],
                &[
                    "--set",
                    "web.platformApiUrl=http://agentic.servers.segning.pro",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "web.platformApiUrl must be https://agentic.servers.segning.pro",
        "platform API: an address with /v1",
        spec(
            &[
                &pf_up[..],
                &[
                    "--set",
                    "web.platformApiUrl=https://agentic.servers.segning.pro/v1",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "edge.platformApiUpstream must be a Service of this cluster",
        "platform API: an upstream with a scheme",
        spec(
            &[
                &pf_url[..],
                &[
                    "--set",
                    "edge.platformApiUpstream=http://aap-operator-api.platform.svc:8080",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "edge.platformApiUpstream must be a Service of this cluster",
        "platform API: an upstream outside the cluster, which would carry tokens in the clear",
        spec(
            &[
                &pf_url[..],
                &[
                    "--set",
                    "edge.platformApiUpstream=platform.example.org:8080",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "edge.platformApiUpstream must be a Service of this cluster",
        "platform API: an upstream without a port",
        spec(
            &[
                &pf_url[..],
                &[
                    "--set",
                    "edge.platformApiUpstream=aap-operator-api.platform.svc",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "edge.platformApiUpstream must be a Service of this cluster",
        "platform API: a port no socket has",
        spec(
            &[
                &pf_url[..],
                &[
                    "--set",
                    "edge.platformApiUpstream=aap-operator-api.platform.svc:70000",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "edge.platformApiUpstream must be a Service of this cluster",
        "platform API: a second Caddy word in the upstream",
        spec(
            &[
                &pf_url[..],
                &["--set", "edge.platformApiUpstream=a:80 b:80"][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "edge.platformApiUpstream must be a Service of this cluster",
        "platform API: a second line in the upstream",
        spec(
            &[
                &pf_url[..],
                &["--set-json", r#"edge.platformApiUpstream="a:80\n}""#][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "web.platformApiUrl must be a string",
        "platform API: an address that is not a string",
        spec(&[&pf_up[..], &["--set", "web.platformApiUrl=true"][..]].concat()),
    );
    plan.refused_says(
        "web.platformApiUrl needs web.enabled: true",
        "platform API: with the web off",
        spec(&[
            "-f",
            &bff_values,
            "--set",
            "web.platformApiUrl=https://agentic.servers.segning.pro",
        ]),
    );
    plan.refused_says(
        "web.platformApiUrl with edge.enabled: false needs web.apiOrigin",
        "platform API: with the edge off and no external edge",
        spec(&[
            "-f",
            &bff_values,
            "--set",
            "web.enabled=true",
            "--set",
            "web.platformApiUrl=https://agentic.servers.segning.pro",
        ]),
    );
    plan.refused_says(
        "edge.platformApiUpstream needs edge.enabled: true",
        "platform API: an upstream with the edge off",
        spec(
            &[
                &ext[..],
                &["--set", "web.platformApiUrl=https://api.example.org"][..],
                &pf_up[..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "web.platformApiUrl must be web.apiOrigin",
        "platform API: behind an external edge, another origin than the API's",
        spec(
            &[
                &ext[..],
                &["--set", "web.platformApiUrl=https://platform.example.org"][..],
            ]
            .concat(),
        ),
    );
}

/// The `@platformRefused` matcher as the Caddyfile holds it.
const REFUSAL: &str = "\t@platformRefused {\n\t\tpath /v1/*\n\t\tnot vars_regexp {http.request.orig_uri} `^/v1(/[A-Za-z0-9_~-][A-Za-z0-9._~-]*)+(\\?.*)?$`\n\t}";

/// The block has the upstream, keeps the body limit of /rpc and drops the identity header and the
/// cookie.
fn pf_block(render: &str, matcher: &str) -> Result<bool> {
    for fixed in [
        "aap-operator-api.platform.svc:8080",
        "request_buffers 8MiB",
        "flush_interval -1",
        "header_up -X-Auth-Request-Email",
        "header_up -Cookie",
    ] {
        if !in_block(render, matcher, fixed)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A raw target that is not plain /v1 segments is answered with 404.
fn pf_refuses(render: &str) -> Result<bool> {
    let program =
        r#"$0 == "\t@platformRefused {" { on = 1 } on { print } on && $0 == "\t}" { exit }"#;
    let matcher = awk_out(program, &caddyfile(render)?)?;
    Ok(matcher.trim_end_matches('\n') == REFUSAL
        && in_block(render, "@platformRefused", r#"respond "not found" 404"#)?)
}

/// The platform's Service is named on exactly `lines` lines of the Caddyfile.
fn pf_only(render: &str, lines: usize) -> Result<bool> {
    count(&caddyfile(render)?, "aap-operator-api", lines)
}
