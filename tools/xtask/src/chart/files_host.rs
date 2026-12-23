//! What the two files-host jobs share: the proxy's Caddyfile and image from the chart's own render,
//! the pinned image run as the chart runs it, the header reads and the check lines.

pub mod ci;
pub mod proof;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::util::{Cmd, Exit, root};

/// The name the proxy is reached by: it exists nowhere.
const PUBLIC: &str = "agentic-files.test";

/// The check lines of a job: `ok` and `FAIL`, and how many passed.
#[derive(Default)]
struct Checks {
    passed: u32,
    failed: bool,
}

impl Checks {
    fn ok(&mut self, what: &str) {
        self.passed += 1;
        println!("ok   {what}");
    }

    fn bad(&mut self, what: &str, why: &str) {
        self.failed = true;
        if why.is_empty() {
            println!("FAIL {what}");
        } else {
            println!("FAIL {what} ({why})");
        }
    }

    fn check(&mut self, what: &str, passed: bool) {
        if passed {
            self.ok(what);
        } else {
            self.bad(what, "");
        }
    }

    fn is(&mut self, what: &str, got: &str, want: &str) {
        if got == want {
            self.ok(what);
        } else {
            self.bad(what, &format!("got '{got}', wanted '{want}'"));
        }
    }
}

/// `${NAME:-default}`.
fn var(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.into())
}

/// Exit 2 when a tool is not on the PATH.
fn need(tools: &[&str]) -> Result<()> {
    for tool in tools {
        if crate::util::which(tool).is_none() {
            eprintln!("needs {tool}");
            return Err(Exit(2).into());
        }
    }
    Ok(())
}

/// A message on stderr and exit 1: the job cannot go on.
fn stop(message: &str) -> anyhow::Error {
    eprintln!("{message}");
    Exit(1).into()
}

/// Runs a command whose failure ends the job with its exit code, and returns its output.
fn must(cmd: Cmd) -> Result<String> {
    let (code, out) = cmd.output_code()?;
    if code != 0 {
        return Err(Exit(code).into());
    }
    Ok(out)
}

/// The output of a command whose exit code is not read, without the trailing newlines.
fn out_of(cmd: Cmd) -> Result<String> {
    Ok(cmd.output_code()?.1.trim_end_matches('\n').to_string())
}

/// The proxy's Caddyfile: the `Caddyfile` of the ConfigMap `another-agentic-files`, unindented.
fn caddyfile_of(render: &str) -> String {
    let (mut config, mut found, mut on) = (false, false, false);
    let mut out = String::new();
    for line in render.lines() {
        config |= line == "kind: ConfigMap";
        found |= config && line == "  name: another-agentic-files";
        if found && line == "  Caddyfile: |" {
            on = true;
            continue;
        }
        if on && line == "---" {
            break;
        }
        if on {
            out.push_str(line.strip_prefix("    ").unwrap_or(line));
            out.push('\n');
        }
    }
    out
}

/// The image of the Deployment `another-agentic-files`, without quotes; empty when there is none.
fn image_of(render: &str) -> String {
    let (mut deployment, mut found) = (false, false);
    for line in render.lines() {
        deployment |= line == "kind: Deployment";
        found |= deployment && line == "  name: another-agentic-files";
        if found && line.trim_start_matches(' ').starts_with("image: ") {
            return line
                .replace('"', "")
                .split_whitespace()
                .nth(1)
                .unwrap_or_default()
                .to_string();
        }
    }
    String::new()
}

/// Renders the chart with the netcup example, RustFS and the files host, then `extra`, into `dir`:
/// `Caddyfile` and `image`. The image is returned.
fn render(chart: &Path, dir: &Path, extra: &[&str], missing: &str) -> Result<String> {
    fs::create_dir_all(dir)?;
    let values = |f: &str| chart.join(f).to_string_lossy().into_owned();
    let cmd = Cmd::new("helm")
        .args(["template", "another-agentic-system"])
        .arg(chart)
        .args(["--namespace", "another-agentic-system", "-f"])
        .arg(values("examples/netcup.values.yaml"))
        .args(["--set", "mobileAppLinks.enabled=false", "-f"])
        .arg(values("tests/rustfs.values.yaml"))
        .arg("-f")
        .arg(values("tests/files-host.values.yaml"))
        .args(extra)
        // deploy.yml wraps Helm to give positive CI renders test-only mobile identities; these
        // jobs render with the app links off instead.
        .env("AGENTIC_SKIP_MOBILE_LINK_FIXTURE", "1");
    let text = must(cmd)?;
    fs::write(dir.join("render.yaml"), &text)?;
    let (caddyfile, image) = (caddyfile_of(&text), image_of(&text));
    if caddyfile.is_empty() || image.is_empty() {
        return Err(stop(missing));
    }
    fs::write(dir.join("Caddyfile"), caddyfile)?;
    fs::write(dir.join("image"), format!("{image}\n"))?;
    Ok(image)
}

