//! Pin the orchestrator's and the web's images, by version AND digest, in the values file of a
//! COPY of the chart that a release packages (ADR 0106, .github/workflows/release.yml), and show
//! the change.
//!
//! `chart release-pin <values.yaml> <X.Y.Z> <orchestrator sha256:...> <web sha256:...>`
//!
//! It sets `orchestrator.image.tag` and `web.image.tag` to X.Y.Z and writes
//! `orchestrator.image.digest` and `web.image.digest` on the line after each (replacing a digest
//! that is there); every other line is kept byte for byte. It REFUSES a file that git tracks: in
//! git those tags are `sha-<7>` and are written by `chart bump-tag` only (on main, after every
//! green image build). A release version lives only in the packaged chart, so no commit on main
//! ever names one. It reads the file like `bump-tag` does (`<component>:` at the left margin, then
//! `  image:`, then `    tag:`) and, like it, touches nothing in a comment and no `tag:` of
//! another block. The change is shown as the lines taken out (`<`) and put in (`>`). Exit 2 for
//! input it refuses, 1 when a tag is not found exactly once.

use std::path::Path;

use anyhow::{Context, Result, bail};

use super::{is_second_level, is_top_level, join_lines, split_lines};
use crate::check::release_version::is_semver;
use crate::util::{Cmd, refuse};

