//! A person's own skills, kept apart from their Kombis (ADR 0140): the saved skill, where it came from, the rules
//! of a save and the closed list of refusals.
//!
//! This module is pure. A skill in the library is the same [`CloudAgentSkill`] a Kombi's form holds, with a title
//! in the person's words and a source. A Kombi gets a **copy**: nothing here changes a Kombi, and deleting a
//! skill takes it from none.
//!
//! The rules of a save are the form's ([`check_skill`]) and one more: a text that holds a
//! character that draws nothing is refused ([`FormRule::HiddenCharacter`]). A skill can come from anybody's
//! repository, and what a person cannot see they cannot have read. A form is not held to it, so a Kombi that
//! works today keeps working.

use std::collections::BTreeMap;
use std::fmt;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::cloud_agent::{
    CloudAgentSkill, FormIssue, FormRule, SkillLimits, check_skill, text_rule,
};
use crate::error::ErrorClass;
use crate::prompt::base36_12;

/// The longest title, in characters.
pub const MAX_SKILL_TITLE_CHARS: usize = 80;
/// The most skills a person's library holds: as many as one Kombi may have.
pub const MAX_LIBRARY_SKILLS: usize = 1000;
/// The most bytes of all the skills of a person's library together, 64 MiB.
pub const MAX_LIBRARY_BYTES: usize = 64 * 1024 * 1024;
/// The longest path in a repository, in bytes.
pub const MAX_SOURCE_PATH_BYTES: usize = 512;

/// The id of a saved skill: `s-` and 12 of `a-z` and `0-9`. It is no capability: every call checks the owner.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SkillId(String);

/// A text that is not a saved skill's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a skill id: s- and 12 of a-z and 0-9")]
pub struct BadSkillId;

impl SkillId {
    /// The id `text` spells.
    ///
    /// # Errors
    /// [`BadSkillId`] for any other shape.
    pub fn parse(text: &str) -> Result<Self, BadSkillId> {
        let suffix = text.strip_prefix("s-").ok_or(BadSkillId)?;
        let ok = suffix.len() == 12
            && suffix
                .bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase());
        ok.then(|| SkillId(text.to_owned())).ok_or(BadSkillId)
    }

    /// An id made of 16 bytes of entropy: the same bytes make the same id.
    pub fn from_entropy(entropy: [u8; 16]) -> Self {
        SkillId(format!("s-{}", base36_12(entropy)))
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SkillId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where a saved skill came from, as the person's app says it. The orchestrator fetches nothing from it. Closed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum SkillSource {
    /// The person wrote it.
    #[default]
    Written,
    /// The person opened a file.
    File,
    /// It was read from a public repository on GitHub, at one commit.
    Github {
        /// `owner/name`.
        repository: String,
        /// The skill's folder in the repository; empty for the root.
        path: String,
        /// The commit it was read at, 40 lowercase hex digits.
        commit: String,
    },
}

impl SkillSource {
    fn check(&self) -> Option<FormIssue> {
        let SkillSource::Github {
            repository,
            path,
            commit,
        } = self
        else {
            return None;
        };
        let part = |s: &str, max: usize| {
            (1..=max).contains(&s.len())
                && s != "."
                && s != ".."
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        };
        let repository_ok = repository
            .split_once('/')
            .is_some_and(|(owner, name)| part(owner, 39) && part(name, 100));
        let path_ok = path.len() <= MAX_SOURCE_PATH_BYTES
            && (path.is_empty()
                || path
                    .split('/')
                    .all(|s| !s.is_empty() && s != "." && s != ".."))
            && !path.contains(['\n', '\r', '\t', '\\'])
            && !has_hidden_character(path);
        let commit_ok = commit.len() == 40
            && commit
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        let field = if !repository_ok {
            "source.repository"
        } else if !path_ok {
            "source.path"
        } else if !commit_ok {
            "source.commit"
        } else {
            return None;
        };
        Some(FormIssue::new(field, FormRule::Format))
    }
}

