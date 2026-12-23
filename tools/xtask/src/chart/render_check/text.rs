//! What the shell script did with `awk`, `sed` and `grep` on a render, as functions of its text.

use anyhow::{Context, Result};

use super::{awk, grep};
use crate::chart::golden::{Kind, filter};
use crate::util::root;

/// What `awk <program>` prints for `text`.
pub fn awk_out(program: &str, text: &str) -> Result<String> {
    Ok(awk(program, text)?.1)
}

/// `grep -Eq -- <pattern>`.
pub fn has(text: &str, pattern: &str) -> Result<bool> {
    Ok(grep(&["-Eq"], pattern, text)?.0)
}

pub fn lacks(text: &str, pattern: &str) -> Result<bool> {
    Ok(!has(text, pattern)?)
}

/// `grep -Ec`: the number of matching lines.
pub fn matching(text: &str, pattern: &str) -> Result<usize> {
    Ok(grep(&["-Ec"], pattern, text)?.1.trim().parse()?)
}

pub fn count(text: &str, pattern: &str, want: usize) -> Result<bool> {
    Ok(matching(text, pattern)? == want)
}

/// Every pattern has a match. It says only that each is somewhere, so it passes when two values are
/// swapped between their keys; [`line_after`] says which key holds which.
pub fn all_in(text: &str, patterns: &[&str]) -> Result<bool> {
    for p in patterns {
        if !has(text, p)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The line `n` lines after EVERY line that matches `anchor` matches `pattern`, and there is such
/// an anchor.
pub fn line_after(text: &str, anchor: &str, n: isize, pattern: &str) -> Result<bool> {
    let lines: Vec<&str> = text.lines().collect();
    let found = grep(&["-En"], anchor, text)?.1;
    let mut seen = false;
    for hit in found.lines() {
        seen = true;
        let at: usize = hit.split(':').next().unwrap_or_default().parse()?;
        // `at` counts from 1.
        let target = (at - 1)
            .checked_add_signed(n)
            .and_then(|i| lines.get(i))
            .copied()
            .unwrap_or_default();
        if !has(&format!("{target}\n"), pattern)? {
            return Ok(false);
        }
    }
    Ok(seen)
}

/// The lines of the render's Deployments from the one of `name` on: the shell's two `awk`s.
pub fn workload(render: &str, name: &str) -> Result<String> {
    let deployments = awk_out("/^kind: Deployment$/ { d = 1 } /^---$/ { d = 0 } d", render)?;
    let program = format!("/^  name: {name}$/ {{ r = 1 }} r");
    awk_out(&program, &deployments)
}

/// The property of the AWS secret that the ExternalSecret `name` reads as `key`: the second field of
/// the third line after the `secretKey`.
fn property_of(render: &str, name: &str, key: &str) -> Result<String> {
    let program = format!("/secretKey: {key}/ {{ getline; getline; getline; print $2 }}");
    let printed = awk_out(&program, &doc(render, "ExternalSecret", name))?;
    Ok(printed.trim_end_matches('\n').to_string())
}

/// Two ExternalSecrets, each with its key, read the same property, and there is one.
pub fn same_property(render: &str, one: (&str, &str), two: (&str, &str)) -> Result<bool> {
    let first = property_of(render, one.0, one.1)?;
    Ok(!first.is_empty() && first == property_of(render, two.0, two.1)?)
}

/// The `checksum/secrets` of one workload.
pub fn secrets_checksum(render: &str, kind: &str, name: &str) -> String {
    let workload = doc(render, kind, name);
    let sums: Vec<&str> = workload
        .lines()
        .filter_map(|line| {
            line.trim_start_matches(' ')
                .strip_prefix("checksum/secrets: ")
        })
        .collect();
    sums.join("\n")
}

/// `sed -n 's/^ *image: //p'`: the images of a document.
pub fn images(document: &str) -> String {
    let images: Vec<&str> = document
        .lines()
        .filter_map(|line| line.trim_start_matches(' ').strip_prefix("image: "))
        .collect();
    images.join("\n")
}

/// The lines under the top-level key of a values file.
pub fn top_level_block(values: &str, key: &str) -> Result<String> {
    let program = format!("/^{key}:/ {{ b = 1; next }} b && /^[^ #]/ {{ b = 0 }} b");
    awk_out(&program, values)
}

/// The files of the chart and of the dev stack hold the same bytes.
pub fn same_file(one: &str, two: &str) -> Result<bool> {
    let read = |path: &str| std::fs::read(root().join(path));
    Ok(matches!((read(one), read(two)), (Ok(a), Ok(b)) if a == b))
}

/// A file, as text.
pub fn read(path: &str) -> Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("read {path}"))
}

