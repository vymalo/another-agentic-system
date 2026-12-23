//! Which commit's image a release publishes for one image workflow (ADR 0106,
//! .github/workflows/release.yml).
//!
//! `ci release-source <.github/workflows/orchestrator.yml|web.yml> <commit>`
//!
//! Prints the full SHA of the newest commit at or before `<commit>` that changed a path of that
//! workflow's `on.push.paths`: the commit whose run on main built and pushed `sha-<7>` for exactly
//! the tree `<commit>` has under those paths. A release commit touches only the changelog and the
//! version files, so its own commit has no image; the image of this commit is the release's. The
//! paths are read from the workflow itself, so they can never drift from what main builds. Exit 2
//! for input it refuses, 1 when no commit changed those paths or the workflow has no
//! `on.push.paths`.
//!
//! The workflow is read by a small reader of the two shapes the workflows use, a block list and a
//! flow list (`paths: ["a", "b"]`). Anything else is an error, never a guess.

use anyhow::{Context, Result, bail};

use crate::util::{Cmd, refuse};

/// The text of a scalar at the start of `s`: a double-quoted, single-quoted or plain one (which
/// ends at ` #` or the end, in a flow list also at `,` or `]`), and what follows it.
fn scalar(s: &str, flow: bool) -> Result<(String, &str)> {
    let s = s.trim_start();
    if let Some(rest) = s.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = rest.char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' => match chars.next() {
                    Some((_, e)) => out.push(e),
                    None => bail!("an unterminated string: {s}"),
                },
                '"' => return Ok((out, &rest[i + 1..])),
                _ => out.push(c),
            }
        }
        bail!("an unterminated string: {s}")
    } else if let Some(rest) = s.strip_prefix('\'') {
        let end = rest
            .find('\'')
            .with_context(|| format!("an unterminated string: {s}"))?;
        Ok((rest[..end].to_string(), &rest[end + 1..]))
    } else {
        let end = [s.find(" #"), flow.then(|| s.find([',', ']'])).flatten()]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(s.len());
        Ok((s[..end].trim_end().to_string(), &s[end..]))
    }
}