/// What a person saves. The members of the skill sit beside the title, as the wire has them.
#[derive(Clone, PartialEq, Eq)]
pub struct SkillDraft {
    /// Its name in the person's words, one line of 1 to 80 characters.
    pub title: String,
    /// The skill a Kombi gets.
    pub skill: CloudAgentSkill,
    /// Where it came from.
    pub source: SkillSource,
}

impl fmt::Debug for SkillDraft {
    /// The skill's name and size; never the person's words.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SkillDraft")
            .field("skill", &self.skill)
            .finish_non_exhaustive()
    }
}

/// The counter of a saved skill: it grows with every change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SkillRevision(pub u64);

/// A saved skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedSkill {
    /// Its id.
    pub id: SkillId,
    /// What the person saved.
    pub draft: SkillDraft,
    /// Its counter.
    pub revision: SkillRevision,
    /// When it was changed last.
    pub updated_at: Timestamp,
}

/// Checks a save against the rules, naming each field as the wire does (`title`, `name`, `files[references/a.md]`).
///
/// # Errors
/// The issues, never empty.
pub fn check_library_skill(draft: &SkillDraft, limits: &SkillLimits) -> Result<(), Vec<FormIssue>> {
    let mut issues = Vec::new();
    if let Some(rule) = text_rule(&draft.title, MAX_SKILL_TITLE_CHARS, true) {
        issues.push(FormIssue::new("title", rule));
    }
    if let Err(found) = check_skill(&draft.skill, limits) {
        issues.extend(found.into_iter().map(|issue| {
            // a form names the skill by its place; here there is one
            let field = issue.field.strip_prefix("skills[0]").unwrap_or("skill");
            let field = field.strip_prefix('.').unwrap_or("skill");
            FormIssue::new(field, issue.rule)
        }));
    }
    let texts: BTreeMap<String, &str> = [
        ("title".to_owned(), draft.title.as_str()),
        ("description".to_owned(), draft.skill.description.as_str()),
        ("text".to_owned(), draft.skill.text.as_str()),
    ]
    .into_iter()
    .chain(
        draft
            .skill
            .files
            .iter()
            .map(|(path, body)| (format!("files[{path}]"), body.as_str())),
    )
    .collect();
    for (field, text) in texts {
        if !issues.iter().any(|i| i.field == field) && has_hidden_character(text) {
            issues.push(FormIssue::new(field, FormRule::HiddenCharacter));
        }
    }
    issues.extend(draft.source.check());
    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
}

/// Whether `text` holds a character that draws nothing, other than a space, a tab and a line end: a format or control
/// character, a variation selector, a filler or a separator. Two are allowed where they make a visible sign: a text or
/// emoji selector straight after a character outside ASCII, and one joiner between two such characters (a family emoji, a
/// Persian word).
pub fn has_hidden_character(text: &str) -> bool {
    let mut before: Option<char> = None;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let ok = match c {
            '\n' | '\r' | '\t' => true,
            '\u{FE0E}' | '\u{FE0F}' => before.is_some_and(draws),
            '\u{200C}' | '\u{200D}' => {
                before.is_some_and(|b| draws(b) || b == '\u{FE0F}')
                    && chars.peek().is_some_and(|next| draws(*next))
            }
            c => !is_hidden(c),
        };
        if !ok {
            return true;
        }
        before = Some(c);
    }
    false
}

/// A character outside ASCII that a person sees.
fn draws(c: char) -> bool {
    !c.is_ascii() && !is_hidden(c)
}

fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(u32::from(c),
        // Unicode's format characters (Cf)
        0x00AD | 0x0600..=0x0605 | 0x061C | 0x06DD | 0x070F | 0x0890 | 0x0891 | 0x08E2 | 0x180E
        | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFEFF | 0xFFF0..=0xFFFB | 0x110BD | 0x110CD
        | 0x13430..=0x1343F | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A | 0xE0000..=0xE0FFF
        // what draws nothing and is no format character
        | 0x034F | 0x115F | 0x1160 | 0x17B4 | 0x17B5 | 0x180B..=0x180D | 0x180F | 0x2028 | 0x2029 | 0x2800 | 0x3164
        | 0xFE00..=0xFE0F | 0xFFA0)
}

