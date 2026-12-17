//! Two checkouts must get two compose project names: compose.yaml pins no `name:`, so Compose
//! derives the project from the checkout's directory.
//!
//! `ci compose-project`: fails when compose.yaml has a top-level `name:`, or when two copies of it
//! in two directories (`wt-a`, `wt-b`) get the same project name from `docker compose config`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::util::{Cmd, root};

/// True when a top-level `name:` pins the project (`grep -q '^name:'`).
pub fn pins_a_name(compose: &str) -> bool {
    compose.lines().any(|l| l.starts_with("name:"))
}

/// The project name in `docker compose config --format json`: the `  "name": "..."` line at
/// two-space indent, as the old `sed` read it.
pub fn project_name(json: &str) -> Option<String> {
    json.lines().find_map(|l| {
        let rest = l.strip_prefix("  \"name\": \"")?;
        let rest = rest.strip_suffix(',').unwrap_or(rest);
        Some(rest.strip_suffix('"')?.to_string())
    })
}

/// A directory that is removed when it goes out of scope.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Self> {
        let dir =
            std::env::temp_dir().join(format!("xtask-compose-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn name_of(dir: &Path) -> Result<String> {
    let (code, out) = Cmd::new("docker")
        .args(["compose", "--project-directory"])
        .arg(dir)
        .arg("--file")
        .arg(dir.join("compose.yaml"))
        .args(["config", "--format", "json"])
        .output_code()?;
    Ok(if code == 0 {
        project_name(&out).unwrap_or_default()
    } else {
        String::new()
    })
}

pub fn run() -> Result<()> {
    let compose = root().join("compose.yaml");
    let text =
        std::fs::read_to_string(&compose).with_context(|| format!("read {}", compose.display()))?;
    if pins_a_name(&text) {
        bail!("compose.yaml pins a project name; remove the top-level 'name:'");
    }
    let scratch = Scratch::new()?;
    let mut names = Vec::new();
    for w in ["a", "b"] {
        let dir = scratch.0.join(format!("wt-{w}"));
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("compose.yaml"), &text)?;
        names.push(name_of(&dir)?);
    }
    let (a, b) = (&names[0], &names[1]);
    if a.is_empty() || a == b {
        bail!("two checkouts gave project names '{a}' and '{b}'");
    }
    println!("ok: two checkouts give '{a}' and '{b}'");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_top_level_name_is_a_pinned_project() {
        assert!(pins_a_name("name: another\nservices: {}\n"));
        assert!(!pins_a_name("services:\n  web:\n    name: x\n"));
        assert!(!pins_a_name("# name: another\nservices: {}\n"));
    }

    #[test]
    fn the_project_name_is_read_from_the_json() {
        let json = "{\n  \"name\": \"wt-a\",\n  \"services\": {\n    \"web\": {\n      \"name\": \"no\"\n    }\n  }\n}\n";
        assert_eq!(project_name(json).as_deref(), Some("wt-a"));
        assert_eq!(
            project_name("{\n  \"name\": \"last\"\n}").as_deref(),
            Some("last")
        );
        assert_eq!(project_name("{}"), None);
    }
}
