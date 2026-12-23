//! The browser web's own sign-in (ADR 0054): the web is a public client of the issuer, holds
//! DPoP-bound tokens and an offline refresh token, and the orchestrator verifies the proofs itself.
//! The whole chain goes through the REAL edge, oauth2-proxy beside it, the REAL orchestrator and the
//! mock issuer, as the web's requests do, with no browser: dev/browser-auth/flow.mjs does what the
//! web does with `oauth4webapi` (node's own WebCrypto and fetch, no dependencies).
//!
//! Start the stack WITH the override first (dev/compose.browser-auth.yaml: the orchestrator's
//! `auth.dpop` and `auth.browser`, the edge's DPoP routes, the issuer's origins):
//!
//! ```text
//! docker compose -f compose.yaml -f dev/compose.browser-auth.yaml --profile app up -d --build --wait
//! ```
//!
//! `dev/e2e-all.sh` does not run it: it needs the override. dev/README.md, "Tokens in the browser",
//! is the guide.
//!
//! What it asserts itself: dev/orchestrator.browser-auth.yaml is dev/orchestrator.yaml plus its
//! marked blocks; `GET /` and `/auth/callback` are served with no sign-in, while `/oauth2/start`
//! still goes to the issuer as the confidential client. The rest are the ok and FAIL lines of the
//! flow, whose header says them all: the issuer's public configuration and discovery, the sign-in
//! with PKCE and a proof, DPoP through the edge and every refused proof, AG-UI with DPoP, the refresh
//! token used once, revocation and the end of the session.
//!
//! The flow runs inside the compose network (in the `mock-oidc` container: it has node, and `edge`
//! and `mock-oidc` resolve there), because the issuer's address is `http://mock-oidc:8080` there.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}, for the page checks), `COMPOSE_CMD`
//! (docker compose -f compose.yaml -f dev/compose.browser-auth.yaml --profile app, how to reach the
//! stack's `mock-oidc`), and those of the flow: `EDGE_URL` and `PUBLIC_ORIGIN` (http://edge:8080, the
//! edge inside the network and the origin the proofs name, one of `auth.dpop.publicOrigins`),
//! `USER_EMAIL` (dev@example.com), `OTHER_EMAIL` (someone-else@example.com), `AGENT_ID` (mock-coder),
//! `TIMEOUT` (60), `OIDC_REACH` (unset). Needs curl and docker compose.

use std::process::{Command, Stdio};

use anyhow::{Context, Result};

use super::rpc::Rpc;
use super::talk::or_none;
use super::{Env, Sheet, Stop, finished, require_tools};
use crate::check::dev_config::{self, Which};
use crate::util::{root, which};

const COMPOSE: &str =
    "docker compose -f compose.yaml -f dev/compose.browser-auth.yaml --profile app";

/// The variables the flow gets, with their defaults.
const FLOW: [(&str, &str); 6] = [
    ("EDGE_URL", "http://edge:8080"),
    ("PUBLIC_ORIGIN", "http://edge:8080"),
    ("USER_EMAIL", "dev@example.com"),
    ("OTHER_EMAIL", "someone-else@example.com"),
    ("AGENT_ID", "mock-coder"),
    ("TIMEOUT", "60"),
];

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    run_with(env, sheet, "docker")
}

/// `docker` is the program the flow needs on the path.
fn run_with(env: &Env, sheet: &mut Sheet, docker: &str) -> Result<i32> {
    let body = body(env, sheet, docker);
    finished(sheet, body, "browser auth e2e")
}

