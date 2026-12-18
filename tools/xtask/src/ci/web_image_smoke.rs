//! The web image serves the static export as the chart runs it (ADR 0047): unprivileged, a
//! read-only root file system and an emptyDir at /tmp; the shells of a thread and a share link,
//! the runtime configuration, the 404 page; the headers of the old Next server and the content
//! security policy's two halves (the header, with the issuer's origin from the environment, and
//! each page's meta of script hashes).
//!
//!     cargo xtask ci web-image-smoke <image>   # CI: .github/workflows/web.yml, before the image is pushed
//!
//! Needs docker and curl. `PORT` (default 38080) is the host port. Prints one `ok` or `FAIL` line
//! per check and exits 1 if any failed.

use std::fs;
use std::time::Duration;

use anyhow::Result;

use crate::util::{Cmd, Exit, TempDir};

const THREAD: &str = "/threads/0199c0de-0000-7000-8000-000000000001";

/// The second space-separated field of the first line of a header file: the status.
fn status_of(head: &str) -> String {
    head.lines()
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .unwrap_or("")
        .to_string()
}

/// The value of the first header of that name (case-insensitive), without the carriage return:
/// what `cut -d' ' -f2-` leaves of its line.
fn header_of(head: &str, name: &str) -> String {
    let prefix = format!("{}:", name.to_ascii_lowercase());
    head.lines()
        .find(|l| l.to_ascii_lowercase().starts_with(&prefix))
        .map(|l| {
            let l = l.trim_end_matches('\r');
            l.split_once(' ').map_or(l, |(_, v)| v).to_string()
        })
        .unwrap_or_default()
}

/// A page whose `<head>` opens with the meta of script hashes: `<head ...><meta
/// http-equiv="Content-Security-Policy" content="script-src 'self' 'sha256-` on one line.
fn has_meta(body: &str) -> bool {
    const META: &str =
        r#"<meta http-equiv="Content-Security-Policy" content="script-src 'self' 'sha256-"#;
    body.lines().any(|line| {
        line.match_indices("<head").any(|(at, _)| {
            line[at..]
                .find('>')
                .is_some_and(|close| line[at + close + 1..].starts_with(META))
        })
    })
}

/// The header half of the policy, with the issuer's origin from the environment.
fn has_header_half(csp: &str) -> bool {
    csp.find("connect-src 'self' https://auth.example.com;")
        .is_some_and(|at| csp[at..].contains("frame-ancestors 'none'"))
}

struct Smoke {
    port: String,
    head: std::path::PathBuf,
    body: std::path::PathBuf,
    failed: bool,
}

impl Smoke {
    fn check(&mut self, what: &str, passed: bool) {
        if passed {
            println!("ok   {what}");
        } else {
            println!("FAIL {what}");
            self.failed = true;
        }
    }

    /// The status line and headers into the head file, the body into the body file.
    fn get(&self, path: &str) -> Result<(String, String)> {
        Cmd::new("curl")
            .args(["-sS", "-D"])
            .arg(&self.head)
            .arg("-o")
            .arg(&self.body)
            .arg(format!("http://127.0.0.1:{}{path}", self.port))
            .output_code()?;
        Ok((
            fs::read_to_string(&self.head).unwrap_or_default(),
            fs::read_to_string(&self.body).unwrap_or_default(),
        ))
    }
}

/// Removes the container when the check ends, on any path.
struct Container(String);

impl Drop for Container {
    fn drop(&mut self) {
        let _ = Cmd::new("docker").args(["rm", "-f", &self.0]).capture();
    }
}

