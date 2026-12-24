//! `check vendored`: the mocks and the agent folder vendored from vymalo/another-adam-rs under
//! `dev/coder/` have not drifted (ADR 0014, `dev/coder/UPSTREAM`).
//!
//!     cargo xtask check vendored
//!
//! 1. Every file under `dev/coder/wiremock`, `dev/coder/git-server` and `dev/coder/coder-agent` (the
//!    `mcp.json` that points the coder at the mock GitHub MCP server) must equal the file at the same
//!    path below `dev/` upstream at the commit recorded in `dev/coder/UPSTREAM`, and every file under
//!    `dev/coder/agent` (the folder the coder reads at run time, mounted at `/etc/adam/agent`) the file
//!    at the same path below `crates/adam-coder/agent/` upstream.
//! 2. Nothing is missing: every body file a vendored WireMock mapping names (`bodyFileName`) is
//!    vendored too, and `dev/coder/git-server`, `dev/coder/coder-agent` and `dev/coder/agent` hold
//!    exactly the files of `dev/git-server`, `dev/coder-agent` and `crates/adam-coder/agent` upstream
//!    at that commit. The mappings are a deliberate subset (the scripted coder run only): a mapping
//!    the coder starts to need upstream shows up as an unmatched request in `cargo xtask dev e2e coder`.
//!    `dev/coder/wiremock/mock-github/mappings` holds every mapping of the mock GitHub upstream.
//! 3. `compose.yaml` must pin the adam image to the tag `sha-<first 7 characters of that commit>`,
//!    with a digest, so the image, the mocks and the agent folder are always the same upstream
//!    commit. The pin is written once (`x-adam-image`) and the coder and the agents that are only a
//!    folder (`adam-agent` ships in the same image) all take it by alias: no other line of
//!    `compose.yaml` may name an image of that repository.
//!
//! `RAW_BASE` replaces `https://raw.githubusercontent.com` and `GITHUB_API` replaces
//! `https://api.github.com` (for a mirror or a test). `GITHUB_TOKEN`, when set, authenticates the
//! one API call (the anonymous rate limit is low on shared runners). Needs curl, jq and network
//! access. Prints one `ok` or `FAIL` line per check and exits 1 if anything drifted.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::Result;

use super::mocks::jqr;
use crate::util::{Cmd, Exit, TempDir, root};

const UPSTREAM: &str = "dev/coder/UPSTREAM";
const VENDORED: [&str; 4] = [
    "dev/coder/wiremock",
    "dev/coder/git-server",
    "dev/coder/coder-agent",
    "dev/coder/agent",
];
/// The directories that hold exactly the files of a directory upstream. The mock GitHub is vendored
/// whole (a mapping it lacks answers 404 to a call the coder makes, as git-data.json did for the
/// signed publish).
const COMPLETE: [(&str, &str); 4] = [
    ("dev/coder/git-server", "dev/git-server"),
    ("dev/coder/coder-agent", "dev/coder-agent"),
    ("dev/coder/agent", "crates/adam-coder/agent"),
    (
        "dev/coder/wiremock/mock-github/mappings",
        "dev/wiremock/mock-github/mappings",
    ),
];
const IMAGE: &str = "ghcr.io/vymalo/another-adam-rs/coder";
const RETRY: [&str; 5] = ["-fsSL", "--retry", "3", "--retry-delay", "2"];

/// Where upstream is read from.
struct Source {
    raw: String,
    api: String,
    token: Option<String>,
}

impl Source {
    fn from_env() -> Self {
        // An empty variable is an unset one.
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        Self {
            raw: var("RAW_BASE").unwrap_or_else(|| "https://raw.githubusercontent.com".into()),
            api: var("GITHUB_API").unwrap_or_else(|| "https://api.github.com".into()),
            token: var("GITHUB_TOKEN"),
        }
    }
}

pub fn run() -> Result<()> {
    check(&root(), &Source::from_env())
}

/// The value of the first `name=` line.
fn field(text: &str, name: &str) -> String {
    text.lines()
        .find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
        .unwrap_or_default()
        .to_string()
}

/// Why the recorded commit and repository cannot be used, if they cannot.
fn refusal(commit: &str, repo: &str) -> Option<String> {
    let lower_hex = |c: char| matches!(c, '0'..='9' | 'a'..='f');
    if commit.is_empty() || !commit.chars().all(lower_hex) {
        Some(format!("commit '{commit}' is not a full lower-case sha"))
    } else if commit.len() != 40 {
        Some(format!("commit '{commit}' is not 40 characters"))
    } else if repo.is_empty() {
        Some("no repo".to_string())
    } else {
        None
    }
}

