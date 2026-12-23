//! Which areas of this repository a commit range changes.
//!
//! `ci changes`, with `EVENT`, `BASE` and `HEAD` in the environment.
//!
//! Every workflow that does heavy work starts with one cheap job, `changes`, that runs this once.
//! Every expensive job after it is gated on the area it reads
//! (`if: needs.changes.outputs.<area> == 'true'`), and a final `gate` job makes the result safe to
//! require. The rules live here, in one place, because a rule that is wrong is the only real risk
//! of this design: a job that should have run and did not is a green that means nothing. So this
//! job fails OPEN: an event with no commit range, an empty or all-zero base, a base that is not a
//! commit in this clone, a failing `git diff`, or a change to the rules themselves (a workflow,
//! an action, this file, a lockfile, a toolchain pin) turns EVERY area on, with a `::warning::`
//! naming why. The default is "run it".
//!
//! Inputs (environment):
//! - `EVENT`: `github.event_name`. Only `pull_request` and `push` carry a range; anything else
//!   (workflow_dispatch, schedule) turns every area on, because there is nothing to compare.
//! - `BASE`: the range's left side: `github.event.pull_request.base.sha`, or
//!   `github.event.before` on a push (all zeros on a new branch or a force push, which fails open).
//! - `HEAD`: the range's right side: `github.event.pull_request.head.sha`, or `github.sha`.
//!
//! Outputs: one `<area>=true|false` line per area, appended to `$GITHUB_OUTPUT` when it is set
//! and printed either way, so the decision is in the job's log; the same table goes to
//! `$GITHUB_STEP_SUMMARY`.
//!
//! The diff is `git diff --name-only --no-renames "$BASE...$HEAD"`: three dots, so the comparison
//! starts at the MERGE BASE and a branch that is behind main is judged by what it changes, not by
//! what main gained since it forked; `--no-renames` so that a rename shows both of its paths (the
//! old one leaving an area matters as much as the new one entering it).
//!
//! The areas. A job is gated on the area that covers EVERY input its own `run:` commands read,
//! not on the workflow's `on.<event>.paths`, which are a superset. When an input cannot be
//! bounded, the job is left ungated and the workflow says so.
//!
//! | area | true for these paths | gates |
//! | --- | --- | --- |
//! | rust | `orchestrator/**`, the API documents it is tested against (`docs/api/config.md`, `docs/api/config/**`, `docs/api/config.schema.json`, `docs/api/examples/**`), the AG-UI schema, the web's UI catalog, and the image scan (`tools/xtask/src/ci/scan_image.rs`) | orchestrator.yml: store-floor, embed, pooler, image (pull requests) |
//! | web | `web/**`, the API contract and the documents the web is generated or tested from | nothing today |
//! | agui | `docs/api/examples/**`, `tools/agui-conformance/**`, `orchestrator/crates/agui-proto/schema/**` | docs.yml: agui-goldens |
//! | deploy | `deploy/**`, the files-host jobs (`tools/xtask/src/chart/files_host*`) | deploy.yml: scripts, files-host |
//! | keycloak | `deploy/keycloak/**` | deploy.yml: keycloak-import |
//! | dev | `dev/**` | compose.yml: scripts |
//! | compose | `compose.yaml`, `compose.live.yaml`, `.env.example` | nothing today |
//!
//! There is no `docs` area, and that is deliberate: a change to docs prose (`docs/**` outside
//! `docs/api/**`) turns nothing on. docs.yml's `check` job is ungated and runs on every pull
//! request whatever this says.
//!
//! The Rust jobs are gated on `rust` (ANY path under `orchestrator/`, plus the documents above)
//! and not on the crates each one names: a dependency closure is not a path prefix.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use anyhow::{Context, Result};

use crate::util::{Cmd, root};

/// The areas, in the order they are printed.
pub const AREAS: [&str; 7] = [
    "rust", "web", "agui", "deploy", "keycloak", "dev", "compose",
];
const RUST: usize = 0;
const WEB: usize = 1;
const AGUI: usize = 2;
const DEPLOY: usize = 3;
const KEYCLOAK: usize = 4;
const DEV: usize = 5;
const COMPOSE: usize = 6;

