//! The edge's Caddyfile in a render, and what its routes say: the shell's `caddyfile`, `block`,
//! `matcher_is` and their neighbours, with the same `awk` programs on the same text.

use anyhow::{Context, Result};

use super::text::doc;
use super::{awk, awk_with, grep, pipe};
use crate::util::root;

/// The edge's Caddyfile, from its ConfigMap (the lines are indented by four spaces; Caddy's own
/// indent is tabs). Comments are left out: they say what the routes are, in the words the checks
/// look for.
pub fn caddyfile(render: &str) -> Result<String> {
    let mut indented = String::new();
    for line in doc(render, "ConfigMap", "another-agentic-edge").lines() {
        if let Some(line) = line.strip_prefix("    ") {
            indented.push_str(line);
            indented.push('\n');
        }
    }
    uncommented(&indented)
}

fn uncommented(text: &str) -> Result<String> {
    Ok(grep(&["-Ev"], "^\t*#", text)?.1)
}

/// The number of `handle` blocks that have a matcher or are the catch-all.
pub fn n_handles(render: &str) -> Result<usize> {
    Ok(grep(&["-Ec"], "^\thandle ", &caddyfile(render)?)?
        .1
        .trim()
        .parse()?)
}

/// One `handle` block, up to the closing brace at its own indent.
fn handle_block(render: &str, matcher: &str) -> Result<String> {
    let program =
        "$0 == \"\\thandle \" h \" {\" { on = 1 } on { print } on && $0 == \"\\t}\" { on = 0 }";
    Ok(awk_with(&[("h", matcher)], program, &caddyfile(render)?)?.1)
}

/// One `handle` of the Caddyfile (`handle {` for the catch-all, asked for as ""), up to its closing
/// tab-brace.
fn block(render: &str, matcher: &str) -> Result<String> {
    let program = r#"$0 == t "handle " (h == "" ? "{" : h " {") { on = 1 }
on { print }
on && $0 == t "}" { on = 0 }"#;
    Ok(awk_with(&[("h", matcher), ("t", "\t")], program, &caddyfile(render)?)?.1)
}

/// The block has that fixed text.
pub fn in_block(render: &str, matcher: &str, fixed: &str) -> Result<bool> {
    Ok(grep(&["-Fq"], fixed, &block(render, matcher)?)?.0)
}

/// The block has no match of the extended pattern.
pub fn not_in_block(render: &str, matcher: &str, pattern: &str) -> Result<bool> {
    Ok(!grep(&["-Eq"], pattern, &block(render, matcher)?)?.0)
}

/// The lines of the named matcher (`@name {` ... `}`).
fn matcher(render: &str, name: &str) -> Result<String> {
    let program = r#"$0 == t m " {" { on = 1; next } on && $0 == t "}" { on = 0 } on { print }"#;
    Ok(awk_with(&[("m", name), ("t", "\t")], program, &caddyfile(render)?)?.1)
}

/// The named matcher has that line.
pub fn matcher_has(render: &str, name: &str, fixed: &str) -> Result<bool> {
    Ok(grep(&["-Fq"], fixed, &matcher(render, name)?)?.0)
}

/// The named matcher is exactly these lines, in this order.
pub fn matcher_is(render: &str, name: &str, lines: &[&str]) -> Result<bool> {
    let program = r#"$0 == t m " {" { on = 1; next } on && $0 == t "}" { on = 0 } on { sub("^" t t, ""); print }"#;
    let got = awk_with(&[("m", name), ("t", "\t")], program, &caddyfile(render)?)?.1;
    Ok(got.trim_end_matches('\n') == lines.join("\n"))
}

/// The matchers of the `handle` blocks that do (`with`) or do not (`without`) ask oauth2-proxy
/// (`forward_auth`), in the order of the file and each followed by a bar (the catch-all is
/// `(web)`). Every route that skips the sign-in is NAMED by the checks that use it, so a route added
/// to the Caddyfile later fails them until its place in the list is argued: nothing else skips the
/// sign-in.
pub fn handles_by_auth(render: &str, want: &str) -> Result<String> {
    let program = r#"$0 ~ "^" t "handle " { h = ($2 == "{") ? "(web)" : $2; auth = 0; on = 1; next }
on && $0 ~ "^" t t "forward_auth " { auth = 1 }
on && $0 == t "}" { on = 0; if ((want == "with") == (auth == 1)) o = o h "|" }
END { print o }"#;
    let out = awk_with(&[("want", want), ("t", "\t")], program, &caddyfile(render)?)?.1;
    Ok(out.trim_end_matches('\n').to_string())
}

/// The two routes of every edge that ask for no sign-in and are not sharing's: the web's runtime
/// configuration (`@runtimeConfig`) and the OAuth callback of a person's own MCP server
/// (`@oauthCallback`, ADR 0046); both are left out here, and checked on their own below.
pub fn edge_has_no_public_route(render: &str) -> Result<bool> {
    let program = r#"/^\t(@runtimeConfig|handle @runtimeConfig|@oauthCallback|handle @oauthCallback) \{$/ { skip = 1 } !skip { print } skip && $0 == "\t}" { skip = 0 }"#;
    let rest = awk(program, &caddyfile(render)?)?.1;
    Ok(!grep(
        &["-Eq"],
        r"header_up -Authorization|public/shared|handle @public|/s/\*",
        &rest,
    )?
    .0)
}

