//! The two AA-SSDLC guardrails on the docs (ADR 0116), run by the `check` job of docs.yml and by hand:
//!   1. the agent guide is within its word budget (aa-context-budget);
//!   2. the paragraphs a change touched pass the plain-language check (aa-plain-language), read
//!      against the base.
//!
//! `ci docs-prose [BASE]`. BASE is a commit or a ref; default `$BASE`, then `origin/main`. The
//! prose check reads the base with `--diff`, so the clone needs its history (`fetch-depth: 0`). A
//! page nobody touched is never checked.

use anyhow::{Result, bail};

use crate::util::Cmd;

const SKILLS: &str = ".agents/skills";

/// Not ours: the vendored skills, the agents' adapters, the changelog, the third-party notices and
/// the vendored coder folder (dev/coder, copies of another repository).
const NOT_OURS: [&str; 9] = [
    ".agents/skills",
    ".claude",
    ".goose",
    ".kiro",
    ".opencode",
    ".gemini",
    "CHANGELOG.md",
    "third-party-notices.md",
    "dev/coder",
];

/// The base: the argument, else `$BASE`, else `origin/main`. An empty value counts as missing
/// (`${1:-${BASE:-origin/main}}`).
pub fn pick_base(arg: Option<&str>, env: Option<&str>) -> String {
    [arg, env]
        .into_iter()
        .flatten()
        .find(|s| !s.is_empty())
        .unwrap_or("origin/main")
        .to_string()
}

/// The arguments of the `git diff` that lists the Markdown pages a change adds, changes or renames.
pub fn diff_args(base: &str) -> Vec<String> {
    let mut a: Vec<String> = [
        "diff",
        "--name-only",
        "--diff-filter=AMR",
        &format!("{base}...HEAD"),
        "--",
        "*.md",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    a.extend(NOT_OURS.iter().map(|p| format!(":!{p}")));
    a
}

pub fn run(base: Option<&str>) -> Result<()> {
    let env = std::env::var("BASE").ok();
    let base = pick_base(base, env.as_deref());

    let code = Cmd::new("node")
        .arg(format!(
            "{SKILLS}/aa-context-budget/scripts/context-budget.mjs"
        ))
        .arg("--strict")
        .status()?;
    if code != 0 {
        bail!("the agent guide is over its budget (exit {code})");
    }

    let listing = Cmd::new("git").args(diff_args(&base)).output()?;
    let files: Vec<&str> = listing.lines().filter(|l| !l.is_empty()).collect();
    if files.is_empty() {
        println!("prose-check: no Markdown page changed against {base}");
        return Ok(());
    }

    let code = Cmd::new("node")
        .arg(format!(
            "{SKILLS}/aa-plain-language/scripts/prose-check.mjs"
        ))
        .args(["--strict", "--diff", &base])
        .args(&files)
        .status()?;
    if code != 0 {
        bail!("the prose check failed (exit {code})");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_base_is_the_argument_then_the_variable_then_main() {
        assert_eq!(pick_base(Some("abc"), Some("def")), "abc");
        assert_eq!(pick_base(None, Some("def")), "def");
        assert_eq!(pick_base(Some(""), Some("def")), "def");
        assert_eq!(pick_base(None, Some("")), "origin/main");
        assert_eq!(pick_base(None, None), "origin/main");
    }

    #[test]
    fn the_diff_reads_markdown_and_leaves_out_what_is_not_ours() {
        let a = diff_args("origin/main");
        assert_eq!(a[3], "origin/main...HEAD");
        assert!(a.contains(&"*.md".to_string()));
        for p in [
            ":!.agents/skills",
            ":!CHANGELOG.md",
            ":!dev/coder",
            ":!.claude",
        ] {
            assert!(a.contains(&p.to_string()), "{p}");
        }
    }
}
