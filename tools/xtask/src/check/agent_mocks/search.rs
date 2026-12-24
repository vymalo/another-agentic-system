//! The mock web-search MCP server: the handshake, the tool, its refusals and its journal.

use anyhow::Result;

use super::{Run, curl, exec, http_code, jq, jqc, jqr, must_curl, pipe, text, var};

const ICON_PREFIX: &str = "data:image/svg+xml;base64,";
const JSON: &str = "content-type: application/json";
const ACCEPT: &str = "accept: application/json, text/event-stream";

/// A JSON-RPC message.
fn rpc(id: u32, method: &str, params: Option<&str>) -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--argjson",
            "id",
            &id.to_string(),
            "--arg",
            "m",
            method,
            "--argjson",
            "p",
            params.unwrap_or("null"),
            r#"{jsonrpc: "2.0", id: $id, method: $m} + (if $p == null then {} else {params: $p} end)"#,
        ],
        "",
    )
}

/// The `tools/call` message of a search.
fn search(query: &str) -> Result<String> {
    let params = pipe(
        "jq",
        &[
            "-cn",
            "--arg",
            "q",
            query,
            r#"{name: "web_search", arguments: {query: $q}}"#,
        ],
        "",
    )?;
    rpc(7, "tools/call", Some(&params))
}

/// The status, the content type and whether a session header came back, from a header dump.
fn handshake(dump: &str) -> String {
    let lines: Vec<String> = dump.lines().map(|l| l.replace('\r', "")).collect();
    let status = lines
        .first()
        .and_then(|l| l.split_whitespace().nth(1))
        .unwrap_or("");
    let lower: Vec<String> = lines.iter().map(|l| l.to_lowercase()).collect();
    let json = lower
        .iter()
        .any(|l| l.starts_with("content-type: application/json"));
    let session = lower.iter().any(|l| l.starts_with("mcp-session-id:"));
    format!(
        "{status} {} {}",
        if json { "json" } else { "other" },
        if session { "session" } else { "stateless" }
    )
}

impl Run {
    /// The raw answer to a POST of the JSON-RPC message `body`, with the token and the `Accept`
    /// header the transport spec demands; `extra` arguments come after.
    fn mcp(&self, body: &str, extra: &[&str]) -> Result<String> {
        let url = format!("{}/mcp", self.search);
        let auth = format!("Authorization: Bearer {}", self.token);
        let mut args = vec![
            "-sS",
            "-X",
            "POST",
            &url,
            "-H",
            &auth,
            "-H",
            JSON,
            "-H",
            ACCEPT,
            "--data-binary",
            body,
        ];
        args.extend_from_slice(extra);
        curl(&args, "")
    }

    /// Only the HTTP status.
    fn status(&self, body: &str, extra: &[&str]) -> Result<String> {
        let mut args = vec!["-o", "/dev/null", "-w", "%{http_code}"];
        args.extend_from_slice(extra);
        self.mcp(body, &args)
    }

    fn sha256_of(&self, value: &str) -> Result<String> {
        let (_, out) = exec(self.sha256[0], &self.sha256[1..], value.as_bytes())?;
        Ok(text(&out).split(' ').next().unwrap_or_default().to_string())
    }

    fn journal(&self) -> Result<String> {
        curl(&["-fsS", &format!("{}/__journal", self.search)], "")
    }
}