/// The path upstream of a vendored file. The agent folder lives below `crates/adam-coder/agent`
/// upstream, everything else below `dev/` at the same relative path.
fn upstream_path(file: &str) -> String {
    match file.strip_prefix("dev/coder/agent/") {
        Some(rest) => format!("crates/adam-coder/agent/{rest}"),
        None => format!("dev/{}", file.strip_prefix("dev/coder/").unwrap_or(file)),
    }
}

/// The regular files under `dir` (`find dir -type f`), as paths relative to `root`.
fn files_under(root: &Path, dir: &str, out: &mut Vec<String>) {
    let entries = match fs::read_dir(root.join(dir)) {
        Ok(entries) => entries,
        Err(err) => {
            eprintln!("cannot read {dir}: {err}");
            return;
        }
    };
    for entry in entries.flatten() {
        let path = format!("{dir}/{}", entry.file_name().to_string_lossy());
        match entry.file_type() {
            Ok(t) if t.is_dir() => files_under(root, &path, out),
            Ok(t) if t.is_file() => out.push(path),
            _ => {}
        }
    }
}

/// The names in `dir` that a shell glob `*` matches (no hidden ones), sorted.
fn glob_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.'))
        .collect();
    names.sort();
    names
}

/// Every value of a `"bodyFileName": "..."` member in a mapping, each once, sorted.
fn body_file_names(mapping: &str) -> BTreeSet<String> {
    const SPACE: [char; 5] = [' ', '\t', '\r', '\x0b', '\x0c'];
    let mut names = BTreeSet::new();
    for line in mapping.lines() {
        let mut rest = line;
        while let Some(at) = rest.find("\"bodyFileName\"") {
            rest = &rest[at + "\"bodyFileName\"".len()..];
            let value = rest
                .trim_start_matches(SPACE)
                .strip_prefix(':')
                .and_then(|v| v.trim_start_matches(SPACE).strip_prefix('"'))
                .and_then(|v| v.split_once('"'));
            if let Some((name, after)) = value {
                names.insert(name.trim_matches([' ', '\t']).to_string());
                rest = after;
            }
        }
    }
    names
}

/// The lines that tell two sorted sets apart, in the order `diff` gives them: between two common
/// names, first what only upstream has, then what only this repository has.
fn set_diff(upstream: &BTreeSet<String>, local: &BTreeSet<String>) -> Vec<String> {
    let mut lines = Vec::new();
    let (mut missing, mut extra) = (Vec::new(), Vec::new());
    for name in upstream.union(local) {
        match (upstream.contains(name), local.contains(name)) {
            (true, false) => missing.push(format!("  missing here: {name}")),
            (false, true) => extra.push(format!("  not upstream: {name}")),
            _ => {
                lines.append(&mut missing);
                lines.append(&mut extra);
            }
        }
    }
    lines.append(&mut missing);
    lines.append(&mut extra);
    lines
}

/// The checks of `compose.yaml`: each verdict, and whether it passed.
fn compose_checks(compose: &str, short: &str) -> [(bool, String); 3] {
    let pin = format!("x-adam-image: &adam-image {IMAGE}:sha-{short}@sha256:");
    let pinned = compose.lines().any(|l| {
        l.strip_prefix(&pin).is_some_and(|rest| {
            let digest = rest
                .chars()
                .take_while(|c| matches!(c, '0'..='9' | 'a'..='f'));
            digest.count() == 64 && rest[64..].chars().next().is_none_or(char::is_whitespace)
        })
    });
    let code = || compose.lines().filter(|l| !l.trim_start().starts_with('#'));
    let others = code()
        .filter(|l| l.contains("ghcr.io/vymalo/another-adam-rs/"))
        .filter(|l| !l.starts_with("x-adam-image: &adam-image "))
        .count();
    let uses = code().filter(|l| l.contains("image: *adam-image")).count();
    [
        (
            pinned,
            if pinned {
                format!("compose.yaml pins x-adam-image to coder:sha-{short}@sha256:...")
            } else {
                format!(
                    "compose.yaml does not pin 'x-adam-image: &adam-image {IMAGE}:sha-{short}@sha256:<digest>'"
                )
            },
        ),
        (
            others == 0,
            if others == 0 {
                "compose.yaml names no other image of vymalo/another-adam-rs (the services use *adam-image)".into()
            } else {
                "compose.yaml names an image of vymalo/another-adam-rs outside x-adam-image: use *adam-image".into()
            },
        ),
        (
            uses >= 2,
            if uses >= 2 {
                format!(
                    "the coder and the adam-agent services take the pin ({uses} uses of *adam-image)"
                )
            } else {
                format!(
                    "compose.yaml uses *adam-image {uses} times: the coder and x-adam-agent should both take the pin"
                )
            },
        ),
    ]
}

/// Prints the verdicts and keeps whether any failed.
#[derive(Default)]
struct Report {
    failed: bool,
}