/// What one changed path turns on.
#[derive(Debug, PartialEq)]
enum Effect {
    /// The rules themselves changed: every area, with this reason.
    All(String),
    Areas(&'static [usize]),
    Nothing,
}

/// What a changed path turns on. The first rule that matches wins, so a narrow path comes before
/// the prefix it sits under.
fn classify(path: &str) -> Effect {
    let starts = |p: &str| path.starts_with(p);
    // The rules themselves, and the shared configuration of a build: the table above may be
    // stale, and the lockfile or the toolchain a job installs is what every area is compiled
    // with. Everything on.
    if starts(".github/workflows/")
        || starts(".github/actions/")
        || starts("tools/ci/")
        || path == "tools/xtask/src/ci/changes.rs"
    {
        return Effect::All(format!("a change to the rules themselves ({path})"));
    }
    if matches!(
        path,
        "orchestrator/Cargo.lock" | "orchestrator/Cargo.toml" | "orchestrator/rust-toolchain.toml"
    ) {
        return Effect::All(format!(
            "a change to the workspace's shared configuration ({path})"
        ));
    }
    if matches!(
        path,
        "web/package.json" | "web/pnpm-lock.yaml" | "web/pnpm-workspace.yaml"
    ) {
        return Effect::All(format!(
            "a change to the web's shared configuration ({path})"
        ));
    }
    // The API contract and the documents both sides are generated, compiled or tested from.
    // Never "docs": the orchestrator's contract and configuration tests read them, and the web's
    // client is generated from the contract.
    // The scan of the orchestrator's image (orchestrator.yml, `image`, gated on `rust`).
    if path == "tools/xtask/src/ci/scan_image.rs" {
        return Effect::Areas(&[RUST]);
    }
    // The files host's Caddyfile run in CI (deploy.yml, `files-host`, gated on `deploy`).
    if starts("tools/xtask/src/chart/files_host") {
        return Effect::Areas(&[DEPLOY]);
    }
    if starts("orchestrator/schema/") {
        return Effect::Areas(&[RUST, WEB]);
    }
    if starts("docs/api/examples/") {
        return Effect::Areas(&[AGUI, RUST, WEB]);
    }
    if matches!(path, "docs/api/config.md" | "docs/api/config.schema.json")
        || starts("docs/api/config/")
    {
        return Effect::Areas(&[RUST, WEB]);
    }
    if starts("orchestrator/crates/agui-proto/schema/") {
        return Effect::Areas(&[AGUI, RUST, WEB]);
    }
    // The web's UI catalog is compiled into the orchestrator (its prompt tests `include_str!` the
    // catalog, and its forms and e2e tests read it). Both areas.
    if starts("web/src/features/chat/lib/a2ui/catalog/") {
        return Effect::Areas(&[RUST, WEB]);
    }
    // Areas by prefix, after the paths above that are narrower than the prefix they sit under.
    if starts("orchestrator/") {
        return Effect::Areas(&[RUST]);
    }
    if starts("web/") {
        return Effect::Areas(&[WEB]);
    }
    if starts("tools/agui-conformance/") {
        return Effect::Areas(&[AGUI]);
    }
    if starts("deploy/keycloak/") {
        return Effect::Areas(&[DEPLOY, KEYCLOAK]);
    }
    if starts("deploy/") {
        return Effect::Areas(&[DEPLOY]);
    }
    if starts("dev/") {
        return Effect::Areas(&[DEV]);
    }
    if matches!(path, "compose.yaml" | "compose.live.yaml" | ".env.example") {
        return Effect::Areas(&[COMPOSE]);
    }
    Effect::Nothing
}

/// The decision: which areas are on, how many files the range holds, and why every area is on
/// when it is.
#[derive(Debug, PartialEq)]
pub struct Decision {
    pub on: [bool; 7],
    pub count: usize,
    pub all_reason: Option<String>,
}

fn is_zero(sha: &str) -> bool {
    sha.chars().all(|c| c == '0')
}

fn is_commit(dir: &Path, sha: &str) -> Result<bool> {
    let (code, _) = Cmd::new("git")
        .dir(dir)
        .args(["cat-file", "-e"])
        .arg(format!("{sha}^{{commit}}"))
        .probe()?;
    Ok(code == 0)
}

/// Why the range cannot be compared, when it cannot: the first reason is the one reported.
fn unreadable(dir: &Path, event: &str, base: &str, head: &str) -> Result<Option<String>> {
    if !matches!(event, "pull_request" | "push") {
        return Ok(Some(format!(
            "the event '{event}' carries no commit range (only pull_request and push do)"
        )));
    }
    if base.is_empty() || head.is_empty() {
        return Ok(Some(format!(
            "the range is empty (base='{base}', head='{head}')"
        )));
    }
    if is_zero(base) {
        return Ok(Some(format!(
            "the base '{base}' is all zeros (a new branch, or a force push)"
        )));
    }
    if !is_commit(dir, base)? {
        return Ok(Some(format!(
            "the base '{base}' is not a commit in this clone (a shallow fetch, or a range that starts elsewhere)"
        )));
    }
    if !is_commit(dir, head)? {
        return Ok(Some(format!(
            "the head '{head}' is not a commit in this clone"
        )));
    }
    Ok(None)
}

/// Reads the range in the repository at `dir` and decides. Never fails on the range itself: an
/// unreadable one turns every area on. An error here means `git` could not start.
pub fn decide(dir: &Path, event: &str, base: &str, head: &str) -> Result<Decision> {
    let mut all_reason = unreadable(dir, event, base, head)?;
    let mut on = [false; 7];
    let mut count = 0;
    if all_reason.is_none() {
        let (code, out, err) = Cmd::new("git")
            .dir(dir)
            .args(["diff", "--name-only", "--no-renames"])
            .arg(format!("{base}...{head}"))
            .capture()?;
        if code == 0 {
            count = out.matches('\n').count();
            for path in out.lines().filter(|p| !p.is_empty()) {
                match classify(path) {
                    Effect::All(why) => {
                        all_reason.get_or_insert(why);
                    }
                    Effect::Areas(areas) => areas.iter().for_each(|&a| on[a] = true),
                    Effect::Nothing => {}
                }
            }
        } else {
            let err = err.replace('\n', " ");
            all_reason = Some(format!("git diff {base}...{head} failed: {err}"));
        }
    }
    if all_reason.is_some() {
        on = [true; 7];
    }
    Ok(Decision {
        on,
        count,
        all_reason,
    })
}

fn value(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

/// The `<area>=true|false` lines, one per area.
pub fn output_lines(d: &Decision) -> String {
    AREAS
        .iter()
        .zip(d.on)
        .map(|(area, on)| format!("{area}={}\n", value(on)))
        .collect()
}

/// The table for `$GITHUB_STEP_SUMMARY`.
pub fn summary(d: &Decision, base: &str, head: &str) -> String {
    let none = |s: &str| {
        if s.is_empty() {
            "<none>".to_string()
        } else {
            s.to_string()
        }
    };
    let mut s = String::from("### Which areas changed\n\n| area | on |\n| --- | --- |\n");
    for (area, on) in AREAS.iter().zip(d.on) {
        let _ = writeln!(s, "| `{area}` | {} |", value(on));
    }
    s.push('\n');
    match &d.all_reason {
        Some(why) => {
            let _ = writeln!(s, "Every area is on: {why}.");
        }
        None => {
            let _ = writeln!(
                s,
                "{} file(s) in `{}`...`{}`, from the merge base.",
                d.count,
                none(base),
                none(head)
            );
        }
    }
    s
}

fn append(path: &str, text: &str) -> Result<()> {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("open {path}"))?;
    f.write_all(text.as_bytes())
        .with_context(|| format!("write {path}"))
}

pub fn run() -> Result<()> {
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let (event, base, head) = (var("EVENT"), var("BASE"), var("HEAD"));
    let d = decide(&root(), &event, &base, &head)?;
    if let Some(why) = &d.all_reason {
        // A warning, not a failure: a range this job cannot read is not the pull request's fault,
        // and refusing to run the jobs it could not judge is the safe side of the trade.
        println!("::warning::every area is on: {why}");
    }
    let shown = |s: &str| {
        if s.is_empty() {
            "<none>".to_string()
        } else {
            s.to_string()
        }
    };
    println!(
        "changes: {} file(s) in {}...{} (from the merge base)",
        d.count,
        shown(&base),
        shown(&head)
    );
    let lines = output_lines(&d);
    print!("{lines}");
    let output = var("GITHUB_OUTPUT");
    if !output.is_empty() {
        append(&output, &lines)?;
    }
    let step_summary = var("GITHUB_STEP_SUMMARY");
    if !step_summary.is_empty() {
        append(&step_summary, &summary(&d, &base, &head))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::scratch;
    use std::path::PathBuf;
    use std::process::Command;

    /// A throwaway repository on `main` with one root commit.
    struct Repo(PathBuf);

    impl Repo {
        fn new(name: &str) -> Self {
            let dir = scratch(&format!("changes-{name}"));
            let repo = Self(dir);
            repo.git(&["init", "-q", "-b", "main"]);
            repo.git(&["config", "user.email", "ci@example.test"]);
            repo.git(&["config", "user.name", "CI"]);
            repo.git(&["config", "commit.gpgsign", "false"]);
            repo.git(&["commit", "-q", "--allow-empty", "-m", "the root"]);
            repo
        }

        fn git(&self, args: &[&str]) -> String {
            let out = Command::new("git")
                .args(args)
                .current_dir(&self.0)
                .output()
                .expect("start git");
            assert!(
                out.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }

        fn head(&self) -> String {
            self.git(&["rev-parse", "HEAD"])
        }

        /// Writes a file, commits it, returns the commit.
        fn commit_file(&self, path: &str, content: &str) -> String {
            let file = self.0.join(path);
            std::fs::create_dir_all(file.parent().expect("a parent")).expect("mkdir");
            std::fs::write(&file, format!("{content}\n")).expect("write");
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", &format!("change {path}")]);
            self.head()
        }

        fn decide(&self, event: &str, base: &str, head: &str) -> Decision {
            decide(&self.0, event, base, head).expect("git starts")
        }

        /// One change on top of the root commit, judged as a pull request.
        fn one_change(name: &str, path: &str, content: &str) -> Decision {
            let repo = Self::new(name);
            let base = repo.head();
            let head = repo.commit_file(path, content);
            repo.decide("pull_request", &base, &head)
        }
    }

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn only(d: &Decision, on: &[&str]) {
        for (area, got) in AREAS.iter().zip(d.on) {
            assert_eq!(got, on.contains(area), "{area} in {d:?}");
        }
        assert_eq!(d.all_reason, None, "no warning when the range is readable");
    }

    fn everything(d: &Decision) {
        assert_eq!(d.on, [true; 7], "{d:?}");
        assert!(d.all_reason.is_some(), "a warning names why");
    }

    #[test]
    fn docs_only_runs_nothing() {
        let d = Repo::one_change("docs-only", "docs/vision.md", "prose");
        only(&d, &[]);
        assert_eq!(d.count, 1);
        assert_eq!(output_lines(&d).lines().count(), 7);
        assert!(output_lines(&d).contains("rust=false\n"));
    }

    #[test]
    fn rust_only() {
        let d = Repo::one_change("rust-only", "orchestrator/crates/core/src/lib.rs", "// a");
        only(&d, &["rust"]);
    }

    #[test]
    fn the_image_scan_is_rust() {
        let d = Repo::one_change("scan", "tools/xtask/src/ci/scan_image.rs", "// a");
        only(&d, &["rust"]);
    }

    #[test]
    fn web_only() {
        let d = Repo::one_change("web-only", "web/src/app.tsx", "// a component");
        only(&d, &["web"]);
    }

    #[test]
    fn the_schemas_are_never_docs() {
        let d = Repo::one_change("schema-only", "orchestrator/schema/chat.cstack", "rpc");
        only(&d, &["rust", "web"]);
    }

    #[test]
    fn goldens_are_agui_rust_and_web() {
        let d = Repo::one_change("goldens", "docs/api/examples/agui/run.agui.json", "{}");
        only(&d, &["agui", "rust", "web"]);
    }

    #[test]
    fn the_config_documents_are_rust_and_web() {
        let d = Repo::one_change("config-schema", "docs/api/config.schema.json", "{}");
        only(&d, &["rust", "web"]);
        let d = Repo::one_change("config-md", "docs/api/config.md", "text");
        only(&d, &["rust", "web"]);
        let d = Repo::one_change("config-part", "docs/api/config/rules.md", "text");
        only(&d, &["rust", "web"]);
    }

    #[test]
    fn the_agui_schema_is_agui_rust_and_web() {
        let d = Repo::one_change(
            "agui-schema",
            "orchestrator/crates/agui-proto/schema/ag-ui-1.0.schema.json",
            "{}",
        );
        only(&d, &["agui", "rust", "web"]);
    }

    #[test]
    fn the_web_catalog_is_compiled_into_the_orchestrator() {
        let d = Repo::one_change(
            "catalog",
            "web/src/features/chat/lib/a2ui/catalog/catalog.json",
            "{}",
        );
        only(&d, &["rust", "web"]);
    }

    #[test]
    fn deploy_only() {
        let d = Repo::one_change("deploy-only", "deploy/chart/values.yaml", "host: x");
        only(&d, &["deploy"]);
    }

    #[test]
    fn the_files_host_job_is_deploy() {
        for (name, path) in [
            ("files-host-mod", "tools/xtask/src/chart/files_host.rs"),
            ("files-host-ci", "tools/xtask/src/chart/files_host/ci.rs"),
        ] {
            let d = Repo::one_change(name, path, "// changed");
            only(&d, &["deploy"]);
        }
    }

    #[test]
    fn keycloak_is_inside_deploy() {
        let d = Repo::one_change("keycloak-only", "deploy/keycloak/realm.json", "{}");
        only(&d, &["deploy", "keycloak"]);
    }

    #[test]
    fn dev_only() {
        let d = Repo::one_change("dev-only", "dev/README.md", "the stack");
        only(&d, &["dev"]);
        let d = Repo::one_change("dev-config", "dev/orchestrator.yaml", "server: {}");
        only(&d, &["dev"]);
    }

    #[test]
    fn compose_only() {
        let d = Repo::one_change("compose-only", "compose.yaml", "services: {}");
        only(&d, &["compose"]);
    }

    #[test]
    fn a_tools_change_outside_the_rules_runs_nothing() {
        let d = Repo::one_change("tools-only", "tools/xtask/src/check.rs", "// a check");
        only(&d, &[]);
    }

    #[test]
    fn a_change_to_the_rules_turns_everything_on() {
        for (name, path) in [
            ("workflow", ".github/workflows/orchestrator.yml"),
            ("action", ".github/actions/xtask/action.yml"),
            ("rules", "tools/xtask/src/ci/changes.rs"),
            ("rust-lock", "orchestrator/Cargo.lock"),
            ("rust-toolchain", "orchestrator/rust-toolchain.toml"),
            ("web-lock", "web/pnpm-lock.yaml"),
            ("web-package", "web/package.json"),
        ] {
            everything(&Repo::one_change(name, path, "x"));
        }
    }

    #[test]
    fn the_reason_names_the_path() {
        let d = Repo::one_change("reason", ".github/workflows/web.yml", "x");
        let why = d.all_reason.expect("a reason");
        assert!(why.contains(".github/workflows/web.yml"), "{why}");
        assert!(why.contains("rules themselves"), "{why}");
    }

    #[test]
    fn an_unresolvable_base_fails_open() {
        let repo = Repo::new("unresolvable");
        let head = repo.commit_file("docs/vision.md", "prose");
        let d = repo.decide(
            "pull_request",
            "0123456789abcdef0123456789abcdef01234567",
            &head,
        );
        everything(&d);
        assert!(
            d.all_reason
                .expect("why")
                .contains("not a commit in this clone")
        );
    }

    #[test]
    fn an_unresolvable_head_fails_open() {
        let repo = Repo::new("bad-head");
        let base = repo.head();
        let d = repo.decide(
            "pull_request",
            &base,
            "0123456789abcdef0123456789abcdef01234567",
        );
        everything(&d);
    }

    #[test]
    fn an_all_zero_base_fails_open() {
        let repo = Repo::new("zero");
        let head = repo.commit_file("docs/vision.md", "prose");
        let d = repo.decide("push", &"0".repeat(40), &head);
        everything(&d);
        assert!(d.all_reason.expect("why").contains("all zeros"));
    }

    #[test]
    fn an_empty_base_fails_open() {
        let repo = Repo::new("empty");
        let head = repo.commit_file("docs/vision.md", "prose");
        let d = repo.decide("pull_request", "", &head);
        everything(&d);
        assert!(d.all_reason.expect("why").contains("the range is empty"));
    }

    #[test]
    fn an_event_without_a_range_fails_open() {
        let repo = Repo::new("dispatch");
        let base = repo.head();
        let head = repo.commit_file("docs/vision.md", "prose");
        let d = repo.decide("workflow_dispatch", &base, &head);
        everything(&d);
        assert!(d.all_reason.expect("why").contains("workflow_dispatch"));
    }

    #[test]
    fn a_branch_behind_main_is_judged_by_what_it_changes() {
        let repo = Repo::new("behind");
        let root_commit = repo.head();
        let base = repo.commit_file("orchestrator/schema/chat.cstack", "rpc");
        repo.git(&["checkout", "-q", "-b", "topic", &root_commit]);
        let head = repo.commit_file("web/src/app.tsx", "// a component");
        only(&repo.decide("pull_request", &base, &head), &["web"]);
    }

    #[test]
    fn both_sides_of_a_rename_count() {
        let repo = Repo::new("rename");
        let base = repo.commit_file("orchestrator/notes.md", "a note");
        std::fs::create_dir_all(repo.0.join("web")).expect("mkdir");
        repo.git(&["mv", "orchestrator/notes.md", "web/notes.md"]);
        repo.git(&["commit", "-q", "-m", "move the note"]);
        let head = repo.head();
        let d = repo.decide("pull_request", &base, &head);
        only(&d, &["rust", "web"]);
        assert_eq!(d.count, 2);
    }

    #[test]
    fn the_output_lines_list_every_area_in_order() {
        let mut on = [false; 7];
        on[DEPLOY] = true;
        let d = Decision {
            on,
            count: 3,
            all_reason: None,
        };
        assert_eq!(
            output_lines(&d),
            "rust=false\nweb=false\nagui=false\ndeploy=true\nkeycloak=false\ndev=false\ncompose=false\n"
        );
    }

    #[test]
    fn the_summary_says_why_or_how_many() {
        let d = Decision {
            on: [true; 7],
            count: 0,
            all_reason: Some("a reason".into()),
        };
        let s = summary(&d, "", "");
        assert!(s.starts_with(
            "### Which areas changed\n\n| area | on |\n| --- | --- |\n| `rust` | true |\n"
        ));
        assert!(s.ends_with("\nEvery area is on: a reason.\n"));
        let d = Decision {
            on: [false; 7],
            count: 2,
            all_reason: None,
        };
        assert!(
            summary(&d, "aaa", "bbb")
                .ends_with("2 file(s) in `aaa`...`bbb`, from the merge base.\n")
        );
    }
}