/// The documents of `render` that `kind`'s golden holds are the golden's, byte for byte
/// (`cargo xtask chart golden`).
pub fn golden_is(render: &str, kind: Kind, golden: &str) -> Result<bool> {
    let golden = std::fs::read(golden).with_context(|| format!("read {golden}"))?;
    Ok(filter(kind, render).as_bytes() == golden)
}

/// The number of peers of the orchestrator's `NetworkPolicy` on its first ingress rule.
pub fn orch_peers(render: &str) -> Result<usize> {
    let program = r"
  /^  ingress:/ { i = 1 }
  i && /^    - from:/ { f = 1; next }
  f && /^      ports:/ { exit }
  f && /^        - / { n++ }
  END { print n + 0 }";
    let policy = doc(render, "NetworkPolicy", "another-agentic-orchestrator");
    Ok(awk_out(program, &policy)?.trim().parse()?)
}

/// The YAML document(s) of one kind (and name, when not empty) of a render, as text.
pub fn doc(render: &str, kind: &str, name: &str) -> String {
    let (kind, name) = (
        format!("kind: {kind}"),
        (!name.is_empty()).then(|| format!("  name: {name}")),
    );
    let mut out = String::new();
    let mut buf: Vec<&str> = Vec::new();
    for line in render.lines().chain(["---"]) {
        if line != "---" {
            buf.push(line);
            continue;
        }
        if buf.contains(&kind.as_str()) && name.as_ref().is_none_or(|n| buf.contains(&n.as_str())) {
            for l in &buf {
                out.push_str(l);
                out.push('\n');
            }
        }
        buf.clear();
    }
    out
}

/// A key of the orchestrator's ConfigMap (`config.yaml`, `agents.yaml`), unindented.
pub fn config_of(render: &str, key: &str) -> String {
    let head = format!("  {key}: |");
    let mut on = false;
    let mut out = String::new();
    for line in doc(render, "ConfigMap", "another-agentic-orchestrator").lines() {
        if line == head {
            on = true;
            continue;
        }
        let next_key = line.len() > 2 && line.starts_with("  ") && !line[2..].starts_with(' ');
        if on && next_key {
            on = false;
        }
        if on {
            out.push_str(line.strip_prefix("    ").unwrap_or(line));
            out.push('\n');
        }
    }
    out
}

