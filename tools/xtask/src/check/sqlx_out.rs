//! sqlx stays out of the orchestrator's workspace (ADR 0076): every Postgres crate is on
//! tokio-postgres through orch-pg-connect and orch-pg-migrate, and nothing may bring sqlx back,
//! not even as a dev-dependency or through another crate's dependencies. The lockfile is the whole
//! tree.
//!
//! `check sqlx-out [path to Cargo.lock]` (default `orchestrator/Cargo.lock`) fails when a package
//! is named `sqlx`, `sqlx-*` or `*-sqlx`, and names each one.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use crate::util::root;

pub const DEFAULT_LOCK: &str = "orchestrator/Cargo.lock";

/// The packages of a lockfile that have `sqlx` as one of their dash-separated words: sqlx itself,
/// its crates (sqlx-core, sqlx-postgres, ...) and a wrapper named after it (jiff-sqlx).
pub fn sqlx_packages(lock: &str) -> BTreeSet<String> {
    lock.lines()
        .filter_map(|l| l.strip_prefix("name = \"")?.strip_suffix('"'))
        .filter(|name| name.split('-').any(|word| word == "sqlx"))
        .map(str::to_string)
        .collect()
}

pub fn run(lock: Option<&Path>) -> Result<()> {
    let path: PathBuf = lock.map_or_else(|| root().join(DEFAULT_LOCK), Path::to_path_buf);
    let shown = path.display();
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("::error::{shown} does not exist.");
        bail!("sqlx-out: no lockfile");
    };
    let found = sqlx_packages(&text);
    if found.is_empty() {
        println!("sqlx out: {shown} holds no sqlx package.");
        return Ok(());
    }
    eprintln!(
        "::error::{shown} holds sqlx again; the orchestrator's Postgres crates use tokio-postgres (orch-pg-connect, orch-pg-migrate):"
    );
    for name in &found {
        eprintln!("{name}");
    }
    eprintln!(
        "Find what brings it in with: (cd orchestrator && cargo tree -i <package> --workspace --all-features --edges all)"
    );
    bail!("sqlx-out: {} package(s)", found.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lock(names: &[&str]) -> String {
        names
            .iter()
            .map(|n| format!("[[package]]\nname = \"{n}\"\nversion = \"1.0.0\"\n"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_lock_without_sqlx_is_clean() {
        let l = lock(&["tokio-postgres", "sqlite", "squeal"]);
        assert!(sqlx_packages(&l).is_empty());
    }

    #[test]
    fn sqlx_and_its_wrappers_are_found() {
        let l = lock(&["sqlx", "sqlx-core", "jiff-sqlx", "a-sqlx-b", "tokio"]);
        let found: Vec<_> = sqlx_packages(&l).into_iter().collect();
        assert_eq!(found, ["a-sqlx-b", "jiff-sqlx", "sqlx", "sqlx-core"]);
    }

    #[test]
    fn a_name_that_only_contains_the_letters_is_not_sqlx() {
        assert!(sqlx_packages(&lock(&["mysqlx", "sqlxx", "xsqlx"])).is_empty());
    }

    #[test]
    fn the_repository_lock_is_clean() {
        let text = std::fs::read_to_string(root().join(DEFAULT_LOCK)).unwrap();
        assert!(sqlx_packages(&text).is_empty());
    }
}