/// Why a call about a person's skill library is refused. Closed: a client maps each [`code`](Self::code) to its own
/// words and decides from the [`class`](Self::class). None holds a word of a skill but a file's path.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SkillLibraryRefusal {
    /// The deployment did not switch it on (`cloudAgents.skills.library`).
    #[error("this deployment keeps no skills outside of a cloud agent")]
    Off,
    /// The person has no skill of that id; another person's id is the same answer.
    #[error("no such skill")]
    NotFound,
    /// A field breaks its rule.
    #[error("the skill breaks a rule")]
    Invalid(Vec<FormIssue>),
    /// The person has another skill of that name.
    #[error("another skill has this name")]
    NameTaken,
    /// The person has as many skills as the library holds.
    #[error("the library holds at most {MAX_LIBRARY_SKILLS} skills")]
    TooMany,
    /// The skills together would weigh more than the library holds.
    #[error("the skills together weigh more than the library holds")]
    Full,
    /// The skill was changed since the caller read it.
    #[error("the skill was changed since it was read")]
    Changed,
    /// The store cannot be reached now.
    #[error("the skills cannot be read or saved now")]
    Unavailable,
}

impl SkillLibraryRefusal {
    /// The wire spelling.
    pub const fn code(&self) -> &'static str {
        match self {
            SkillLibraryRefusal::Off => "skill_library_off",
            SkillLibraryRefusal::NotFound => "skill_not_found",
            SkillLibraryRefusal::Invalid(_) => "skill_invalid",
            SkillLibraryRefusal::NameTaken => "skill_name_taken",
            SkillLibraryRefusal::TooMany => "skill_limit",
            SkillLibraryRefusal::Full => "skill_library_full",
            SkillLibraryRefusal::Changed => "skill_changed",
            SkillLibraryRefusal::Unavailable => "skill_library_unavailable",
        }
    }

    /// The class a caller decides from.
    pub const fn class(&self) -> ErrorClass {
        match self {
            SkillLibraryRefusal::Off => ErrorClass::Unsupported,
            SkillLibraryRefusal::NotFound => ErrorClass::NotFound,
            SkillLibraryRefusal::Invalid(_) => ErrorClass::Invalid,
            SkillLibraryRefusal::NameTaken | SkillLibraryRefusal::Changed => ErrorClass::Conflict,
            SkillLibraryRefusal::TooMany | SkillLibraryRefusal::Full => ErrorClass::Rejected,
            SkillLibraryRefusal::Unavailable => ErrorClass::Transient,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn draft() -> SkillDraft {
        SkillDraft {
            title: "Release notes".into(),
            skill: CloudAgentSkill {
                name: "release-notes".into(),
                description: "When a release is due".into(),
                text: "Write them.\n".into(),
                files: BTreeMap::from([("references/tone.md".into(), "Calm.".into())]),
            },
            source: SkillSource::Github {
                repository: "acme/skills.md".into(),
                path: "skills/release notes".into(),
                commit: "0123456789abcdef0123456789abcdef01234567".into(),
            },
        }
    }

    fn issue(draft: &SkillDraft) -> (String, FormRule) {
        let issues = check_library_skill(draft, &SkillLimits::default()).unwrap_err();
        assert_eq!(issues.len(), 1, "{issues:?}");
        (issues[0].field.clone(), issues[0].rule)
    }

    #[test]
    fn a_plain_skill_passes_and_each_issue_names_its_field_as_the_wire_does() {
        assert_eq!(
            check_library_skill(&draft(), &SkillLimits::default()),
            Ok(())
        );
        let mut d = draft();
        d.title = " ".into();
        assert_eq!(issue(&d), ("title".into(), FormRule::Empty));
        let mut d = draft();
        d.skill.name = "Release".into();
        assert_eq!(issue(&d), ("name".into(), FormRule::Format));
        let mut d = draft();
        d.skill.files = BTreeMap::from([("scripts/run.md".into(), "x".into())]);
        assert_eq!(
            issue(&d),
            ("files[scripts/run.md]".into(), FormRule::Format)
        );
        let mut d = draft();
        d.skill.text = "a".repeat(300 * 1024);
        assert_eq!(issue(&d), ("skill".into(), FormRule::TooLong));
    }

    #[test]
    fn a_hidden_character_is_refused_in_every_text_and_named_once() {
        for hidden in [
            '\u{200B}',
            '\u{E0041}',
            '\u{202E}',
            '\u{2800}',
            '\u{FE00}',
            '\u{FEFF}',
        ] {
            let mut d = draft();
            d.skill.text = format!("Write{hidden} them.");
            assert_eq!(issue(&d), ("text".into(), FormRule::HiddenCharacter));
            let mut d = draft();
            d.skill.files = BTreeMap::from([("references/a.md".into(), format!("a{hidden}"))]);
            assert_eq!(
                issue(&d),
                ("files[references/a.md]".into(), FormRule::HiddenCharacter)
            );
            let mut d = draft();
            d.title = format!("a{hidden}b");
            assert_eq!(issue(&d), ("title".into(), FormRule::HiddenCharacter));
        }
    }

    #[test]
    fn a_sign_a_person_sees_may_be_made_of_several_characters_and_a_run_of_hidden_ones_may_not() {
        for seen in [
            "⚠️ careful",
            "👨‍👩‍👧",
            "❤️‍🔥",
            "می‌خواهم",
            "éà — “ok”",
            "a\tb\r\nc",
        ] {
            assert!(!has_hidden_character(seen), "{seen}");
        }
        for unseen in [
            "a\u{200D}b",
            "é\u{200D}\u{200D}é",
            "é\u{FE0F}\u{FE0F}",
            "é\u{200D}",
            "\u{7}",
        ] {
            assert!(has_hidden_character(unseen), "{unseen:?}");
        }
    }

    #[test]
    fn every_format_character_of_unicode_is_hidden() {
        let format = regex::Regex::new(r"^\p{Cf}$").unwrap();
        for c in (0..=0x0010_FFFF).filter_map(char::from_u32) {
            if format.is_match(c.encode_utf8(&mut [0; 4])) {
                assert!(is_hidden(c), "U+{:04X}", u32::from(c));
            }
        }
    }

    #[test]
    fn a_source_is_a_repository_a_plain_path_and_a_whole_commit() {
        let with = |repository: &str, path: &str, commit: &str| {
            let mut d = draft();
            d.source = SkillSource::Github {
                repository: repository.into(),
                path: path.into(),
                commit: commit.into(),
            };
            d
        };
        let sha = "0123456789abcdef0123456789abcdef01234567";
        assert!(check_library_skill(&with("a/b", "", sha), &SkillLimits::default()).is_ok());
        for (d, field) in [
            (with("a", "", sha), "source.repository"),
            (with("a/b/c", "", sha), "source.repository"),
            (with("a/..", "", sha), "source.repository"),
            (with("a/b", "../x", sha), "source.path"),
            (with("a/b", "/x", sha), "source.path"),
            (with("a/b", "x", "main"), "source.commit"),
        ] {
            assert_eq!(issue(&d), (field.into(), FormRule::Format));
        }
    }

    #[test]
    fn an_id_has_one_shape_and_a_source_one_spelling() {
        let id = SkillId::from_entropy([7; 16]);
        assert_eq!(SkillId::parse(id.as_str()), Ok(id));
        assert_eq!(SkillId::parse("p-0123456789ab"), Err(BadSkillId));
        assert_eq!(SkillId::parse("s-0123456789A"), Err(BadSkillId));
        assert_eq!(
            serde_json::to_value(draft().source).unwrap(),
            serde_json::json!({
                "kind": "github", "repository": "acme/skills.md", "path": "skills/release notes",
                "commit": "0123456789abcdef0123456789abcdef01234567"
            })
        );
        assert_eq!(
            serde_json::from_str::<SkillSource>(r#"{"kind":"written"}"#).unwrap(),
            SkillSource::Written
        );
    }
}