/// `/config.json` is read with no sign-in, GET and HEAD only, from the web.
pub fn runtime_config_public(render: &str) -> Result<bool> {
    let b = handle_block(render, "@runtimeConfig")?;
    let m = matcher(render, "@runtimeConfig")?;
    Ok(grep(&["-Fq"], "another-agentic-web:3000", &b)?.0
        && grep(&["-Fq"], "header_up -Authorization", &b)?.0
        && !grep(&["-Eq"], "forward_auth|copy_headers|oauth2-proxy", &b)?.0
        && grep(&["-Fq"], "method GET HEAD", &m)?.0
        && grep(&["-Fq"], "path /config.json", &m)?.0)
}

/// The OAuth callback of a person's own MCP server (ADR 0046): exactly `GET` of one path, to the
/// orchestrator, no identity carried, no sign-in asked.
pub fn oauth_callback_exact(render: &str) -> Result<bool> {
    let at = "@oauthCallback";
    Ok(matcher_is(
        render,
        at,
        &["method GET", "path /api/user-tool-servers/oauth/callback"],
    )? && in_block(render, at, "another-agentic-orchestrator:8080")?
        && in_block(render, at, "header_up -Authorization")?
        && in_block(render, at, "header_up -X-Auth-Request-Email")?
        && not_in_block(
            render,
            at,
            "forward_auth|copy_headers|oauth2-proxy|another-agentic-web",
        )?)
}

/// No other route under /api/user-tool-servers is public: a `path` of the file that names the
/// prefix is the callback's, and only that.
pub fn no_other_user_tool_path(render: &str) -> Result<bool> {
    let caddy = caddyfile(render)?;
    Ok(grep(&["-Ec"], "user-tool-servers", &caddy)?.1.trim() == "1"
        && grep(
            &["-Eq"],
            "^\t\tpath /api/user-tool-servers/oauth/callback$",
            &caddy,
        )?
        .0)
}

/// The `handle` lines' matchers, joined by bars, match `order`.
fn handles_in_order(render: &str, order: &str) -> Result<bool> {
    let handles = grep(&["-E"], "^\thandle ", &caddyfile(render)?)?.1;
    let program = format!("{{ o = o $2 \"|\" }} END {{ exit (o ~ /{order}/) ? 0 : 1 }}");
    Ok(awk(&program, &handles)?.0)
}

pub fn oauth_callback_first(render: &str) -> Result<bool> {
    handles_in_order(render, r"@oauthCallback.*\/api\/\*.*\/rpc\/\*")
}

pub fn public_first(render: &str) -> Result<bool> {
    handles_in_order(
        render,
        r"@publicApi.*@publicRpc.*@publicWeb.*\/api\/\*.*\/rpc\/\*",
    )
}

/// The public auth route and the DPoP routes are declared before the routes they would otherwise
/// fall into.
pub fn browser_order(render: &str) -> Result<bool> {
    handles_in_order(
        render,
        r"@publicAuth.*@dpopApi.*@dpopAgui.*\/api\/\*.*\/rpc\/\*",
    )
}

pub fn all_public_first(render: &str) -> Result<bool> {
    handles_in_order(
        render,
        r"@publicApi.*@publicRpc.*@publicWeb.*@publicAuth.*@dpopApi.*@dpopAgui.*\/api\/\*.*\/rpc\/\*",
    )
}

/// The lines from the one that is `first` to the closing brace of the block `last`.
fn region(text: &str, first: &str, last: &str) -> Result<String> {
    let program = r#"$0 == t first { on = 1 }
on { print }
on && $0 == t last { h = 1 }
on && h && $0 == t "}" { exit }"#;
    let vars = [("t", "\t"), ("first", first), ("last", last)];
    Ok(awk_with(&vars, program, text)?.1)
}

/// The chart's block of the Caddyfile and dev/Caddyfile's are the same, line for line, once the
/// upstreams' names are made one, and there are more than `lines` of them.
fn dev_has(render: &str, first: &str, last: &str, lines: usize) -> Result<bool> {
    let shown = grep(&["-v"], "^$", &caddyfile(render)?)?.1;
    let chart = region(&shown, first, last)?
        .replace("another-agentic-orchestrator:8080", "orchestrator:8080")
        .replace("another-agentic-web:3000", "web:3000");
    let dev =
        std::fs::read_to_string(root().join("dev/Caddyfile")).context("read dev/Caddyfile")?;
    let dev = region(&grep(&["-v"], "^$", &uncommented(&dev)?)?.1, first, last)?;
    let chart = chart.trim_end_matches('\n');
    Ok(chart.lines().filter(|l| !l.is_empty()).count() > lines
        && chart == dev.trim_end_matches('\n'))
}