/// The options of `docker run` that run the pinned image as the chart runs it: uid 65532, a
/// read-only root, no capability but `NET_BIND_SERVICE`.
fn hardened(cmd: Cmd) -> Cmd {
    cmd.args([
        "--user",
        "65532:65532",
        "--read-only",
        "--cap-drop",
        "ALL",
        "--cap-add",
        "NET_BIND_SERVICE",
        "--security-opt",
        "no-new-privileges",
        "--tmpfs",
        "/data:uid=65532,size=16m",
        "--tmpfs",
        "/config:uid=65532,size=16m",
        "-e",
        "XDG_DATA_HOME=/data",
        "-e",
        "XDG_CONFIG_HOME=/config",
    ])
}

fn mount(file: &Path) -> String {
    format!("{}:/etc/caddy/Caddyfile:ro", file.display())
}

/// Containers to remove when the job ends, on any path.
#[derive(Default)]
struct Containers(Vec<String>);

impl Containers {
    fn remove(name: &str) {
        let _ = Cmd::new("docker").args(["rm", "-f", name]).capture();
    }
}

impl Drop for Containers {
    fn drop(&mut self) {
        for name in &self.0 {
            Self::remove(name);
        }
    }
}

/// `docker logs` of a container, both streams, into a file.
fn save_logs(name: &str, file: &Path) -> Result<String> {
    let (_, out, err) = Cmd::new("docker").args(["logs", name]).capture()?;
    let text = format!("{out}{err}");
    fs::write(file, &text).with_context(|| format!("write {}", file.display()))?;
    Ok(text)
}

/// The header lines whose name is `name` (case-insensitive): their values.
fn header_values(head: &str, name: &str) -> Vec<String> {
    let prefix = format!("{}:", name.to_ascii_lowercase());
    head.replace('\r', "")
        .lines()
        .filter(|l| l.to_ascii_lowercase().starts_with(&prefix))
        .map(|l| {
            l.split_once(':')
                .map_or(l, |(_, v)| v)
                .trim_start_matches([' ', '\t'])
                .to_string()
        })
        .collect()
}

/// The value of a header, one line per occurrence.
fn hv(head: &str, name: &str) -> String {
    header_values(head, name).join("\n")
}

/// The lines that hold one of `needles`.
fn lines_with<'a>(text: &'a str, needles: &[&str]) -> Vec<&'a str> {
    text.lines()
        .filter(|l| needles.iter().any(|n| l.contains(n)))
        .collect()
}

/// The lines that carry a `uri` with a query string.
fn uris_with_query(log: &str) -> usize {
    log.lines()
        .filter(|l| {
            l.split(r#""uri":""#)
                .skip(1)
                .any(|rest| rest.split('"').next().is_some_and(|uri| uri.contains('?')))
        })
        .count()
}

fn chart_dir() -> PathBuf {
    root().join("deploy/chart")
}

#[cfg(test)]
mod tests {
    use super::*;

    const RENDER: &str = "---\nkind: ConfigMap\nmetadata:\n  name: another-agentic-files\ndata:\n  Caddyfile: |\n    :8080 {\n    \treverse_proxy x:9000 {\n    }\n---\nkind: Deployment\nmetadata:\n  name: another-agentic-files\nspec:\n      image: \"caddy:1@sha256:aa\"\n";

    #[test]
    fn the_caddyfile_and_the_image_come_out_of_the_render() {
        assert_eq!(
            caddyfile_of(RENDER),
            ":8080 {\n\treverse_proxy x:9000 {\n}\n"
        );
        assert_eq!(image_of(RENDER), "caddy:1@sha256:aa");
        assert_eq!(caddyfile_of("kind: ConfigMap\n  name: other\n"), "");
        assert_eq!(
            image_of("kind: Service\n  name: another-agentic-files\n"),
            ""
        );
    }

    #[test]
    fn a_header_is_read_case_insensitively_once_per_line() {
        let head = "HTTP/1.1 200 OK\r\nAllow: GET\r\nallow:  PUT\r\n";
        assert_eq!(hv(head, "ALLOW"), "GET\nPUT");
        assert_eq!(hv(head, "via"), "");
    }

    #[test]
    fn a_uri_with_a_query_is_found() {
        assert_eq!(uris_with_query(r#"{"uri":"/a?b=1"}"#), 1);
        assert_eq!(uris_with_query(r#"{"uri":"/a","q":"?"}"#), 0);
    }
}