pub(super) fn run(r: &mut Run) -> Result<()> {
    let base = r.search.clone();
    let mcp_url = format!("{base}/mcp");
    let journal_url = format!("{base}/__journal");
    println!("== {base} (the mock web-search MCP server)");
    let health = curl(
        &[
            "-sS",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            &format!("{base}/healthz"),
        ],
        "",
    )?;
    r.check("healthz", &health, "200");
    must_curl(&["-sS", "-X", "DELETE", &journal_url, "-o", "/dev/null"])?;

    let init = rpc(
        1,
        "initialize",
        Some(
            r#"{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"check-agent-mocks","version":"1"}}"#,
        ),
    )?;
    let answer = handshake(&r.mcp(&init, &["-D", "-", "-o", "/dev/null"])?);
    r.check(
        "initialize: 200, JSON, no session header",
        &answer,
        "200 json stateless",
    );
    let answer = jqr(
        &r.mcp(&init, &[])?,
        &format!(
            r#".result | [.protocolVersion, (.capabilities | keys | join("+")), .serverInfo.name, (.serverInfo.icons[0].src | startswith("{ICON_PREFIX}"))] | join(" ")"#
        ),
    )?;
    r.check(
        "initialize: the requested version, the tools capability, the server's name and icon",
        &answer,
        "2025-11-25 tools mock-mcp-search true",
    );
    let other = rpc(1, "initialize", Some(r#"{"protocolVersion":"2026-07-28"}"#))?;
    let answer = jqr(&r.mcp(&other, &[])?, ".result.protocolVersion")?;
    r.check(
        "initialize: another version is answered with the newest this server speaks",
        &answer,
        "2025-11-25",
    );
    let version = "mcp-protocol-version: 2025-11-25";
    let answer = r.status(
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        &["-H", version],
    )?;
    r.check("notifications/initialized: 202 and no body", &answer, "202");

    let tools = r.mcp(&rpc(2, "tools/list", None)?, &["-H", version])?;
    let answer = jqr(
        &tools,
        r#"[(.result.tools | length), .result.tools[0].name, (.result.tools[0].inputSchema.required | join(","))] | join(" ")"#,
    )?;
    r.check(
        "tools/list: one tool, web_search, with the required query",
        &answer,
        "1 web_search query",
    );
    let answer = jqr(
        &tools,
        &format!(
            r#".result.tools[0].icons[0] | [(.src | startswith("{ICON_PREFIX}")), .mimeType] | join(" ")"#
        ),
    )?;
    r.check(
        "tools/list: the tool has an icon, a data: URI of an SVG",
        &answer,
        "true image/svg+xml",
    );
    let encoded = jqr(
        &tools,
        &format!(r#".result.tools[0].icons[0].src | ltrimstr("{ICON_PREFIX}")"#),
    )?;
    let (_, decoded) = exec("base64", &["-d"], format!("{encoded}\n").as_bytes())?;
    let start: Vec<String> = text(&decoded)
        .lines()
        .map(|l| l.chars().take(4).collect())
        .collect();
    r.check(
        "tools/list: the icon decodes to an SVG",
        &start.join("\n"),
        "<svg",
    );

    let answered = r.mcp(&search("anything at all")?, &[])?;
    let answer = jqr(
        &answered,
        r#"[(.result.content | length), .result.content[0].type, .result.isError] | join(" ")"#,
    )?;
    r.check(
        "tools/call: one text content, not an error",
        &answer,
        "1 text false",
    );
    let answer = jqr(
        &answered,
        r#".result.content[0].text | [startswith("1. "), contains("https://example.org/mock-search/1"), contains("https://example.org/mock-search/2")] | join(" ")"#,
    )?;
    r.check(
        "tools/call: the default results, numbered, with their links",
        &answer,
        "true true true",
    );
    for (what, query, filter, want) in [
        (
            "tools/call: a keyword picks its own results",
            "Who won the football World Cup in 2014?",
            r#".result.content[0].text | contains("https://example.org/mock-search/world-cup-2014")"#,
            "true",
        ),
        (
            "tools/call: the keyword async gives three results, the sources of the [mock:cards] script",
            "async programming",
            r#"[.result.content[0].text | scan("https://example.org/mock-search/[a-z-]+")] | join(" ")"#,
            "https://example.org/mock-search/async-book https://example.org/mock-search/async-futures https://example.org/mock-search/async-tokio",
        ),
        (
            "tools/call: [mock:empty] -> No results.",
            "x [mock:empty]",
            r#"[.result.content[0].text, .result.isError] | join(" ")"#,
            "No results. false",
        ),
        (
            "tools/call: [mock:error] -> a tool execution error",
            "[mock:error]",
            ".result.isError",
            "true",
        ),
    ] {
        let answer = jqr(&r.mcp(&search(query)?, &[])?, filter)?;
        r.check(what, &answer, want);
    }
    for (what, message, options, filter, want) in [
        (
            "tools/call: no query -> a tool execution error, not a protocol error",
            rpc(
                7,
                "tools/call",
                Some(r#"{"name":"web_search","arguments":{}}"#),
            )?,
            "-r",
            r#"[.result.isError, (.error // "none")] | join(" ")"#,
            "true none",
        ),
        (
            "tools/call: an unknown tool -> -32602",
            rpc(7, "tools/call", Some(r#"{"name":"nope","arguments":{}}"#))?,
            "-r",
            ".error.code",
            "-32602",
        ),
        (
            "a method it has not got -> -32601 (so a client probing server/discover falls back)",
            rpc(8, "server/discover", None)?,
            "-r",
            ".error.code",
            "-32601",
        ),
        ("ping -> {}", rpc(9, "ping", None)?, "-c", ".result", "{}"),
    ] {
        let answer = jq(&[options], filter, &r.mcp(&message, &[])?)?;
        r.check(what, &answer, want);
    }

    let ping = rpc(1, "ping", None)?;
    let auth = format!("Authorization: Bearer {}", r.token);
    let post = ["-X", "POST", &mcp_url, "-H", JSON, "-H"];
    let answer = http_code(&[&post[..], &[ACCEPT, "-d", &ping]].concat(), "")?;
    r.check("no token -> 401", &answer, "401");
    let answer = http_code(
        &[
            "-X",
            "POST",
            &mcp_url,
            "-H",
            "Authorization: Bearer not-the-token",
            "-H",
            JSON,
            "-H",
            ACCEPT,
            "-d",
            &ping,
        ],
        "",
    )?;
    r.check("another token -> 401", &answer, "401");
    let answer = http_code(
        &[&mcp_url, "-H", &auth, "-H", "accept: text/event-stream"],
        "",
    )?;
    r.check("GET /mcp -> 405 (no SSE stream)", &answer, "405");
    let answer = http_code(&["-X", "DELETE", &mcp_url, "-H", &auth], "")?;
    r.check("DELETE /mcp -> 405 (no sessions)", &answer, "405");
    let answer = http_code(
        &[
            "-X",
            "POST",
            &mcp_url,
            "-H",
            &auth,
            "-H",
            JSON,
            "-H",
            "accept: application/json",
            "-d",
            &ping,
        ],
        "",
    )?;
    r.check("Accept without text/event-stream -> 406", &answer, "406");
    let answer = r.status(&ping, &["-H", "mcp-protocol-version: 1999-01-01"])?;
    r.check("an unsupported MCP-Protocol-Version -> 400", &answer, "400");

    let journal = r.journal()?;
    for (what, filter, want) in [
        (
            "journal: the calls of the tool, in order, with their arguments",
            r#"[.calls[] | "\(.tool):\(.arguments.query // "-")"] | join("|")"#,
            "web_search:anything at all|web_search:Who won the football World Cup in 2014?|web_search:async programming|web_search:x [mock:empty]|web_search:[mock:error]|web_search:-",
        ),
        (
            "journal: every call has a time",
            r#"[.calls[] | (.at | test("^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:.]+Z$"))] | unique | join(",")"#,
            "true",
        ),
        (
            "journal: every call says it carried the required token (a call without it is a 401, journaled never)",
            r#"[.calls[] | .bearer] | unique | join(",")"#,
            "true",
        ),
    ] {
        let answer = jqr(&journal, filter)?;
        r.check(what, &answer, want);
    }
    r.mcp(
        &search("with a header")?,
        &[
            "-H",
            "X-Search-Tenant: probe",
            "-H",
            "user-agent: probe",
            "-o",
            "/dev/null",
        ],
    )?;
    let answer = jqc(&r.journal()?, ".calls[-1].headers")?;
    r.check(
        "journal: the X-* headers of a call are kept, lower-cased (cargo xtask dev e2e tools reads the header a toolServers entry sends)",
        &answer,
        r#"{"x-search-tenant":"probe"}"#,
    );

    // A person's own token (cargo xtask dev e2e user-tools-relay): any token that starts with
    // MOCK_MCP_TOKEN_PREFIX (compose.yaml: `user-token-`) is accepted too, and the journals say
    // which token a call carried (its SHA-256, never the token) and the Host it named.
    let prefix = var("MOCK_MCP_TOKEN_PREFIX", "user-token-");
    let own = format!("{prefix}check-agent-mocks-{}", std::process::id());
    must_curl(&["-sS", "-X", "DELETE", &journal_url, "-o", "/dev/null"])?;
    let with_token = |token: &str, message: &str| {
        let auth = format!("Authorization: Bearer {token}");
        http_code(
            &[
                "-X", "POST", &mcp_url, "-H", &auth, "-H", JSON, "-H", ACCEPT, "-d", message,
            ],
            "",
        )
    };
    let answer = with_token(&own, &search("own token")?)?;
    r.check(
        "a token that starts with the prefix of a person's own is accepted",
        &answer,
        "200",
    );
    let answer = with_token(&prefix, &ping)?;
    r.check("the prefix alone is not a token", &answer, "401");
    let answer = with_token(&format!("x{own}"), &ping)?;
    r.check(
        "a token that merely contains the prefix is not a token",
        &answer,
        "401",
    );
    r.mcp(&search("required token")?, &["-o", "/dev/null"])?;
    let journal = r.journal()?;
    let answer = jqr(&journal, r#"[.calls[].token_sha256] | join(" ")"#)?;
    let want = format!("{} {}", r.sha256_of(&own)?, r.sha256_of(&r.token)?);
    r.check(
        "journal: a call says the SHA-256 of the token it carried (the person's own one, then the required one), never the token",
        &answer,
        &want,
    );
    let leaked = journal
        .lines()
        .filter(|l| l.contains(&own) || l.contains(&r.token))
        .count();
    r.check(
        "journal: the token itself is in neither journal",
        &leaked.to_string(),
        "0",
    );
    let answer = jqr(
        &journal,
        r#"[.calls[].host | length > 0] | unique | join(",")"#,
    )?;
    r.check(
        "journal: a call says the Host it named (the way a scenario tells two names of this server apart)",
        &answer,
        "true",
    );
    let answer = jqr(
        &journal,
        r#"[.requests[] | "\(.method):\(.rpc // "-"):\(.token_sha256 == null)"] | join(" ")"#,
    )?;
    r.check(
        "journal: every request that reached /mcp is listed, a refused one too, with the digest of the token it carried",
        &answer,
        "POST:tools/call:false POST:-:false POST:-:false POST:tools/call:false",
    );
    let (code, _) = exec(
        "curl",
        &["-fsS", "-X", "DELETE", &journal_url, "-o", "/dev/null"],
        b"",
    )?;
    let answer = if code == 0 {
        jqc(&r.journal()?, "[.calls, .requests]")?
    } else {
        String::new()
    };
    r.check("journal: DELETE empties it", &answer, "[[],[]]");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::handshake;

    #[test]
    fn the_handshake_reads_the_status_the_type_and_a_session() {
        assert_eq!(
            handshake("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n"),
            "200 json stateless"
        );
        assert_eq!(
            handshake("HTTP/1.1 400 No\r\nMcp-Session-Id: 1\r\n\r\n"),
            "400 other session"
        );
    }
}