/// The items of a flow list `[a, "b"]`; `text` starts at its `[`.
fn flow_list(text: &str) -> Result<Vec<String>> {
    let mut rest = text
        .trim_start()
        .strip_prefix('[')
        .context("a flow list starts with [")?;
    let mut items = Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.starts_with(']') {
            return Ok(items);
        }
        let (item, after) = scalar(rest, true)?;
        items.push(item);
        rest = after.trim_start();
        if let Some(after) = rest.strip_prefix(',') {
            rest = after;
        } else if !rest.starts_with(']') {
            bail!("a flow list is not closed: {text}");
        }
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// A line that carries content: not blank, not a comment.
fn live(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty() && !t.starts_with('#')
}

/// `on.push.paths` of a workflow. `on` may be written `on`, `"on"` or `true` (YAML 1.1 reads the
/// bare key as a boolean).
pub fn push_paths(workflow: &str) -> Result<Vec<String>> {
    event_paths(workflow, "push")
}

/// The paths of `on.<event>.paths`, read as [`push_paths`] reads them.
pub(super) fn event_paths(workflow: &str, event: &str) -> Result<Vec<String>> {
    let lines: Vec<&str> = workflow.lines().collect();
    let none = || anyhow::anyhow!("no on.{event}.paths");

    // The children of a key: the lines after it that are indented deeper, as (start, end).
    let block = |start: usize, parent: usize| -> (usize, usize) {
        let mut end = start;
        while end < lines.len() && (!live(lines[end]) || indent(lines[end]) > parent) {
            end += 1;
        }
        (start, end)
    };
    // The first line in [from, to) that is `key:` at the shallowest indent of the range.
    let find = |from: usize, to: usize, keys: &[&str]| -> Option<usize> {
        let level = (from..to)
            .filter(|&i| live(lines[i]))
            .map(|i| indent(lines[i]))
            .min()?;
        (from..to).find(|&i| {
            live(lines[i])
                && indent(lines[i]) == level
                && keys.iter().any(|k| {
                    lines[i]
                        .trim()
                        .strip_prefix(k)
                        .is_some_and(|r| r.starts_with(':'))
                })
        })
    };

    let on = find(0, lines.len(), &["on", "\"on\"", "'on'", "true"])
        .filter(|&i| indent(lines[i]) == 0)
        .ok_or_else(none)?;
    let (s, e) = block(on + 1, 0);
    let trigger = find(s, e, &[event]).ok_or_else(none)?;
    let (s, e) = block(trigger + 1, indent(lines[trigger]));
    let paths = find(s, e, &["paths"]).ok_or_else(none)?;

    let after_key = lines[paths]
        .trim()
        .split_once(':')
        .map_or("", |x| x.1)
        .trim();
    let items = if after_key.starts_with('[') {
        // A flow list may run over several lines: join up to the closing bracket.
        let mut text = after_key.to_string();
        let mut i = paths + 1;
        while !text.contains(']') && i < e {
            text.push(' ');
            text.push_str(lines[i].trim());
            i += 1;
        }
        flow_list(&text)?
    } else if after_key.is_empty() || after_key.starts_with('#') {
        let mut items = Vec::new();
        for l in &lines[paths + 1..e] {
            if !live(l) {
                continue;
            }
            match l.trim().strip_prefix("- ") {
                Some(item) => items.push(scalar(item, false)?.0),
                None => break,
            }
        }
        items
    } else {
        bail!("on.{event}.paths is neither a block list nor a flow list");
    };
    if items.is_empty() {
        return Err(none());
    }
    Ok(items)
}

/// The pathspecs for `git log`: each path as a glob (GitHub's `**` and `*`), one argument each. A
/// negated path is refused: its meaning in a list of paths depends on order, which a pathspec
/// cannot say.
pub fn pathspecs(paths: &[String]) -> Result<Vec<String>> {
    paths
        .iter()
        .map(|p| {
            if p.starts_with('!') {
                bail!("a negated path ({p}) is not supported");
            }
            Ok(format!(":(glob){p}"))
        })
        .collect()
}

pub fn run(workflow: &str, commit: &str) -> Result<()> {
    let text = match std::fs::read_to_string(workflow) {
        Ok(t) => t,
        Err(_) => refuse!("no such workflow: {workflow}"),
    };
    let (code, sha) = Cmd::new("git")
        .args(["rev-parse", "--verify", "--quiet"])
        .arg(format!("{commit}^{{commit}}"))
        .probe()?;
    let sha = sha.trim();
    if code != 0 || sha.is_empty() {
        refuse!("not a commit: {commit}");
    }
    let paths = push_paths(&text).with_context(|| format!("in {workflow}"))?;
    let specs = pathspecs(&paths)?;
    let source = Cmd::new("git")
        .args(["log", "-1", "--format=%H", sha, "--"])
        .args(&specs)
        .output()?;
    let source = source.trim();
    if source.is_empty() {
        bail!("no commit at or before {sha} changed the paths of {workflow}");
    }
    println!("{source}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_block_list_is_read_with_its_comments() {
        let w = "name: x\non:\n  pull_request:\n    paths:\n      - \"nope/**\"\n  push:\n    branches: [main]\n    paths:\n      - \"a/**\"\n      # why\n      - 'b.md'\n      - c/*.rs # tail\n\npermissions:\n  contents: read\n";
        assert_eq!(push_paths(w).unwrap(), p(&["a/**", "b.md", "c/*.rs"]));
    }

    #[test]
    fn a_flow_list_is_read_and_pull_request_paths_are_not() {
        let w = "on:\n  pull_request:\n    paths: [\"nope\"]\n  push:\n    branches: [main]\n    paths: [\"web/**\", \"a, b/**\", plain/x]\njobs: {}\n";
        assert_eq!(push_paths(w).unwrap(), p(&["web/**", "a, b/**", "plain/x"]));
    }

    #[test]
    fn a_flow_list_over_two_lines_is_read() {
        let w = "on:\n  push:\n    paths: [\"a\",\n      \"b\"]\n";
        assert_eq!(push_paths(w).unwrap(), p(&["a", "b"]));
    }

    #[test]
    fn the_on_key_may_be_quoted() {
        let w = "\"on\":\n  push:\n    paths:\n      - a\n";
        assert_eq!(push_paths(w).unwrap(), p(&["a"]));
    }

    #[test]
    fn a_workflow_without_push_paths_is_an_error() {
        for w in [
            "name: x\n",
            "on:\n  pull_request:\n    paths: [a]\n",
            "on:\n  push:\n    branches: [main]\n",
            "on:\n  push:\n    paths: []\n",
            "on:\n  push:\n    paths:\njobs:\n  a:\n    paths: [x]\n",
        ] {
            let e = push_paths(w).unwrap_err().to_string();
            assert!(e.contains("no on.push.paths"), "{w:?}: {e}");
        }
    }

    #[test]
    fn a_path_that_is_not_a_list_is_an_error() {
        assert!(push_paths("on:\n  push:\n    paths: a/**\n").is_err());
    }

    #[test]
    fn a_negated_path_is_refused() {
        let e = pathspecs(&p(&["a/**", "!a/docs/**"])).unwrap_err();
        assert!(e.to_string().contains("negated path (!a/docs/**)"));
        assert_eq!(pathspecs(&p(&["a/**"])).unwrap(), p(&[":(glob)a/**"]));
    }

    #[test]
    fn the_real_workflows_read() {
        let root = crate::util::root();
        for w in ["orchestrator", "web"] {
            let text =
                std::fs::read_to_string(root.join(format!(".github/workflows/{w}.yml"))).unwrap();
            let paths = push_paths(&text).unwrap();
            assert!(
                paths.contains(&format!(".github/workflows/{w}.yml")),
                "{w}: {paths:?}"
            );
        }
    }
}