/// dev/Caddyfile (the edge cargo xtask dev e2e user-tools runs against) has the same block, line for line,
/// with its upstream's name.
pub fn dev_has_the_chart_oauth_callback(render: &str) -> Result<bool> {
    dev_has(render, "@oauthCallback {", "handle @oauthCallback {", 8)
}

/// The three public blocks, from `@publicApi {` to the end of `handle @publicWeb`: dev/Caddyfile
/// (the edge that cargo xtask dev e2e share runs against) and the chart's say the same, line for line.
pub fn dev_has_the_chart_public_blocks(render: &str) -> Result<bool> {
    dev_has(render, "@publicApi {", "handle @publicWeb {", 20)
}

/// The paths of the matchers, sorted as `sort` sorts them, each followed by a bar.
pub fn public_paths(render: &str) -> Result<String> {
    let mut paths = String::new();
    for line in grep(&["-E"], "^\t\tpath ", &caddyfile(render)?)?.1.lines() {
        paths.push_str(line.strip_prefix("\t\tpath ").unwrap_or(line));
        paths.push('\n');
    }
    Ok(pipe("sort", &paths)?.replace('\n', "|"))
}

pub fn public_blocks_ok(render: &str) -> Result<bool> {
    for m in ["@publicApi", "@publicRpc", "@publicWeb"] {
        let b = handle_block(render, m)?;
        if b.trim_end_matches('\n').is_empty()
            || !grep(&["-Fq"], "header_up -Authorization", &b)?.0
            || !grep(&["-Fq"], "header_up -X-Auth-Request-Email", &b)?.0
            || grep(&["-Eq"], "forward_auth|copy_headers", &b)?.0
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn public_targets(render: &str) -> Result<bool> {
    let api = handle_block(render, "@publicApi")?;
    let rpc = handle_block(render, "@publicRpc")?;
    let web = handle_block(render, "@publicWeb")?;
    Ok(grep(&["-Fq"], "another-agentic-orchestrator:8080", &api)?.0
        && grep(&["-Fq"], "another-agentic-orchestrator:8080", &rpc)?.0
        && grep(&["-Fq"], "another-agentic-web:3000", &web)?.0
        && !grep(&["-Fq"], "oauth2-proxy", &web)?.0)
}

pub fn no_other_surface(render: &str) -> Result<bool> {
    let caddy = caddyfile(render)?;
    Ok(grep(&["-Fq"], "handle /thread-tools/*", &caddy)?.0
        && !grep(&["-Eq"], "handle (/mcp|/webhooks)", &caddy)?.0)
}

pub fn public_streams_unbuffered(render: &str) -> Result<bool> {
    for m in ["@publicApi", "@publicRpc"] {
        if !(in_block(render, m, "flush_interval -1")?
            && in_block(render, m, "header_up -Authorization")?
            && in_block(render, m, "header_up -X-Auth-Request-Email")?)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn public_buffering(render: &str) -> Result<bool> {
    Ok(in_block(render, "@publicRpc", "request_buffers 8MiB")?
        && not_in_block(render, "@publicApi", "request_buffers")?
        && not_in_block(render, "@publicWeb", "request_buffers|flush_interval")?)
}

/// To the orchestrator, no sign-in, X-Auth-Request-Email removed, Authorization and DPoP left
/// alone.
pub fn dpop_blocks_ok(render: &str) -> Result<bool> {
    for m in ["@dpopApi", "@dpopAgui"] {
        if !(in_block(render, m, "another-agentic-orchestrator:8080")?
            && in_block(render, m, "header_up -X-Auth-Request-Email")?
            && not_in_block(
                render,
                m,
                "forward_auth|copy_headers|header_up -?(Authorization|DPoP)|oauth2-proxy",
            )?)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn catch_all_is_web(render: &str) -> Result<bool> {
    Ok(grep(&["-Fq"], "another-agentic-web:3000", &block(render, "")?)?.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGE: &str = "kind: ConfigMap\nmetadata:\n  name: another-agentic-edge\ndata:\n  Caddyfile: |\n    :80 {\n    \t# handle @nobody\n    \t@a {\n    \t\tmethod GET\n    \t\tpath /a\n    \t}\n    \thandle @a {\n    \t\tforward_auth x\n    \t}\n    \thandle {\n    \t\treverse_proxy web\n    \t}\n    }\n";

    #[test]
    fn a_block_and_a_matcher_of_the_caddyfile_come_out() {
        assert_eq!(n_handles(EDGE).unwrap(), 2);
        assert!(in_block(EDGE, "@a", "forward_auth").unwrap());
        assert!(!in_block(EDGE, "", "forward_auth").unwrap());
        assert!(not_in_block(EDGE, "", "forward_auth|copy").unwrap());
        assert!(matcher_is(EDGE, "@a", &["method GET", "path /a"]).unwrap());
        assert!(!matcher_is(EDGE, "@a", &["path /a"]).unwrap());
        assert!(matcher_has(EDGE, "@a", "path /a").unwrap());
        assert_eq!(handles_by_auth(EDGE, "with").unwrap(), "@a|");
        assert_eq!(handles_by_auth(EDGE, "without").unwrap(), "(web)|");
    }
}
