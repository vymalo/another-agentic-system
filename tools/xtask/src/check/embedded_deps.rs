//! The embedded build stays a library, not a server (ADR 0076 decision 1: "a CI job fails when
//! the embedded build's normal dependency tree holds sqlx, an HTTP server, ...").
//!
//! `check embedded-deps [crate] [features]` (default: `orch-embed`, its default features), from
//! anywhere; the workspace is `orchestrator/`. With `features`, the crate is read without its
//! default features and with those (`orch-agent-adam embedded`: the adapter an application links,
//! ADR 0076 decision 5).
//!
//! `orch-embed` is the library composition root an application links: it composes the app and the
//! SQLite store and speaks no protocol. What must never appear on its **normal** edges is a web
//! server, a Postgres driver or sqlx: a desktop or a phone has none of them, and one Cargo.toml
//! edit away they would be pulled in silently. Dev-dependencies are out of scope: they are not
//! linked by an application.
//!
//! Exit 0 = the normal tree holds none of the banned families and one `libsqlite3-sys`. Exit 1 =
//! one is there (each is named), or the tree cannot be read.

use std::collections::BTreeSet;

use anyhow::{Result, bail};

use crate::util::{Cmd, root};

const WORKSPACE: &str = "orchestrator";
const SQLITE: &str = "libsqlite3-sys";
/// The families ADR 0076 names, matched as dash-separated words so `sqlx-core`,
/// `tokio-postgres-rustls`, `hyper-util`, `deadpool-postgres` and `adam-store-postgres` are caught
/// with their parent (the check exists so that a server or a database driver cannot arrive under
/// a new name).
const BANNED: [&str; 4] = ["axum", "sqlx", "hyper", "postgres"];

/// True for a package whose name holds a banned family as a dash-separated word.
pub fn is_banned(package: &str) -> bool {
    package.split('-').any(|word| BANNED.contains(&word))
}

/// The package names of `cargo tree --prefix none` output: the first word of each line, sorted
/// and unique.
pub fn packages(tree: &str) -> BTreeSet<String> {
    tree.lines()
        .filter_map(|l| l.split_whitespace().next())
        .map(String::from)
        .collect()
}

/// What is wrong with a normal tree, in the words the check prints; `None` when it is fine.
pub fn problem(crate_name: &str, tree: &BTreeSet<String>) -> Option<String> {
    let found: Vec<&str> = tree
        .iter()
        .map(String::as_str)
        .filter(|p| is_banned(p))
        .collect();
    if !found.is_empty() {
        return Some(format!(
            "{crate_name}'s normal dependency tree holds a server or a database driver (ADR 0076 decision 1):\n{}\nFind what brings it in with: (cd {WORKSPACE} && cargo tree -p {crate_name} -i <package> --edges normal)",
            found.join("\n")
        ));
    }
    if !tree.contains(SQLITE) {
        return Some(format!(
            "{crate_name}'s normal tree has no {SQLITE}, so it does not carry the SQLite store it is built on."
        ));
    }
    None
}

/// How many packages `cargo tree --duplicates` lists as `libsqlite3-sys` (one per version).
pub fn sqlite_copies(duplicates: &str) -> usize {
    duplicates.lines().filter(|l| l.starts_with(SQLITE)).count()
}

/// The version in the first line of `cargo tree -i libsqlite3-sys`, as the old `sed` printed it.
pub fn sqlite_version(inverted: &str) -> String {
    inverted
        .lines()
        .next()
        .and_then(|l| l.strip_prefix(&format!("{SQLITE} ")))
        .unwrap_or("")
        .to_string()
}

fn tree_args(crate_name: &str, features: &str) -> Vec<String> {
    let mut args: Vec<String> = ["tree", "-p", crate_name].map(String::from).into();
    if !features.is_empty() {
        args.extend(["--no-default-features", "--features", features].map(String::from));
    }
    args.extend(["--edges", "normal", "--prefix", "none"].map(String::from));
    args
}

fn cargo_tree(crate_name: &str, features: &str, extra: &[&str]) -> Result<(i32, String)> {
    Cmd::new("cargo")
        .dir(root().join(WORKSPACE))
        .args(tree_args(crate_name, features))
        .args(extra)
        .probe()
}