impl Report {
    fn ok(&self, line: &str) {
        println!("ok    {line}");
    }

    fn fail(&mut self, line: &str) {
        eprintln!("FAIL  {line}");
        self.failed = true;
    }
}

/// The body of the tree listing, or an empty text when the request fails (curl says why).
fn tree(source: &Source, url: &str) -> Result<String> {
    let mut curl = Cmd::new("curl").args(RETRY);
    if let Some(token) = &source.token {
        curl = curl.args(["-H", &format!("Authorization: Bearer {token}")]);
    }
    let (code, body) = curl.arg(url).output_code()?;
    Ok(if code == 0 {
        body.trim_end_matches('\n').to_string()
    } else {
        String::new()
    })
}

fn check(root: &Path, source: &Source) -> Result<()> {
    let upstream = fs::read_to_string(root.join(UPSTREAM)).unwrap_or_else(|err| {
        eprintln!("cannot read {UPSTREAM}: {err}");
        String::new()
    });
    let (repo, commit) = (field(&upstream, "repo"), field(&upstream, "commit"));
    let mut report = Report::default();
    if let Some(why) = refusal(&commit, &repo) {
        report.fail(&format!("{UPSTREAM}: {why}"));
        return Err(Exit(1).into());
    }

    // 1. Every vendored file equals the one upstream.
    let mut files = Vec::new();
    for dir in VENDORED {
        files_under(root, dir, &mut files);
    }
    files.sort();
    let tmp = TempDir::new("vendored")?;
    let fetched = tmp.path().join("file");
    for file in &files {
        let path = upstream_path(file);
        let url = format!("{}/{repo}/{commit}/{path}", source.raw);
        let (code, _) = Cmd::new("curl")
            .args(RETRY)
            .arg("-o")
            .arg(&fetched)
            .arg(&url)
            .output_code()?;
        if code != 0 {
            report.fail(&format!("{file}: cannot fetch {url}"));
        } else if matches!(
            (fs::read(root.join(file)), fs::read(&fetched)),
            (Ok(here), Ok(there)) if here == there
        ) {
            report.ok(file);
        } else {
            report.fail(&format!("{file} differs from {path} at {commit}"));
        }
    }
    if files.is_empty() {
        report.fail("no vendored files found");
        return Err(Exit(1).into());
    }

    // 2. Every body file a vendored mapping names is vendored next to it.
    let wiremock = root.join("dev/coder/wiremock");
    for mock in glob_names(&wiremock) {
        let dir = format!("dev/coder/wiremock/{mock}");
        for name in glob_names(&wiremock.join(&mock).join("mappings")) {
            if !name.ends_with(".json") {
                continue;
            }
            let mapping = format!("{dir}/mappings/{name}");
            let text = fs::read(root.join(&mapping)).unwrap_or_else(|err| {
                eprintln!("cannot read {mapping}: {err}");
                Vec::new()
            });
            for body in body_file_names(&String::from_utf8_lossy(&text)) {
                if root.join(format!("{dir}/__files/{body}")).is_file() {
                    report.ok(&format!("{mapping}: {body} is vendored"));
                } else {
                    report.fail(&format!(
                        "{mapping} names {body}, but {dir}/__files/{body} is not vendored"
                    ));
                }
            }
        }
    }

    // ... and the directories that are vendored whole hold exactly the upstream files.
    let tree_url = format!("{}/repos/{repo}/git/trees/{commit}?recursive=1", source.api);
    let listed = tree(source, &tree_url)?;
    if listed.is_empty() {
        report.fail(&format!("cannot list {repo} at {commit} ({tree_url})"));
    } else if jqr(&listed, ".truncated")? != "false" {
        report.fail(&format!(
            "the tree of {repo} at {commit} is truncated; cannot check completeness"
        ));
    } else {
        for (local, remote) in COMPLETE {
            let prefix = format!("{remote}/");
            let paths = jqr(&listed, r#".tree[] | select(.type == "blob") | .path"#)?;
            // An empty side is one empty name, as `printf '%s\n' ""` gave `diff`.
            let or_empty = |mut set: BTreeSet<String>| {
                if set.is_empty() {
                    set.insert(String::new());
                }
                set
            };
            let there = or_empty(
                paths
                    .lines()
                    .filter(|p| p.starts_with(&prefix))
                    .map(str::to_string)
                    .collect(),
            );
            let mut found = Vec::new();
            files_under(root, local, &mut found);
            let here = or_empty(found.iter().map(|f| upstream_path(f)).collect());
            if there == here {
                report.ok(&format!("{local} holds every file of {remote}"));
            } else {
                report.fail(&format!(
                    "{local} and {remote} at {commit} hold different files:"
                ));
                for line in set_diff(&there, &here) {
                    eprintln!("{line}");
                }
            }
        }
    }

    // 3. The image pin is the same commit, written once.
    let short = &commit[..7];
    let compose = fs::read(root.join("compose.yaml")).unwrap_or_else(|err| {
        eprintln!("cannot read compose.yaml: {err}");
        Vec::new()
    });
    for (passed, line) in compose_checks(&String::from_utf8_lossy(&compose), short) {
        if passed {
            report.ok(&line);
        } else {
            report.fail(&line);
        }
    }

    if report.failed {
        return Err(Exit(1).into());
    }
    println!("vendored files match {repo}@{short}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMIT: &str = "01f72a4ef62ec87471778fb2d02dffb6c7d8289e";

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    fn verdicts(compose: &str) -> [bool; 3] {
        compose_checks(compose, "01f72a4").map(|(passed, _)| passed)
    }

    #[test]
    fn the_first_line_of_a_field_counts() {
        let text = "# commit=no\nrepo=a/b\ncommit=abc\ncommit=def\n";
        assert_eq!(field(text, "commit"), "abc");
        assert_eq!(field(text, "repo"), "a/b");
        assert_eq!(field(text, "other"), "");
    }

    #[test]
    fn a_commit_that_is_not_a_full_sha_is_refused() {
        assert_eq!(refusal(COMMIT, "a/b"), None);
        let upper = COMMIT.to_uppercase();
        for bad in ["", "main", upper.as_str()] {
            assert!(refusal(bad, "a/b").unwrap().ends_with("lower-case sha"));
        }
        assert!(
            refusal("01f72a4", "a/b")
                .unwrap()
                .ends_with("40 characters")
        );
        assert_eq!(refusal(COMMIT, "").unwrap(), "no repo");
    }

    #[test]
    fn the_agent_folder_lives_in_the_crate_upstream() {
        assert_eq!(
            upstream_path("dev/coder/agent/a/b.md"),
            "crates/adam-coder/agent/a/b.md"
        );
        assert_eq!(
            upstream_path("dev/coder/coder-agent/mcp.json"),
            "dev/coder-agent/mcp.json"
        );
    }

    #[test]
    fn body_files_are_read_from_a_mapping() {
        let mapping = r#"{"bodyFileName" : "b.json", "x": 1, "bodyFileName":"a.json"}
            "bodyFileName": "b.json"
            "bodyFileName": 3"#;
        assert_eq!(body_file_names(mapping), set(&["a.json", "b.json"]));
    }

    #[test]
    fn a_difference_is_listed_as_diff_orders_it() {
        let lines = set_diff(&set(&["b", "d", "e"]), &set(&["a", "c", "e", "f"]));
        assert_eq!(
            lines,
            [
                "  missing here: b",
                "  missing here: d",
                "  not upstream: a",
                "  not upstream: c",
                "  not upstream: f",
            ]
        );
        let lines = set_diff(&set(&["a", "c", "e"]), &set(&["b", "c", "d"]));
        assert_eq!(
            lines,
            [
                "  missing here: a",
                "  not upstream: b",
                "  missing here: e",
                "  not upstream: d",
            ]
        );
    }

    #[test]
    fn the_pin_is_the_commit_with_a_digest_taken_by_alias() {
        let digest = "a".repeat(64);
        let good = format!(
            "x-adam-image: &adam-image {IMAGE}:sha-01f72a4@sha256:{digest} # why\n\
             # image: {IMAGE}:old\n    image: *adam-image\n  image: *adam-image\n"
        );
        assert_eq!(verdicts(&good), [true, true, true]);
        for broken in [
            good.replace("sha-01f72a4", "sha-0000000"),
            good.replace(&digest, &"a".repeat(63)),
            good.replace(&digest, &"a".repeat(65)),
        ] {
            assert_eq!(verdicts(&broken), [false, true, true], "{broken}");
        }
        let second = format!("{good}  image: {IMAGE}:sha-01f72a4\n");
        assert_eq!(verdicts(&second), [true, false, true]);
        let unused = good.replacen("image: *adam-image", "image: x", 1);
        assert_eq!(verdicts(&unused), [true, true, false]);
    }

    #[test]
    fn a_commit_that_cannot_be_used_ends_the_check_before_any_request() {
        let dir = crate::util::scratch("vendored-refused");
        fs::create_dir_all(dir.join("dev/coder")).unwrap();
        fs::write(dir.join(UPSTREAM), "repo=a/b\ncommit=main\n").unwrap();
        let source = Source {
            raw: "http://127.0.0.1:1".into(),
            api: "http://127.0.0.1:1".into(),
            token: None,
        };
        let err = check(&dir, &source).unwrap_err();
        assert!(matches!(err.downcast_ref::<Exit>(), Some(Exit(1))));
        fs::remove_dir_all(&dir).unwrap();
    }
}
