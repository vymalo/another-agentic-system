//! Set `<component>.image.tag` in a values file to a new tag and show the change.
//!
//! `chart bump-tag <values.yaml> <component> <tag>`; component: orchestrator | web | webSearch
//!
//! Prints `unchanged` (and leaves the file alone) when the tag is already current, so a re-run is
//! a no-op and the workflow never commits twice. Only the `tag:` key inside `<component>:` /
//! `image:` is touched; every other line is preserved byte for byte. Used by the real bump jobs
//! (orchestrator.yml, web.yml, searxng-mcp.yml, deploy.yml) and by their dry runs on pull
//! requests, so the dry run proves the logic that will run on main. Exit 2 for a component or a
//! tag it refuses, 1 when the file has no such tag.

use std::path::Path;

use anyhow::{Context, Result, bail};

use super::{is_second_level, is_top_level, join_lines, split_lines};
use crate::util::refuse;

const COMPONENTS: [&str; 3] = ["orchestrator", "web", "webSearch"];

/// `sha-` and seven lower-case hex digits.
pub fn is_sha_tag(tag: &str) -> bool {
    tag.strip_prefix("sha-")
        .is_some_and(|h| h.len() == 7 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// The line of the first `    tag:` inside `<component>:` / `  image:`.
fn find_tag(lines: &[&str], component: &str) -> Option<usize> {
    let header = format!("{component}:");
    let (mut in_c, mut in_i) = (false, false);
    for (n, line) in lines.iter().enumerate() {
        if *line == header {
            in_c = true;
            in_i = false;
            continue;
        }
        if in_c && is_top_level(line) {
            in_c = false;
            in_i = false;
        }
        if in_c && is_second_level(line) {
            in_i = line.starts_with("  image:");
        }
        if in_c && in_i && line.starts_with("    tag:") {
            return Some(n);
        }
    }
    None
}

/// The value of a `    tag: value # comment` line: without the comment, the spaces and the quotes.
fn tag_value(line: &str) -> String {
    let v = line
        .strip_prefix("    tag:")
        .unwrap_or(line)
        .trim_start_matches(' ');
    let v = v.split('#').next().unwrap_or("").trim_end_matches(' ');
    v.replace('"', "")
}

/// What a bump does to a file's text.
#[derive(Debug, PartialEq)]
pub enum Bump {
    Unchanged,
    Changed { current: String, text: String },
}

pub fn bump_text(text: &str, component: &str, tag: &str) -> Result<Bump> {
    let lines = split_lines(text);
    let at = find_tag(&lines, component);
    let current = at.map(|n| tag_value(lines[n])).unwrap_or_default();
    let Some(at) = at.filter(|_| !current.is_empty()) else {
        bail!("no {component}.image.tag found");
    };
    if current == tag {
        return Ok(Bump::Unchanged);
    }
    let out: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(n, l)| {
            if n == at {
                format!("    tag: {tag}")
            } else {
                l.to_string()
            }
        })
        .collect();
    Ok(Bump::Changed {
        current,
        text: join_lines(&out),
    })
}

pub fn run(file: &Path, component: &str, tag: &str) -> Result<()> {
    if !COMPONENTS.contains(&component) {
        refuse!("refusing component '{component}': expected orchestrator, web or webSearch");
    }
    if !is_sha_tag(tag) {
        refuse!("refusing tag '{tag}': expected sha-<7 hex digits>");
    }
    let text = std::fs::read_to_string(file).with_context(|| format!("read {}", file.display()))?;
    match bump_text(&text, component, tag).with_context(|| format!("in {}", file.display()))? {
        Bump::Unchanged => {
            println!("unchanged: {component}.image.tag is already {tag}");
        }
        Bump::Changed { current, text } => {
            std::fs::write(file, text).with_context(|| format!("write {}", file.display()))?;
            println!("changed: {component}.image.tag {current} -> {tag}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::{Refused, root, scratch};

    const VALUES: &str = "\
# A comment mentioning orchestrator: and tag: must not confuse the edit.
host: \"\"
orchestrator:
  image:
    repository: ghcr.io/vymalo/another-agentic-system/orchestrator
    tag: sha-1111111 # bumped by CI
    pullPolicy: IfNotPresent
  surfaces: [agui]
web:
  image:
    repository: ghcr.io/vymalo/another-agentic-system/web
    tag: sha-2222222
  replicas: 1
webSearch:
  image:
    repository: ghcr.io/vymalo/another-agentic-system/searxng-mcp
    tag: sha-4444444
chat:
  image:
    tag: keep-me
    digest: sha256:0
  tag: also-keep-me
tag: top-level-keep-me
";

    /// Writes `text` to a file in a scratch directory and bumps it as the command does.
    fn bump_file(name: &str, text: &str, component: &str, tag: &str) -> (Result<()>, String) {
        let file = scratch(name).join("values.yaml");
        std::fs::write(&file, text).unwrap();
        let r = run(&file, component, tag);
        (r, std::fs::read_to_string(&file).unwrap())
    }

    fn differing(a: &str, b: &str) -> usize {
        a.lines().zip(b.lines()).filter(|(x, y)| x != y).count() * 2
    }

    fn code_of(e: &anyhow::Error) -> i32 {
        if e.downcast_ref::<Refused>().is_some() {
            2
        } else {
            1
        }
    }

    #[test]
    fn a_new_tag_replaces_that_components_tag_and_nothing_else() {
        let (r, after) = bump_file("new-tag", VALUES, "orchestrator", "sha-abc1234");
        r.unwrap();
        assert!(after.contains("\n    tag: sha-abc1234\n"));
        assert_eq!(differing(VALUES, &after), 2, "one line out, one in");
        assert_eq!(VALUES.lines().count(), after.lines().count());
        for keep in [
            "    tag: sha-2222222",
            "tag: keep-me",
            "tag: also-keep-me",
            "\ntag: top-level-keep-me",
        ] {
            assert!(after.contains(keep), "lost {keep}");
        }
    }

    #[test]
    fn the_report_names_the_old_and_the_new_tag() {
        assert_eq!(
            bump_text(VALUES, "orchestrator", "sha-abc1234").unwrap(),
            Bump::Changed {
                current: "sha-1111111".to_string(),
                text: VALUES.replace(
                    "    tag: sha-1111111 # bumped by CI",
                    "    tag: sha-abc1234"
                ),
            }
        );
    }

    #[test]
    fn each_component_is_edited_on_its_own() {
        let (r, a) = bump_file("each-1", VALUES, "orchestrator", "sha-abc1234");
        r.unwrap();
        let (r, b) = bump_file("each-2", &a, "web", "sha-def5678");
        r.unwrap();
        let (r, c) = bump_file("each-3", &b, "webSearch", "sha-aaa1111");
        r.unwrap();
        for tag in ["sha-abc1234", "sha-def5678", "sha-aaa1111"] {
            assert!(c.contains(&format!("\n    tag: {tag}\n")), "{tag}");
        }
        assert!(!c.contains("sha-2222222") && !c.contains("sha-4444444"));
    }

    #[test]
    fn the_same_tag_again_is_a_no_op() {
        let (r, a) = bump_file("again-1", VALUES, "web", "sha-def5678");
        r.unwrap();
        assert_eq!(
            bump_text(&a, "web", "sha-def5678").unwrap(),
            Bump::Unchanged
        );
        let (r, b) = bump_file("again-2", &a, "web", "sha-def5678");
        r.unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn a_quoted_current_tag_counts_as_current() {
        let quoted = VALUES.replace("    tag: sha-2222222", "    tag: \"sha-3333333\"");
        assert_eq!(
            bump_text(&quoted, "web", "sha-3333333").unwrap(),
            Bump::Unchanged
        );
    }

    #[test]
    fn a_tag_that_is_not_sha_and_seven_hex_digits_is_refused_and_the_file_stays() {
        for tag in [
            "latest",
            "sha-abc123",
            "sha-abc12345",
            "sha-ABCDEF1",
            "sha-abcdefg",
            "v1.2.3",
            "",
        ] {
            let (r, after) = bump_file("bad-tag", VALUES, "web", tag);
            assert_eq!(code_of(&r.unwrap_err()), 2, "tag '{tag}'");
            assert_eq!(after, VALUES);
        }
    }

    #[test]
    fn a_component_it_does_not_know_is_refused() {
        for c in ["chat", "oauth2Proxy", "edge", "websearch", "", "web:"] {
            let (r, after) = bump_file("bad-component", VALUES, c, "sha-abc1234");
            assert_eq!(code_of(&r.unwrap_err()), 2, "component '{c}'");
            assert_eq!(after, VALUES);
        }
    }

    #[test]
    fn a_file_without_the_tag_fails_with_one_and_is_untouched() {
        let notag = "web:\n  image:\n    repository: x\norchestrator:\n  replicas: 1\n";
        for c in ["web", "orchestrator"] {
            let (r, after) = bump_file("no-tag", notag, c, "sha-abc1234");
            let e = r.unwrap_err();
            assert_eq!(code_of(&e), 1, "{c}");
            assert!(
                format!("{e:#}").contains(&format!("no {c}.image.tag found")),
                "{e:#}"
            );
            assert_eq!(after, notag);
        }
    }

    #[test]
    fn a_missing_file_fails() {
        let file = scratch("missing").join("none.yaml");
        assert!(run(&file, "web", "sha-abc1234").is_err());
    }

    #[test]
    fn a_file_without_a_final_newline_gets_one_and_nothing_else_moves() {
        let text = VALUES.trim_end_matches('\n');
        let Bump::Changed { text: out, .. } = bump_text(text, "web", "sha-def5678").unwrap() else {
            panic!("expected a change");
        };
        assert_eq!(
            out,
            format!("{}\n", text.replace("sha-2222222", "sha-def5678"))
        );
    }

    #[test]
    fn the_charts_own_values_file_can_be_bumped_by_all_three() {
        let real = std::fs::read_to_string(root().join("deploy/chart/values.yaml")).unwrap();
        let (r, a) = bump_file("real-1", &real, "orchestrator", "sha-1234567");
        r.unwrap();
        let (r, b) = bump_file("real-2", &a, "web", "sha-7654321");
        r.unwrap();
        assert_eq!(
            bump_text(&b, "web", "sha-7654321").unwrap(),
            Bump::Unchanged
        );
        let (r, c) = bump_file("real-3", &b, "webSearch", "sha-1357913");
        r.unwrap();
        assert_eq!(differing(&real, &c), 6, "exactly three lines changed");
        let others = real
            .lines()
            .zip(c.lines())
            .filter(|(x, y)| x != y)
            .flat_map(|(x, y)| [x, y])
            .filter(|l| !l.contains("    tag: sha-"))
            .count();
        assert_eq!(others, 0, "only tag lines differ");
    }
}
