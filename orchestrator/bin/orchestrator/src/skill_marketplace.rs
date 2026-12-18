//! The skills catalogue, in the composition root: reads the folders `marketplace.skills` names, once, at
//! start. **Off unless `marketplace` is configured.**
//!
//! A skill folder is in the Agent Skills format: a `SKILL.md` that opens with a frontmatter block holding
//! `name` and `description` (a plain or quoted scalar on one line) and then the skill's text, and optional
//! `references/` and `assets/` folders of UTF-8 text files. Every skill is checked with the rules of a skill
//! in a Kombi's form ([`orch_core::check_skill`]), so a person can send what they read as it is. A folder
//! that breaks a rule refuses the start, naming the entry and never quoting the file.

use std::collections::BTreeMap;
use std::path::Path;

use orch_app::SkillMarketplace;
use orch_core::{CloudAgentSkill, SkillLimits, check_skill};

/// The catalogue of `section`, or `None` when the file has none.
///
/// # Errors
/// The words for the operator, naming the entry.
pub fn load(
    section: Option<&orch_config::Marketplace>,
    limits: &SkillLimits,
) -> Result<Option<SkillMarketplace>, String> {
    let Some(section) = section else {
        return Ok(None);
    };
    let mut entries = Vec::with_capacity(section.skills.len());
    for (i, entry) in section.skills.iter().enumerate() {
        let at = format!("marketplace.skills[{i}] ({})", entry.id);
        let skill = read_skill(Path::new(&entry.path)).map_err(|e| format!("{at}: {e}"))?;
        if let Err(issues) = check_skill(&skill, limits) {
            let first = issues.first().map_or_else(String::new, |issue| {
                format!("{} breaks the rule `{}`", issue.field, issue.rule.as_str())
            });
            return Err(format!("{at}: the skill is refused: {first}"));
        }
        entries.push((entry.id.clone(), skill));
    }
    SkillMarketplace::new(entries)
        .map(Some)
        .map_err(|e| e.to_string())
}

fn read_skill(dir: &Path) -> Result<CloudAgentSkill, String> {
    let md = std::fs::read_to_string(dir.join("SKILL.md"))
        .map_err(|_| "SKILL.md cannot be read as text".to_owned())?;
    let (name, description, text) = split_frontmatter(&md)?;
    let mut files = BTreeMap::new();
    for top in ["references", "assets"] {
        let root = dir.join(top);
        if root.is_dir() {
            walk(&root, top, &mut files)?;
        }
    }
    Ok(CloudAgentSkill {
        name,
        description,
        text,
        files,
    })
}

