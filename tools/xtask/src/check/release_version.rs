//! The version files release-please moves (ADR 0106). release-please
//! (`release-please-config.json`) writes the version of `.release-please-manifest.json` and of
//! every file in its `extra-files`: the Tauri app's four (Cargo.toml by its
//! `# x-release-please-version` marker, Cargo.lock by a jsonpath, package.json and tauri.conf.json
//! by `$.version`) and the chart's Chart.yaml (`version` and `appVersion`, both marked). The check
//! fails when a file is not listed or a marker is missing, and prints every version it found.
//!
//! With a version argument, every one of them must also be that version: release.yml passes the
//! tag without its `v`, and the release pull request (whose manifest release-please has just
//! moved) passes the manifest's. Without one the versions may differ: the first release after a
//! marker was added is the one that makes them equal.
//!
//! `check release-version [X.Y.Z]`

use anyhow::{Result, bail};

use crate::util::root;

const MARKER: &str = "x-release-please-version";
const EXTRA_FILES: [&str; 5] = [
    "apps/tauri/src-tauri/Cargo.toml",
    "apps/tauri/src-tauri/Cargo.lock",
    "apps/tauri/package.json",
    "apps/tauri/src-tauri/tauri.conf.json",
    "deploy/chart/Chart.yaml",
];
const LOCK_PATH: &str = "$.package[?(@.name.value=='another-agentic-desktop')].version";

/// `X.Y.Z`, digits only.
pub fn is_semver(s: &str) -> bool {
    let parts: Vec<_> = s.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// The version in the first line that is `<prefix>X.Y.Z<suffix>` as a whole.
fn find_version(text: &str, prefix: &str, suffix: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let v = l.strip_prefix(prefix)?.strip_suffix(suffix)?;
        is_semver(v).then(|| v.to_string())
    })
}

/// The manifest's version of the package `.`: a line `"." : "X"` with any spaces around.
pub fn manifest_version(manifest: &str) -> Option<String> {
    manifest.lines().find_map(|l| {
        let rest = l.trim_start_matches(' ').strip_prefix("\".\"")?;
        let rest = rest.trim_start_matches(' ').strip_prefix(':')?;
        let rest = rest.trim_start_matches(' ').strip_prefix('"')?;
        Some(rest[..rest.find('"')?].to_string())
    })
}

/// The `version` that follows the line `name = "another-agentic-desktop"` in Cargo.lock.
fn lock_version(lock: &str) -> Option<String> {
    let mut lines = lock.lines();
    while let Some(l) = lines.next() {
        if l == "name = \"another-agentic-desktop\"" {
            let v = lines
                .next()?
                .strip_prefix("version = \"")?
                .strip_suffix('"')?;
            return is_semver(v).then(|| v.to_string());
        }
    }
    None
}

/// The files the check reads, as text. A missing file reads as empty, so it fails the way a file
/// with no marker does.
pub struct Files {
    pub config: String,
    pub manifest: String,
    pub cargo: String,
    pub lock: String,
    pub package: String,
    pub conf: String,
    pub chart: String,
}

