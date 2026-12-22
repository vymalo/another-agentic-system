//! Rules the workflow files keep: a workflow runs when a file it depends on changes, and the xtask
//! action selects the toolchain it installs.

use super::release_source::event_paths;
use crate::util::root;

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Whether an entry of `paths` names `file`: the file itself, or a `dir/**` above it.
fn covers(paths: &[String], file: &str) -> bool {
    paths.iter().any(|p| {
        p == file
            || p.strip_suffix("**")
                .is_some_and(|dir| dir.ends_with('/') && file.starts_with(dir))
    })
}

/// The workflows of `names` whose `on.<event>.paths` miss one of `files`.
fn missing(names: &[String], events: &[&str], files: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for name in names {
        let text = read(name);
        for event in events {
            let paths = event_paths(&text, event).unwrap_or_else(|e| panic!("{name}: {e}"));
            for file in files {
                assert!(root().join(file).is_file(), "{file} is gone");
                if !covers(&paths, file) {
                    out.push(format!("{name} on.{event}.paths misses {file}"));
                }
            }
        }
    }
    out
}

#[test]
fn a_workflow_that_scans_an_image_runs_when_the_scan_changes() {
    let mut scanning = Vec::new();
    for entry in std::fs::read_dir(root().join(".github/workflows")).expect("the workflows") {
        let file = entry.expect("an entry").file_name();
        let name = format!(".github/workflows/{}", file.to_string_lossy());
        if read(&name).contains("cargo xtask ci scan-image") {
            scanning.push(name);
        }
    }
    scanning.sort();
    assert!(!scanning.is_empty(), "no workflow scans an image");
    let gaps = missing(
        &scanning,
        &["pull_request", "push"],
        &["tools/xtask/src/ci/scan_image.rs"],
    );
    assert!(gaps.is_empty(), "{gaps:#?}");
}

#[test]
fn the_injector_bridge_runs_when_what_renders_it_changes() {
    let gaps = missing(
        &[".github/workflows/injector-bridge.yml".to_string()],
        &["pull_request"],
        &[
            "deploy/chart/templates/injector.yaml",
            "deploy/chart/templates/_helpers.tpl",
            "deploy/chart/templates/_validate.tpl",
            "deploy/chart/tests/golden/injector-bridge.yaml",
        ],
    );
    assert!(gaps.is_empty(), "{gaps:#?}");
}

/// Installing a toolchain does not select it: at the repository root there is no
/// `rust-toolchain.toml`, so `cargo` would be the runner's default.
#[test]
fn the_xtask_action_selects_the_toolchain_it_installs() {
    let action = read(".github/actions/xtask/action.yml");
    assert!(
        action
            .lines()
            .any(|l| l.trim() == r#"rustup default "$channel""#),
        "the action installs the pinned toolchain but never selects it"
    );
}