/// The `ui:` section of a config.yaml: its header and every indented (or empty) line under it.
pub fn ui_block(cfg: &str) -> String {
    let mut on = false;
    let mut out = String::new();
    for line in cfg.lines() {
        if line == "ui:" {
            on = true;
            continue;
        }
        if on && !line.is_empty() && !line.starts_with(' ') {
            on = false;
        }
        if on {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The names of the environment variables whose name says secret and whose value is a literal.
pub fn literal_secret_env(render: &str) -> Vec<String> {
    let secret = [
        "SECRET",
        "TOKEN",
        "PASSWORD",
        "KEY",
        "BEARER",
        "DATABASE_URL",
    ];
    let mut name = "";
    let mut bad = Vec::new();
    for line in render.lines() {
        let indented = line.trim_start_matches(' ');
        if indented.starts_with("- name: ") {
            name = line.split_whitespace().nth(2).unwrap_or_default();
        } else if indented.starts_with("value: ") && secret.iter().any(|s| name.contains(s)) {
            bad.push(name.to_string());
        }
    }
    bad
}

/// The secret keys of the orchestrator's config that are not a `{ file }` or `{ env }` reference.
pub fn plain_secret_in_config(cfg: &str) -> Result<String> {
    let keys = grep(
        &["-E"],
        "^ *(secret|apiKey|bearer|token|password|accessKeyId|secretAccessKey|previousSecret): ",
        cfg,
    )?
    .1;
    Ok(grep(&["-Ev"], r"\{ (file|env): ", &keys)?.1)
}

/// Every image is a commit tag of ours, or a tag with a digest.
pub fn images_ok(render: &str) -> Result<bool> {
    let lines = grep(&["-E"], "^ *image: ", render)?.1;
    for line in lines.lines() {
        let image = line
            .trim_start_matches(' ')
            .strip_prefix("image: ")
            .unwrap_or(line)
            .replace('"', "");
        let image = image.trim_matches([' ', '\t']);
        if !pinned(image) {
            eprintln!("unpinned: {image}");
            return Ok(false);
        }
    }
    Ok(true)
}

/// `ghcr.io/vymalo/another-agentic-system/*:sha-<7 hex>`, or `*:*@sha256:<64 characters>`.
fn pinned(image: &str) -> bool {
    let ours = image
        .strip_prefix("ghcr.io/vymalo/another-agentic-system/")
        .and_then(|rest| rest.rsplit_once(":sha-"))
        .is_some_and(|(_, sha)| {
            sha.len() == 7 && sha.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
        });
    let chars: Vec<char> = image.chars().collect();
    let digest = chars.len().checked_sub(64).is_some_and(|at| {
        let head: String = chars[..at].iter().collect();
        head.strip_suffix("@sha256:")
            .is_some_and(|name| name.contains(':'))
    });
    ours || digest
}

/// The values `awk` printed as field 2 of the third line after each line holding `secretKey: <key>`.
pub fn secret_property(doc: &str, key: &str) -> String {
    let lines: Vec<&str> = doc.lines().collect();
    let anchor = format!("secretKey: {key}");
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.contains(&anchor) {
            let target = lines.get(i + 3).copied().unwrap_or(line);
            out.push(target.split_whitespace().nth(1).unwrap_or_default());
        }
    }
    out.join("\n").trim_end_matches('\n').to_string()
}

/// The chat agent's `DATABASE_URL` is the key `uri` of the Secret its role's ExternalSecret makes.
pub fn chat_db_url(deployment: &str) -> bool {
    let mut lines = deployment.lines();
    let field = |l: &str| l.split_whitespace().nth(1).unwrap_or_default().to_string();
    let (mut name, mut key) = (String::new(), String::new());
    while let Some(line) = lines.next() {
        if line.ends_with("- name: DATABASE_URL") {
            name = lines.nth(2).map(field).unwrap_or_default();
            key = lines.next().map(field).unwrap_or_default();
        }
    }
    name == "another-agentic-db-agent" && key == "uri"
}

#[cfg(test)]
mod tests {
    use super::*;

    const RENDER: &str = "---\nkind: ConfigMap\nmetadata:\n  name: another-agentic-orchestrator\ndata:\n  config.yaml: |\n    ui:\n      a: 1\n    x: 2\n  agents.yaml: |\n    b\n---\nkind: Service\nmetadata:\n  name: s\n";

    #[test]
    fn a_document_and_a_key_of_it_come_out() {
        assert!(doc(RENDER, "Service", "").contains("  name: s\n"));
        assert_eq!(doc(RENDER, "Service", "other"), "");
        assert_eq!(config_of(RENDER, "config.yaml"), "ui:\n  a: 1\nx: 2\n");
        assert_eq!(ui_block(&config_of(RENDER, "config.yaml")), "  a: 1\n");
    }

    #[test]
    fn line_after_holds_for_every_anchor() {
        assert!(line_after("a\nb\na\nb\n", "^a$", 1, "^b$").unwrap());
        assert!(!line_after("a\nb\na\nc\n", "^a$", 1, "^b$").unwrap());
        assert!(!line_after("b\n", "^a$", 1, "^b$").unwrap());
    }

    #[test]
    fn a_literal_secret_and_an_unpinned_image_are_found() {
        let env = "  - name: A_TOKEN\n    value: x\n  - name: B\n    value: y\n  - name: C_KEY\n    valueFrom:\n";
        assert_eq!(literal_secret_env(env), ["A_TOKEN"]);
        assert!(pinned(
            "ghcr.io/vymalo/another-agentic-system/web:sha-0123abc"
        ));
        assert!(!pinned(
            "ghcr.io/vymalo/another-agentic-system/web:sha-0123ab"
        ));
        assert!(pinned(&format!("a/b:1@sha256:{}", "0".repeat(64))));
        assert!(!pinned(&format!("a/b@sha256:{}", "0".repeat(64))));
        assert!(!pinned("a/b:latest"));
    }

    #[test]
    fn the_properties_of_the_secrets_are_read_by_place() {
        let es = "- secretKey: T\n  remoteRef:\n    key: k\n    property: p\n";
        assert_eq!(secret_property(es, "T"), "p");
        let env = "- name: DATABASE_URL\n  valueFrom:\n    secretKeyRef:\n      name: another-agentic-db-agent\n      key: uri\n";
        assert!(chat_db_url(env));
        assert!(!chat_db_url(&env.replace("key: uri", "key: url")));
    }
}