pub fn run(crate_name: Option<&str>, features: Option<&str>) -> Result<()> {
    let crate_name = crate_name.unwrap_or("orch-embed");
    let features = features.unwrap_or("");
    if !root().join(WORKSPACE).is_dir() {
        eprintln!("::error::{WORKSPACE} does not exist; run this from the repository root.");
        bail!("no {WORKSPACE}");
    }

    let (code, out) = cargo_tree(crate_name, features, &[])?;
    let tree = packages(&out);
    if code != 0 || tree.is_empty() {
        eprintln!("::error::cargo tree answered nothing for {crate_name}.");
        bail!("cargo tree could not read {crate_name}'s normal dependencies");
    }
    if let Some(why) = problem(crate_name, &tree) {
        eprintln!("::error::{why}");
        bail!("{crate_name}'s embedded build is not a library only");
    }

    // One SQLite driver, at one version: two `libsqlite3-sys` are two native libraries linked
    // into the application, which is not a thing a phone build survives.
    let (_, inverted) = cargo_tree(crate_name, features, &["-i", SQLITE])?;
    let version = sqlite_version(&inverted);
    let (_, duplicates) = cargo_tree(crate_name, features, &["--duplicates"])?;
    if sqlite_copies(&duplicates) > 1 {
        eprintln!(
            "::error::{crate_name} links more than one {SQLITE}; the embedded build wants exactly one."
        );
        bail!("more than one {SQLITE}");
    }

    // E5 measures the embedded set from here: the count is cheap now and would not be later.
    let with = if features.is_empty() {
        String::new()
    } else {
        format!(" (features: {features})")
    };
    println!(
        "embedded deps: {crate_name}{with}'s normal tree holds no axum, sqlx, hyper or Postgres crate; one {SQLITE} {version}; {} packages.",
        tree.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(text: &str) -> BTreeSet<String> {
        packages(text)
    }

    #[test]
    fn a_family_is_banned_by_its_dash_separated_words() {
        for banned in [
            "axum",
            "axum-core",
            "sqlx",
            "sqlx-core",
            "hyper",
            "hyper-util",
            "postgres",
            "tokio-postgres",
            "tokio-postgres-rustls",
            "deadpool-postgres",
            "adam-store-postgres",
            "postgres-protocol",
        ] {
            assert!(is_banned(banned), "{banned}");
        }
        for fine in [
            "tokio",
            "libsqlite3-sys",
            "hyperlink",
            "axum_like",
            "rusqlite",
            "serde",
        ] {
            assert!(!is_banned(fine), "{fine}");
        }
    }

    #[test]
    fn the_packages_are_the_first_word_of_each_line() {
        let out = "orch-embed v0.1.0 (/w/orchestrator/crates/embed)\nserde v1.0.1\nserde_derive v1.0.1 (proc-macro)\nserde v1.0.1 (*)\n\n";
        assert_eq!(
            tree(out).into_iter().collect::<Vec<_>>(),
            ["orch-embed", "serde", "serde_derive"]
        );
        assert!(tree("").is_empty());
    }

    #[test]
    fn a_server_in_the_tree_is_named() {
        let t = tree("orch-embed v1\nlibsqlite3-sys v0.30\nhyper-util v0.1\naxum v0.8\n");
        let why = problem("orch-embed", &t).expect("a problem");
        assert!(why.contains("holds a server or a database driver"), "{why}");
        assert!(why.contains("axum\nhyper-util"), "{why}");
        assert!(
            why.contains("cargo tree -p orch-embed -i <package> --edges normal"),
            "{why}"
        );
    }

    #[test]
    fn a_tree_without_sqlite_is_not_the_embedded_store() {
        let why = problem("orch-embed", &tree("orch-embed v1\nserde v1\n")).expect("a problem");
        assert!(why.contains("has no libsqlite3-sys"), "{why}");
    }

    #[test]
    fn a_clean_tree_has_no_problem() {
        assert_eq!(
            problem(
                "orch-embed",
                &tree("orch-embed v1\nlibsqlite3-sys v0.30.1\nrusqlite v0.32\n")
            ),
            None
        );
    }

    #[test]
    fn two_copies_of_the_sqlite_driver_are_counted() {
        assert_eq!(
            sqlite_copies("libsqlite3-sys v0.30.1\n\nlibsqlite3-sys v0.28.0\nserde v1\n"),
            2
        );
        assert_eq!(sqlite_copies("serde v1\n"), 0);
        assert_eq!(sqlite_copies(""), 0);
    }

    #[test]
    fn the_sqlite_version_is_read_from_the_inverted_tree() {
        assert_eq!(
            sqlite_version("libsqlite3-sys v0.30.1\n└── rusqlite v0.32\n"),
            "v0.30.1"
        );
        assert_eq!(sqlite_version(""), "");
    }

    #[test]
    fn the_tree_is_read_without_defaults_when_features_are_named() {
        assert_eq!(
            tree_args("orch-embed", "").join(" "),
            "tree -p orch-embed --edges normal --prefix none"
        );
        assert_eq!(
            tree_args("orch-agent-adam", "embedded").join(" "),
            "tree -p orch-agent-adam --no-default-features --features embedded --edges normal --prefix none"
        );
    }
}