/// What `curl -s --max-time 30 <args>` printed, whether or not it failed.
fn curl(args: &[&str]) -> Result<String> {
    let out = Command::new("curl")
        .args(["-s", "-o", "/dev/null", "--max-time", "30"])
        .args(args)
        .output()
        .context("run curl")?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn answers(url: &str) -> Result<bool> {
    Ok(Command::new("curl")
        .args(["-fsS", "--max-time", "10", url])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("run curl")?
        .success())
}

/// The last `Location` of the headers curl printed.
fn location(headers: &str) -> &str {
    headers
        .lines()
        .rev()
        .find_map(|line| {
            line.strip_prefix("Location:")
                .or_else(|| line.strip_prefix("location:"))
        })
        .map_or("", str::trim)
}

fn body(env: &Env, sheet: &mut Sheet, docker: &str) -> Result<()> {
    let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    let base = env.url("BASE_URL", &edge);
    require_tools(&["curl"])?;

    // The two configurations agree (no docker needed).
    let agree = dev_config::run(Which::BrowserAuth).is_ok();
    sheet.check(
        agree,
        "dev/orchestrator.browser-auth.yaml is dev/orchestrator.yaml plus its marked blocks",
        "dev/orchestrator.browser-auth.yaml and dev/orchestrator.yaml disagree (cargo xtask check dev-config browser-auth says where)",
    );

    the_override_runs(env, &base)?;
    pages(sheet, &base)?;
    flow(env, sheet, docker)
}

/// Exit 2 unless the stack is there, with the override.
fn the_override_runs(env: &Env, base: &str) -> Result<()> {
    if !answers(&format!("{base}/readyz"))? {
        eprintln!(
            "Nothing answers at {base}/readyz. Start the stack WITH the override first:

  {COMPOSE} up -d --build --wait

or point BASE_URL (or EDGE_PORT) at the edge you started. See dev/README.md, \"Tokens in the browser\"."
        );
        return Err(Stop(2).into());
    }
    let anyone = Rpc::new(env, base, String::new())?.public().within(20);
    let code = anyone.status("getPublicAuth", &[])?;
    if code != "200" {
        eprintln!(
            "getPublicAuth ({base}/public/rpc/procedure.getPublicAuth) answered HTTP {code}, not 200: this stack is not running the override, or its orchestrator has no
`auth.browser` (an image from before ADR 0054 refuses the configuration: look at `docker compose logs orchestrator`). Start it with

  {COMPOSE} up -d --build --wait"
        );
        return Err(Stop(2).into());
    }
    Ok(())
}

/// The pages need no sign-in; the cookie path of before is still there.
fn pages(sheet: &mut Sheet, base: &str) -> Result<()> {
    for page in ["/", "/auth/callback?code=none&state=none"] {
        let got = curl(&["-w", "%{http_code}", &format!("{base}{page}")])?;
        let asked = ["302", "301", "401", "403", "000", ""].contains(&got.as_str());
        sheet.check(
            !asked,
            &format!(
                "GET {page} is served with no sign-in (HTTP {got}, no redirect to oauth2-proxy)"
            ),
            &format!(
                "GET {page} is HTTP {}: the web's pages are meant to be served with no sign-in",
                or_none(&got, "none")
            ),
        );
    }
    let headers = curl(&["-D", "-", &format!("{base}/oauth2/start?rd=/")])?;
    let to = location(&headers);
    let issuer = to
        .split_once("/authorize?")
        .is_some_and(|(_, query)| query.contains("client_id=dev-chat"));
    sheet.check(
        issuer,
        "/oauth2/start still sends a browser to the issuer, as the confidential client (the cookie path of before)",
        &format!(
            "/oauth2/start did not redirect to the issuer's authorize with client_id=dev-chat: '{}'",
            or_none(to, "no location")
        ),
    );
    Ok(())
}

/// The flow, inside the compose network, its lines on the terminal.
fn flow(env: &Env, sheet: &mut Sheet, docker: &str) -> Result<()> {
    if which(docker).is_none() {
        sheet.bad("docker is required to run the flow in the mock-oidc container (or run it on the host: see the header of dev/browser-auth/flow.mjs)");
        return Ok(());
    }
    let command = env.or("COMPOSE_CMD", COMPOSE);
    let words: Vec<&str> = command.split_whitespace().collect();
    let exec = |args: &[String]| -> Result<i32> {
        let status = Command::new(words.first().context("COMPOSE_CMD is empty")?)
            .args(&words[1..])
            .args(["exec", "-T"])
            .args(args)
            .current_dir(root())
            .status()
            .context("run COMPOSE_CMD")?;
        Ok(status.code().unwrap_or(1))
    };
    let there = ["mock-oidc", "test", "-f", "/browser-auth/flow.mjs"].map(String::from);
    if exec(&there)? != 0 {
        sheet.bad("the mock-oidc container has no /browser-auth/flow.mjs: is the stack running with -f dev/compose.browser-auth.yaml (and 'mock-oidc' up)?");
        return Ok(());
    }
    sheet.say("-- dev/browser-auth/flow.mjs, in the mock-oidc container");
    let mut args = Vec::new();
    for (name, default) in FLOW {
        args.extend([
            "-e".to_string(),
            format!("{name}={}", env.or(name, default)),
        ]);
    }
    if let Some(reach) = env.get("OIDC_REACH") {
        args.extend(["-e".to_string(), format!("OIDC_REACH={reach}")]);
    }
    args.extend(["mock-oidc", "node", "/browser-auth/flow.mjs"].map(String::from));
    let code = exec(&args)?;
    sheet.check(
        code == 0,
        "the flow passed",
        &format!("the flow failed (exit {code}): its FAIL lines are above"),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::super::testing::{answering, silent};
    use super::*;

    #[test]
    fn pages_that_want_a_sign_in_and_a_failed_flow_exit_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let status = if path.starts_with("/auth/") { 401 } else { 200 };
            (status, "{}".into())
        })?;
        let mut sheet = Sheet::new();
        let env = Env::of(&[("BASE_URL", &base), ("COMPOSE_CMD", "true")]);
        assert_eq!(run_with(&env, &mut sheet, "sh")?, 1);
        let has = |start: &str| sheet.lines.iter().any(|l| l.starts_with(start));
        assert!(has("ok   GET / is served with no sign-in (HTTP 200"));
        assert!(has(
            "FAIL GET /auth/callback?code=none&state=none is HTTP 401"
        ));
        assert!(has("FAIL /oauth2/start did not redirect"));
        assert!(has("ok   the flow passed"));
        assert!(has("browser auth e2e FAILED"));

        let mut sheet = Sheet::new();
        let env = Env::of(&[("BASE_URL", &base), ("COMPOSE_CMD", "false")]);
        assert_eq!(run_with(&env, &mut sheet, "sh")?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL the mock-oidc container has no"))
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_ends_with_2() -> Result<()> {
        let started = Instant::now();
        let env = Env::of(&[("BASE_URL", &silent()?)]);
        assert_eq!(run_with(&env, &mut Sheet::new(), "sh")?, 2);
        assert!(started.elapsed() < Duration::from_secs(20));
        Ok(())
    }

    #[test]
    fn the_location_is_read_whatever_its_case() {
        assert_eq!(location("HTTP/1.1 302 Found\r\nlocation: /a?b\r\n"), "/a?b");
        assert_eq!(location("HTTP/1.1 200 OK\r\n"), "");
    }
}