pub fn run(image: &str) -> Result<()> {
    let port = std::env::var("PORT").unwrap_or_else(|_| "38080".into());
    let name = format!("web-smoke-{}", std::process::id());
    let tmp = TempDir::new("web-smoke")?;
    let container = Container(name.clone());

    // As the chart runs it (templates/web.yaml): every capability dropped but the one the caddy
    // binary's file capability needs to exec.
    let code = Cmd::new("docker")
        .args([
            "run",
            "-d",
            "--name",
            &name,
            "--read-only",
            "--tmpfs",
            "/tmp",
            "--user",
            "1000:1000",
        ])
        .args([
            "--cap-drop",
            "ALL",
            "--cap-add",
            "NET_BIND_SERVICE",
            "--security-opt",
            "no-new-privileges",
        ])
        .args(["-e", "WEB_CSP_CONNECT_SRC=https://auth.example.com"])
        .args(["-p", &format!("127.0.0.1:{port}:3000"), image])
        .output_code()?
        .0;
    if code != 0 {
        println!("FAIL the container did not start");
        return Err(Exit(1).into());
    }
    let mut tries = 0;
    loop {
        let (code, _) = Cmd::new("curl")
            .args(["-fs", "-o", "/dev/null"])
            .arg(format!("http://127.0.0.1:{port}/"))
            .output_code()?;
        if code == 0 {
            break;
        }
        tries += 1;
        if tries > 30 {
            let (_, out, err) = Cmd::new("docker").args(["logs", &name]).capture()?;
            eprint!("{out}{err}");
            println!("FAIL the server did not answer");
            drop(container);
            return Err(Exit(1).into());
        }
        std::thread::sleep(Duration::from_secs(1));
    }

    let mut s = Smoke {
        port,
        head: tmp.path().join("body.head"),
        body: tmp.path().join("body"),
        failed: false,
    };
    for path in ["/", THREAD, "/s/a-token", "/auth/callback", "/signed-in"] {
        let (head, body) = s.get(path)?;
        s.check(&format!("{path} is 200"), status_of(&head) == "200");
        s.check(
            &format!("{path} has its meta of script hashes, first in <head>"),
            has_meta(&body),
        );
        s.check(
            &format!("{path} has the header half, with the issuer's origin"),
            has_header_half(&header_of(&head, "Content-Security-Policy")),
        );
        s.check(
            &format!("{path}: nosniff"),
            header_of(&head, "X-Content-Type-Options") == "nosniff",
        );
        s.check(
            &format!("{path}: Referrer-Policy same-origin"),
            header_of(&head, "Referrer-Policy") == "same-origin",
        );
    }
    let (head, _) = s.get(&format!("{THREAD}.txt"))?;
    s.check(
        "a thread's data is the shell's (.txt)",
        status_of(&head) == "200",
    );
    let (head, _) = s.get("/config.json")?;
    s.check("/config.json is there", status_of(&head) == "200");
    s.check(
        "... and read anew every time",
        header_of(&head, "Cache-Control") == "no-cache",
    );
    let (head, _) = s.get("/no/such/page")?;
    s.check("an unknown page is a 404", status_of(&head) == "404");
    s.check(
        "... with the policy",
        has_header_half(&header_of(&head, "Content-Security-Policy")),
    );
    s.check("no Server header", header_of(&head, "Server").is_empty());

    drop(container);
    if s.failed {
        return Err(Exit(1).into());
    }
    println!("the web image serves the export");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Security-Policy: default-src 'self'; connect-src 'self' https://auth.example.com; frame-ancestors 'none'\r\nX-Content-Type-Options: nosniff\r\ncache-control: no-cache\r\n\r\n";

    #[test]
    fn the_status_is_the_second_field_of_the_first_line() {
        assert_eq!(status_of(HEAD), "200");
        assert_eq!(status_of("HTTP/1.1 404 Not Found\r\n"), "404");
        assert_eq!(status_of(""), "");
    }

    #[test]
    fn a_header_is_found_by_any_case_and_loses_its_carriage_return() {
        assert_eq!(header_of(HEAD, "X-Content-Type-Options"), "nosniff");
        assert_eq!(header_of(HEAD, "Cache-Control"), "no-cache");
        assert_eq!(header_of(HEAD, "Server"), "");
    }

    #[test]
    fn the_policys_header_half_names_the_issuer_and_forbids_framing() {
        assert!(has_header_half(&header_of(HEAD, "Content-Security-Policy")));
        assert!(!has_header_half(
            "connect-src 'self'; frame-ancestors 'none'"
        ));
        assert!(!has_header_half(
            "connect-src 'self' https://auth.example.com;"
        ));
    }

    #[test]
    fn the_meta_must_open_the_head() {
        let ok = r#"<!DOCTYPE html><html><head><meta http-equiv="Content-Security-Policy" content="script-src 'self' 'sha256-abc'">"#;
        assert!(has_meta(ok));
        let attrs = r#"<html><head lang="en"><meta http-equiv="Content-Security-Policy" content="script-src 'self' 'sha256-abc'">"#;
        assert!(has_meta(attrs));
        let late = r#"<head><title>x</title><meta http-equiv="Content-Security-Policy" content="script-src 'self' 'sha256-abc'">"#;
        assert!(!has_meta(late));
        assert!(!has_meta("<head></head>"));
    }
}
