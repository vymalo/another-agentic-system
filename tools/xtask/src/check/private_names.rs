//! This repository is public, and it names no private repository: neither of the operator's two
//! private repositories nor the organisation that holds them, in any tracked file. A fact this
//! repository needs from one of them (a wire shape, a header, a route) is written here in neutral
//! words ("the deployment's ledger", "the owner's private decision log"), never by its repository,
//! path, crate or decision number.
//!
//! The names are assembled from pieces so that this file does not match itself. The vendored
//! skill folders, the agents' adapters and the skills lock file are copied from upstream as they
//! are, and are left out.

use anyhow::{Result, bail};

use crate::util::Cmd;

/// The three names, in pieces so that no line of this file holds one.
pub fn pattern() -> String {
    [
        concat!("another-", "backend"),
        concat!("another-", "context"),
        concat!("sky", "engpro"),
    ]
    .join("|")
}

const EXCLUDED: [&str; 5] = [
    ".agents/skills",
    ".claude",
    ".goose",
    ".kiro",
    "skills-lock.json",
];

/// The text of the failure line, from the matches `git grep` printed.
pub fn summary(matches: &str) -> String {
    let count = matches.lines().count();
    format!(
        "private names: {count} line(s) name a private repository or its organisation; use neutral words"
    )
}

pub fn run() -> Result<()> {
    let mut cmd = Cmd::new("git")
        .args(["grep", "-nIiE"])
        .arg(pattern())
        .args(["--", "."]);
    for dir in EXCLUDED {
        cmd = cmd.arg(format!(":(exclude){dir}"));
    }
    let (code, out) = cmd.output_code()?;
    match code {
        // 1 is `git grep`'s "no match"
        1 => {
            println!("private names: none in any tracked file");
            Ok(())
        }
        0 => {
            eprint!("{out}");
            eprintln!("{}", summary(&out));
            bail!("private-names: a tracked file names a private repository")
        }
        other => bail!("git grep failed (exit {other})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pattern_holds_the_three_names() {
        let p = pattern();
        assert_eq!(p.split('|').count(), 3);
        assert!(p.contains(concat!("sky", "engpro")));
    }

    #[test]
    fn the_summary_counts_lines() {
        assert!(summary("a:1:x\nb:2:y\n").starts_with("private names: 2 line(s)"));
    }
}