/// The files under `dir`, by their path from the skill's folder.
fn walk(dir: &Path, prefix: &str, files: &mut BTreeMap<String, String>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|_| format!("{prefix} cannot be read"))?;
    for entry in entries {
        let entry = entry.map_err(|_| format!("{prefix} cannot be read"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{prefix}/{name}");
        let kind = entry
            .file_type()
            .map_err(|_| format!("{path} cannot be read"))?;
        if kind.is_dir() {
            walk(&entry.path(), &path, files)?;
        } else if kind.is_file() {
            let text = std::fs::read_to_string(entry.path())
                .map_err(|_| format!("{path} is not UTF-8 text"))?;
            files.insert(path, text);
        }
        // a link or another kind of entry is skipped: nothing outside the folder is read
    }
    Ok(())
}

/// `(name, description, text)` of a `SKILL.md`.
fn split_frontmatter(md: &str) -> Result<(String, String, String), String> {
    let md = md.strip_prefix('\u{feff}').unwrap_or(md);
    let mut lines = md.split_inclusive('\n');
    if lines.next().map(str::trim_end) != Some("---") {
        return Err("SKILL.md opens no frontmatter block".to_owned());
    }
    let (mut name, mut description) = (None, None);
    let mut closed = false;
    let mut consumed = 4;
    for line in lines {
        consumed += line.len();
        let line = line.trim_end();
        if line == "---" {
            closed = true;
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            let value = unquote(value.trim());
            match key.trim() {
                "name" => name = Some(value),
                "description" => description = Some(value),
                _ => {}
            }
        }
    }
    if !closed {
        return Err("the frontmatter block of SKILL.md is not closed".to_owned());
    }
    let name = name.ok_or("the frontmatter has no `name`")?;
    let description = description.ok_or("the frontmatter has no `description`")?;
    let text = md
        .get(consumed..)
        .unwrap_or_default()
        .trim_start_matches(['\r', '\n']);
    Ok((name, description, text.to_owned()))
}

/// A YAML scalar written plain, or between double or single quotes on one line.
fn unquote(value: &str) -> String {
    if value.len() >= 2
        && value.starts_with('"')
        && value.ends_with('"')
        && let Ok(text) = serde_json::from_str::<String>(value)
    {
        return text;
    }
    if value.len() >= 2 && value.starts_with('\'') && value.ends_with('\'') {
        return value[1..value.len() - 1].replace("''", "'");
    }
    value.to_owned()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use orch_config::{Marketplace, MarketplaceSkill};

    fn skill_dir(root: &Path, dir: &str, md: &str, files: &[(&str, &str)]) -> String {
        let at = root.join(dir);
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("SKILL.md"), md).unwrap();
        for (path, body) in files {
            let file = at.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, body).unwrap();
        }
        at.to_string_lossy().into_owned()
    }

    fn section(entries: &[(&str, String)]) -> Marketplace {
        Marketplace {
            skills: entries
                .iter()
                .map(|(id, path)| MarketplaceSkill {
                    id: (*id).to_owned(),
                    path: path.clone(),
                })
                .collect(),
        }
    }

    #[test]
    fn no_section_is_no_catalogue() {
        assert!(load(None, &SkillLimits::default()).unwrap().is_none());
    }

    #[test]
    fn a_folder_is_read_as_the_skill_a_kombi_holds() {
        let tmp = tempfile::tempdir().unwrap();
        let path = skill_dir(
            tmp.path(),
            "pdf",
            "---\nname: pdf-notes\ndescription: \"Summarise a PDF: into notes\"\n---\n\n# Notes\n\nDo it.\n",
            &[("references/guide.md", "Guide."), ("assets/x/y.txt", "Y")],
        );
        let catalogue = load(Some(&section(&[("pdf", path)])), &SkillLimits::default())
            .unwrap()
            .unwrap();
        let skill = catalogue.get("pdf").unwrap();
        assert_eq!(skill.name, "pdf-notes");
        assert_eq!(skill.description, "Summarise a PDF: into notes");
        assert_eq!(skill.text, "# Notes\n\nDo it.\n");
        assert_eq!(
            skill.files.keys().map(String::as_str).collect::<Vec<_>>(),
            ["assets/x/y.txt", "references/guide.md"]
        );
    }

    #[test]
    fn a_folder_that_breaks_a_rule_refuses_the_start_without_quoting_it() {
        let tmp = tempfile::tempdir().unwrap();
        let bad_name = skill_dir(
            tmp.path(),
            "a",
            "---\nname: Bad Name\ndescription: d\n---\nbody\n",
            &[],
        );
        let no_frontmatter = skill_dir(tmp.path(), "b", "just text\n", &[]);
        let missing = tmp.path().join("nope").to_string_lossy().into_owned();
        for (path, expect) in [
            (bad_name, "skills[0].name"),
            (no_frontmatter, "no frontmatter"),
            (missing, "cannot be read"),
        ] {
            let err = load(Some(&section(&[("x", path)])), &SkillLimits::default()).unwrap_err();
            assert!(
                err.contains("marketplace.skills[0] (x)") && err.contains(expect),
                "{err}"
            );
            assert!(!err.contains("Bad Name"), "{err}");
        }
    }

    #[test]
    fn a_skill_over_the_size_limit_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let path = skill_dir(
            tmp.path(),
            "big",
            "---\nname: big\ndescription: d\n---\nbody that is long\n",
            &[],
        );
        let limits = SkillLimits {
            max_skill_bytes: 10,
            ..SkillLimits::default()
        };
        let err = load(Some(&section(&[("big", path)])), &limits).unwrap_err();
        assert!(err.contains("too_long"), "{err}");
    }
}
