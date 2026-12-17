//! The projection's digest table may change a line it already had only when its version rises
//! (docs/api/history/rules.md rule 7, `orchestrator/crates/agui-projection/tests/projection-digests.txt`).
//!
//! The first line is `projection <n>`; every other line is `<golden> <sha256 of its frames>`.
//! Against the base ref: a line that was there and is gone or different needs a higher `<n>`; a
//! line that is new, or a table that did not exist, passes. A golden that is deleted is a change of
//! the table too.
//!
//! `check projection-digests <base-ref>` (CI: `origin/<base branch>`).

use anyhow::{Context, Result, bail};

use crate::util::{Cmd, root};

pub const TABLE: &str = "orchestrator/crates/agui-projection/tests/projection-digests.txt";

/// The number of `projection <n>` on the first line.
pub fn version(table: &str) -> Option<u64> {
    table
        .lines()
        .next()?
        .strip_prefix("projection ")?
        .trim()
        .parse()
        .ok()
}

/// The lines (not the version line) of the old table that the new one no longer holds as they were.
pub fn changed_lines<'a>(old: &'a str, new: &str) -> Vec<&'a str> {
    old.lines()
        .skip(1)
        .filter(|l| !new.lines().any(|n| n == *l))
        .collect()
}

/// The verdict: `Ok` with the line to print, or the error text.
pub fn verdict(old: &str, new: &str) -> Result<String, String> {
    let (Some(old_v), Some(new_v)) = (version(old), version(new)) else {
        return Err(format!(
            "::error::the first line of {TABLE} must be 'projection <n>'."
        ));
    };
    let changed = changed_lines(old, new);
    if !changed.is_empty() && new_v <= old_v {
        return Err(format!(
            "::error::a pinned line of {TABLE} changed or went, and PROJECTION_VERSION stayed at {old_v}. The frames written for an event already in a log changed: raise the version (crates/agui-projection/src/history.rs) and the first line of the table, or undo the change.\n{}",
            changed.join("\n")
        ));
    }
    Ok(format!(
        "projection digests: ok (version {old_v} -> {new_v})."
    ))
}

pub fn run(base: &str) -> Result<()> {
    let at_base = format!("{base}:{TABLE}");
    let exists = Cmd::new("git")
        .args(["cat-file", "-e", &at_base])
        .output_code()?
        .0
        == 0;
    if !exists {
        println!("projection digests: no table at {base}, nothing to compare.");
        return Ok(());
    }
    let old = Cmd::new("git").args(["show", &at_base]).output()?;
    let path = root().join(TABLE);
    let new = std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    match verdict(&old, &new) {
        Ok(line) => {
            println!("{line}");
            Ok(())
        }
        Err(text) => {
            eprintln!("{text}");
            bail!("projection-digests: a pinned line changed and the version did not rise")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "projection 3\na.json aaa\nb.json bbb\n";

    #[test]
    fn the_version_is_the_first_line() {
        assert_eq!(version(OLD), Some(3));
        assert_eq!(version("a.json aaa\n"), None);
        assert_eq!(version(""), None);
    }

    #[test]
    fn a_new_line_passes_at_the_same_version() {
        let new = "projection 3\na.json aaa\nb.json bbb\nc.json ccc\n";
        assert!(verdict(OLD, new).is_ok());
    }

    #[test]
    fn a_changed_line_at_the_same_version_fails() {
        let new = "projection 3\na.json XXX\nb.json bbb\n";
        let err = verdict(OLD, new).unwrap_err();
        assert!(err.contains("a.json aaa"), "{err}");
        assert!(err.contains("stayed at 3"), "{err}");
    }

    #[test]
    fn a_dropped_line_at_the_same_version_fails() {
        assert!(verdict(OLD, "projection 3\na.json aaa\n").is_err());
    }

    #[test]
    fn a_changed_line_passes_when_the_version_rises() {
        let new = "projection 4\na.json XXX\nb.json bbb\n";
        assert_eq!(
            verdict(OLD, new).unwrap(),
            "projection digests: ok (version 3 -> 4)."
        );
    }

    #[test]
    fn a_version_line_that_is_not_one_fails() {
        assert!(verdict(OLD, "a.json aaa\n").is_err());
    }
}