/// The `FAIL` lines, and the versions found as `name=version` pairs in order.
#[derive(Default)]
struct Report {
    fails: Vec<String>,
    versions: Vec<(&'static str, String)>,
}

impl Report {
    fn found(&mut self, name: &'static str, v: Option<String>, missing: &str) {
        match v {
            Some(v) => self.versions.push((name, v)),
            None => {
                self.fails.push(missing.to_string());
                self.versions.push((name, String::new()));
            }
        }
    }
}

/// The `FAIL` lines, and the versions found as `name`, `version` pairs in order.
pub fn check(f: &Files) -> (Vec<String>, Vec<(&'static str, String)>) {
    let mut r = Report::default();

    let manifest = manifest_version(&f.manifest);
    r.found(
        "manifest",
        manifest,
        ".release-please-manifest.json has no version for the package '.'",
    );
    for file in EXTRA_FILES {
        if !f.config.contains(&format!("\"path\": \"{file}\"")) {
            r.fails.push(format!(
                "release-please-config.json does not list {file} in extra-files"
            ));
        }
    }

    // The Tauri app.
    r.found(
        "tauri.cargo",
        find_version(&f.cargo, "version = \"", &format!("\" # {MARKER}")),
        &format!("apps/tauri/src-tauri/Cargo.toml has no 'version = \"X.Y.Z\" # {MARKER}' line"),
    );
    // Cargo.lock records the app's own package; `--locked` refuses a stale version.
    r.found(
        "tauri.lock",
        lock_version(&f.lock),
        "apps/tauri/src-tauri/Cargo.lock has no package another-agentic-desktop with a version",
    );
    if !f.config.contains(LOCK_PATH) {
        r.fails.push(
            "release-please-config.json does not move the another-agentic-desktop version in Cargo.lock"
                .to_string(),
        );
    }
    r.found(
        "tauri.package",
        find_version(&f.package, "  \"version\": \"", "\","),
        "apps/tauri/package.json has no top-level \"version\"",
    );
    r.found(
        "tauri.conf",
        find_version(&f.conf, "  \"version\": \"", "\","),
        "apps/tauri/src-tauri/tauri.conf.json has no top-level \"version\"",
    );

    // The chart: `version` and `appVersion`, both marked, nothing else marked.
    let marked = f.chart.lines().filter(|l| l.contains(MARKER)).count();
    if marked != 2 {
        r.fails.push(format!(
            "deploy/chart/Chart.yaml has {marked} lines marked {MARKER}, want 2 (version, appVersion)"
        ));
    }
    r.found(
        "chart.version",
        find_version(&f.chart, "version: ", &format!(" # {MARKER}")),
        &format!("deploy/chart/Chart.yaml has no 'version: X.Y.Z # {MARKER}' line"),
    );
    r.found(
        "chart.appVersion",
        find_version(&f.chart, "appVersion: \"", &format!("\" # {MARKER}")),
        &format!("deploy/chart/Chart.yaml has no 'appVersion: \"X.Y.Z\" # {MARKER}' line"),
    );
    (r.fails, r.versions)
}

/// With a wanted version, every version found must be it.
pub fn against(want: &str, versions: &[(&'static str, String)]) -> Vec<String> {
    versions
        .iter()
        .filter(|(_, v)| v != want)
        .map(|(name, v)| format!("{name} is '{v}', not '{want}'"))
        .collect()
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_default()
}

pub fn run(want: Option<&str>) -> Result<()> {
    if let Some(w) = want
        && !is_semver(w)
    {
        eprintln!("usage: check release-version [X.Y.Z]: '{w}' is not a version");
        std::process::exit(2);
    }
    let files = Files {
        config: read("release-please-config.json"),
        manifest: read(".release-please-manifest.json"),
        cargo: read(EXTRA_FILES[0]),
        lock: read(EXTRA_FILES[1]),
        package: read(EXTRA_FILES[2]),
        conf: read(EXTRA_FILES[3]),
        chart: read(EXTRA_FILES[4]),
    };
    let (mut fails, versions) = check(&files);
    if let Some(w) = want {
        fails.extend(against(w, &versions));
    }
    for f in &fails {
        println!("FAIL {f}");
    }
    if !fails.is_empty() {
        bail!("release-version: {} problem(s)", fails.len());
    }
    let list = versions
        .iter()
        .map(|(n, v)| format!("{n}={v}"))
        .collect::<Vec<_>>()
        .join(" ");
    match want {
        Some(w) => println!("one version: {w} ({list})"),
        None => println!("every version file is listed and marked ({list})"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good() -> Files {
        Files {
            config: EXTRA_FILES
                .iter()
                .map(|f| format!("{{ \"path\": \"{f}\" }}\n"))
                .chain([format!("\"jsonpath\": \"{LOCK_PATH}\"")])
                .collect(),
            manifest: "{\n  \".\": \"0.9.0\"\n}\n".to_string(),
            cargo: "[package]\nversion = \"0.9.0\" # x-release-please-version\n".to_string(),
            lock: "[[package]]\nname = \"another-agentic-desktop\"\nversion = \"0.9.0\"\n"
                .to_string(),
            package: "{\n  \"name\": \"x\",\n  \"version\": \"0.9.0\",\n}\n".to_string(),
            conf: "{\n  \"version\": \"0.9.0\",\n}\n".to_string(),
            chart: "version: 0.9.0 # x-release-please-version\nappVersion: \"0.9.0\" # x-release-please-version\n"
                .to_string(),
        }
    }

    #[test]
    fn semver_is_three_numbers() {
        assert!(is_semver("0.9.12"));
        for s in ["", "1.2", "1.2.3.4", "1.2.x", "v1.2.3", "1..3"] {
            assert!(!is_semver(s), "{s}");
        }
    }

    #[test]
    fn a_complete_set_passes_and_reads_every_version() {
        let (fails, versions) = check(&good());
        assert!(fails.is_empty(), "{fails:?}");
        assert_eq!(versions.len(), 7);
        assert!(versions.iter().all(|(_, v)| v == "0.9.0"));
    }

    #[test]
    fn a_missing_marker_fails() {
        let mut f = good();
        f.cargo = "version = \"0.9.0\"\n".to_string();
        let (fails, _) = check(&f);
        assert_eq!(fails.len(), 1, "{fails:?}");
        assert!(fails[0].contains("Cargo.toml has no"));
    }

    #[test]
    fn a_file_missing_from_extra_files_fails() {
        let mut f = good();
        f.config = f.config.replace("deploy/chart/Chart.yaml", "elsewhere");
        let (fails, _) = check(&f);
        assert!(
            fails
                .iter()
                .any(|m| m.contains("does not list deploy/chart/Chart.yaml"))
        );
    }

    #[test]
    fn a_third_marked_line_in_the_chart_fails() {
        let mut f = good();
        f.chart.push_str("other: 1 # x-release-please-version\n");
        let (fails, _) = check(&f);
        assert!(fails[0].contains("3 lines marked"), "{fails:?}");
    }

    #[test]
    fn a_wanted_version_must_be_everywhere() {
        let mut f = good();
        f.chart = f.chart.replacen("0.9.0", "0.2.0", 1);
        let (fails, versions) = check(&f);
        assert!(fails.is_empty());
        assert!(
            against("0.9.0", &versions)
                .iter()
                .any(|m| m == "chart.version is '0.2.0', not '0.9.0'")
        );
        assert!(against("0.2.0", &versions).len() == 6);
    }

    #[test]
    fn the_manifest_is_read_with_any_spacing() {
        assert_eq!(manifest_version("{\".\":\"1.2.3\"}"), None);
        assert_eq!(
            manifest_version("  \".\"  :  \"1.2.3\",\n").as_deref(),
            Some("1.2.3")
        );
    }

    #[test]
    fn the_repository_files_pass() {
        let files = Files {
            config: read("release-please-config.json"),
            manifest: read(".release-please-manifest.json"),
            cargo: read(EXTRA_FILES[0]),
            lock: read(EXTRA_FILES[1]),
            package: read(EXTRA_FILES[2]),
            conf: read(EXTRA_FILES[3]),
            chart: read(EXTRA_FILES[4]),
        };
        let (fails, _) = check(&files);
        assert!(fails.is_empty(), "{fails:?}");
    }
}