/// `sha256:` and 64 lower-case hex digits.
pub fn is_digest(d: &str) -> bool {
    d.strip_prefix("sha256:")
        .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// The pinned text, and the lines taken out and put in.
#[derive(Debug)]
pub struct Pinned {
    pub text: String,
    pub removed: Vec<String>,
    pub added: Vec<String>,
}

/// Pins both images. An error names how many times each tag was found when it is not once each.
pub fn pin_text(text: &str, version: &str, orch: &str, web: &str) -> Result<Pinned> {
    let (mut top, mut in_i) = (String::new(), false);
    let (mut n_orch, mut n_web) = (0usize, 0usize);
    let (mut out, mut removed, mut added) = (Vec::new(), Vec::new(), Vec::new());
    for line in split_lines(text) {
        if is_top_level(line) {
            top = line.split(':').next().unwrap_or("").to_string();
            in_i = false;
            out.push(line.to_string());
            continue;
        }
        let ours = top == "orchestrator" || top == "web";
        if ours && is_second_level(line) {
            in_i = line.starts_with("  image:");
        }
        if ours && in_i && line.starts_with("    digest:") {
            removed.push(line.to_string());
            continue;
        }
        if ours && in_i && line.starts_with("    tag:") {
            let digest = if top == "orchestrator" {
                n_orch += 1;
                orch
            } else {
                n_web += 1;
                web
            };
            let tag_line = format!("    tag: \"{version}\"");
            let digest_line = format!("    digest: \"{digest}\"");
            removed.push(line.to_string());
            added.push(tag_line.clone());
            added.push(digest_line.clone());
            out.push(tag_line);
            out.push(digest_line);
            continue;
        }
        out.push(line.to_string());
    }
    if n_orch != 1 || n_web != 1 {
        eprintln!(
            "found orchestrator.image.tag {n_orch} and web.image.tag {n_web} times; want each once"
        );
        bail!("not pinned");
    }
    Ok(Pinned {
        text: join_lines(&out),
        removed,
        added,
    })
}

pub fn run(file: &Path, version: &str, orch: &str, web: &str) -> Result<()> {
    if !is_semver(version) {
        refuse!("refusing version '{version}': expected X.Y.Z (the release tag without its v)");
    }
    for d in [orch, web] {
        if !is_digest(d) {
            refuse!("refusing digest '{d}': expected sha256: and 64 hex digits");
        }
    }
    if !file.is_file() {
        refuse!("no such file: {}", file.display());
    }
    // In git the tags are `chart bump-tag`'s alone: a file `git ls-files` lists is tracked.
    let abs = file
        .canonicalize()
        .with_context(|| format!("resolve {}", file.display()))?;
    let name = abs.file_name().context("a file name")?;
    let dir = abs.parent().context("a directory")?;
    let (_, listed) = Cmd::new("git")
        .arg("-C")
        .arg(dir)
        .args(["ls-files", "--"])
        .arg(name)
        .probe()?;
    if !listed.trim().is_empty() {
        refuse!(
            "refusing {}: git tracks it, and in git the image tags are sha-<7>, written by `cargo xtask chart bump-tag` only; pin a copy (ADR 0106)",
            file.display()
        );
    }

    let text = std::fs::read_to_string(file).with_context(|| format!("read {}", file.display()))?;
    let pinned = match pin_text(&text, version, orch, web) {
        Ok(p) => p,
        Err(_) => bail!("not pinned: {} is left as it was", file.display()),
    };
    for l in &pinned.removed {
        println!("< {l}");
    }
    for l in &pinned.added {
        println!("> {l}");
    }
    std::fs::write(file, &pinned.text).with_context(|| format!("write {}", file.display()))?;
    println!("pinned: orchestrator.image and web.image to {version}, by digest");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::{Refused, root, scratch};

    const OD: &str = "sha256:1111111111111111111111111111111111111111111111111111111111111111";
    const WD: &str = "sha256:2222222222222222222222222222222222222222222222222222222222222222";

    const VALUES: &str = "\
# A comment mentioning orchestrator: and tag: must not confuse the edit.
host: \"\"
orchestrator:
  image:
    repository: ghcr.io/vymalo/another-agentic-system/orchestrator
    tag: sha-1111111 # bumped by CI
    pullPolicy: IfNotPresent
  artifacts:
    image:
      tag: keep-me-nested
  surfaces: [agui]
web:
  image:
    repository: ghcr.io/vymalo/another-agentic-system/web
    tag: sha-2222222
    digest: sha256:0000000000000000000000000000000000000000000000000000000000000000
  replicas: 1
webSearch:
  image:
    repository: ghcr.io/vymalo/another-agentic-system/searxng-mcp
    tag: sha-4444444
chat:
  image:
    tag: keep-me
    digest: sha256:0
tag: top-level-keep-me
";

    fn want() -> String {
        format!(
            "\
# A comment mentioning orchestrator: and tag: must not confuse the edit.
host: \"\"
orchestrator:
  image:
    repository: ghcr.io/vymalo/another-agentic-system/orchestrator
    tag: \"1.2.3\"
    digest: \"{OD}\"
    pullPolicy: IfNotPresent
  artifacts:
    image:
      tag: keep-me-nested
  surfaces: [agui]
web:
  image:
    repository: ghcr.io/vymalo/another-agentic-system/web
    tag: \"1.2.3\"
    digest: \"{WD}\"
  replicas: 1
webSearch:
  image:
    repository: ghcr.io/vymalo/another-agentic-system/searxng-mcp
    tag: sha-4444444
chat:
  image:
    tag: keep-me
    digest: sha256:0
tag: top-level-keep-me
"
        )
    }

    /// A copy of `text` in a scratch directory that git does not track, run as the command does.
    fn pin_file(name: &str, text: &str, args: [&str; 3]) -> (Result<()>, String, String) {
        let file = scratch(name).join("values.yaml");
        std::fs::write(&file, text).unwrap();
        let r = run(&file, args[0], args[1], args[2]);
        (
            r,
            std::fs::read_to_string(&file).unwrap(),
            file.display().to_string(),
        )
    }

    fn code_of(e: &anyhow::Error) -> i32 {
        if e.downcast_ref::<Refused>().is_some() {
            2
        } else {
            1
        }
    }

    #[test]
    fn it_pins_the_two_tags_and_digests_and_nothing_else() {
        let (r, after, _) = pin_file("pin", VALUES, ["1.2.3", OD, WD]);
        r.unwrap();
        assert_eq!(after, want());
    }

    #[test]
    fn it_shows_the_lines_out_and_in() {
        let p = pin_text(VALUES, "1.2.3", OD, WD).unwrap();
        assert_eq!(
            p.removed.len(),
            3,
            "two tags and the old digest: {:?}",
            p.removed
        );
        assert_eq!(p.added.len(), 4, "a tag and a digest each: {:?}", p.added);
    }

    #[test]
    fn a_second_run_changes_nothing() {
        let once = pin_text(VALUES, "1.2.3", OD, WD).unwrap().text;
        let twice = pin_text(&once, "1.2.3", OD, WD).unwrap().text;
        assert_eq!(once, twice);
    }

    #[test]
    fn it_refuses_what_it_does_not_understand_and_leaves_the_file() {
        let cases: [(&str, [&str; 3]); 5] = [
            ("a version with a v", ["v1.2.3", OD, WD]),
            ("a moving X.Y", ["1.2", OD, WD]),
            ("a short digest", ["1.2.3", "sha256:abc", WD]),
            (
                "a digest without sha256:",
                ["1.2.3", OD, &WD["sha256:".len()..]],
            ),
            (
                "an upper-case digest",
                ["1.2.3", OD, &WD.replace("sha256:2", "sha256:A")],
            ),
        ];
        for (what, args) in cases {
            let (r, after, _) = pin_file("refuse", VALUES, args);
            let e = r.unwrap_err();
            assert_eq!(code_of(&e), 2, "{what}: {e:#}");
            assert_eq!(after, VALUES, "{what}");
        }
    }

    #[test]
    fn a_missing_file_is_refused() {
        let file = scratch("missing").join("nope.yaml");
        assert_eq!(code_of(&run(&file, "1.2.3", OD, WD).unwrap_err()), 2);
    }

    #[test]
    fn a_file_without_both_image_blocks_is_an_error_and_is_left() {
        let noweb = VALUES
            .replace("\nweb:\n", "\nwebb:\n")
            .replace("  image:\n", "  img:\n");
        let (r, after, file) = pin_file("noweb", &noweb, ["1.2.3", OD, WD]);
        let e = r.unwrap_err();
        assert_eq!(code_of(&e), 1);
        assert_eq!(
            e.to_string(),
            format!("not pinned: {file} is left as it was")
        );
        assert_eq!(after, noweb);
    }

    #[test]
    fn a_tag_found_twice_is_an_error() {
        let twice = VALUES.replace("  replicas: 1\n", "  replicas: 1\n  image:\n    tag: x\n");
        assert!(pin_text(&twice, "1.2.3", OD, WD).is_err());
    }

    #[test]
    fn the_values_file_git_tracks_is_refused_and_untouched() {
        let file = root().join("deploy/chart/values.yaml");
        let before = std::fs::read(&file).unwrap();
        let e = run(&file, "1.2.3", OD, WD).unwrap_err();
        assert_eq!(code_of(&e), 2);
        assert!(e.to_string().contains("git tracks it"), "{e}");
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_dir(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), &target).unwrap();
            }
        }
    }

    /// A copy of the chart, pinned, renders both images by version and digest and no `sha-<7>`
    /// for them; the chart in git does not change. Needs helm 4.3.2 (CI's version): `--ignored`,
    /// run by deploy.yml's chart job.
    #[test]
    #[ignore = "needs helm 4.3.2: deploy.yml runs it with --ignored"]
    fn the_pinned_copy_renders_by_version_and_digest() {
        let chart = root().join("deploy/chart");
        let work = scratch("render");
        let copy = work.join("chart");
        copy_dir(&chart, &copy);
        std::fs::remove_dir_all(copy.join("tests")).unwrap();
        run(&copy.join("values.yaml"), "1.2.3", OD, WD).unwrap();

        // The render needs a host and an issuer: the netcup example, and the test-only app-link
        // identities deploy.yml layers.
        let (code, out, err) = Cmd::new("helm")
            .args(["template", "another-agentic-system"])
            .arg(&copy)
            .args(["--namespace", "another-agentic-system", "-f"])
            .arg(chart.join("examples/netcup.values.yaml"))
            .arg("-f")
            .arg(chart.join("tests/mobile-app-links.values.yaml"))
            .capture()
            .unwrap();
        assert_eq!(code, 0, "the pinned copy does not render: {err}");
        let has = |line: String| out.lines().any(|l| l == line);
        assert!(has(format!(
            "          image: \"ghcr.io/vymalo/another-agentic-system/orchestrator:1.2.3@{OD}\""
        )));
        assert!(has(format!(
            "          image: \"ghcr.io/vymalo/another-agentic-system/web:1.2.3@{WD}\""
        )));
        for image in ["orchestrator", "web"] {
            let stale = format!("another-agentic-system/{image}:sha-");
            assert!(!out.contains(&stale), "a sha-<7> tag is left for {image}");
        }
        let (code, _, _) = Cmd::new("git")
            .args(["diff", "--quiet", "--", "deploy/chart/values.yaml"])
            .capture()
            .unwrap();
        assert_eq!(code, 0, "the chart's values.yaml changed");
    }
}
