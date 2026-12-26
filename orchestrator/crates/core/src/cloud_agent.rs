//! A person's own cloud agents (ADR 0131): the form a person fills, its rules, the agent's id and
//! state, the closed list of error codes, and the optional limit by tier.
//!
//! This module is pure. It checks a form against what the deployment offers ([`CloudAgentOffer`])
//! and never asks anything. The platform makes the agent; the application holds the ports.
//!
//! **No limit by default.** [`TierLimits`] is built from an optional configuration section, and a
//! deployment without it sends no limit at all. No tier name and no number is written here.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::ErrorClass;

/// The longest title, in characters.
pub const MAX_TITLE_CHARS: usize = 80;
/// The longest description, in characters. A description is one line.
pub const MAX_DESCRIPTION_CHARS: usize = 160;
/// The most bytes of instructions (Markdown), 32 KiB.
pub const MAX_INSTRUCTIONS_BYTES: usize = 32 * 1024;
/// The most tool servers a form may name.
pub const MAX_TOOL_SERVERS: usize = 8;
/// The longest value a tool binding may have, in bytes ([`is_tool_binding`]).
pub const MAX_TOOL_BINDING_BYTES: usize = 64;
/// The longest tier, in bytes.
pub const MAX_TIER_BYTES: usize = 64;
/// The most skills a Kombi may have (ADR 0131, amendment 14, row 898). They load on demand: only a
/// skill's name and description sit in the prompt.
pub const MAX_SKILLS: usize = 1000;
/// The default most bytes of one skill: its description, its text and its files together, 256 KiB.
/// **Not decided by the owner** (open question 1 of amendment 14): a deployment sets it with
/// `cloudAgents.skills.maxSkillBytes`.
pub const DEFAULT_MAX_SKILL_BYTES: usize = 256 * 1024;
/// The default most bytes of all the skills of one Kombi together, 8 MiB. A bound of this code, so
/// 1000 skills cannot make a row or a request of hundreds of megabytes; a deployment sets it with
/// `cloudAgents.skills.maxTotalBytes`.
pub const DEFAULT_MAX_SKILLS_TOTAL_BYTES: usize = 8 * 1024 * 1024;
/// The longest skill name, in characters (the Agent Skills format).
pub const MAX_SKILL_NAME_CHARS: usize = 64;
/// The longest skill description, in characters (the Agent Skills format). It is one line.
pub const MAX_SKILL_DESCRIPTION_CHARS: usize = 1024;
/// The most extra files one skill may have.
pub const MAX_SKILL_FILES: usize = 32;
/// The longest path of a skill's file, in bytes.
pub const MAX_SKILL_PATH_BYTES: usize = 128;
/// The longest segment of a skill file's path, in bytes.
const MAX_SKILL_SEGMENT_BYTES: usize = 64;
/// The most segments of a skill file's path, the folder (`references` or `assets`) included.
const MAX_SKILL_PATH_SEGMENTS: usize = 4;
/// The folders a skill's extra files may sit in (the Agent Skills format's `references/` and
/// `assets/`; `scripts/` is not offered).
const SKILL_FILE_FOLDERS: [&str; 2] = ["references", "assets"];
/// Characters of the random part of an id.
pub const ID_SUFFIX_CHARS: usize = 6;
/// Hex digits of the owner part of an id (the owner key of the provisioner).
pub const ID_OWNER_CHARS: usize = 24;

/// The kinds of cloud agent a person may make. Closed (ADR 0004): a new kind must fail to compile
/// at every caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudAgentKind {
    /// adam-agent serving the person's instructions as a folder.
    Folder,
    /// adam-coder, with a GitHub App of its own (ADR 0131, decision 8).
    Coder,
}

impl CloudAgentKind {
    /// Every kind.
    pub const ALL: [CloudAgentKind; 2] = [CloudAgentKind::Folder, CloudAgentKind::Coder];

    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            CloudAgentKind::Folder => "folder",
            CloudAgentKind::Coder => "coder",
        }
    }

    /// The kind `name` spells exactly.
    pub fn parse(name: &str) -> Option<CloudAgentKind> {
        CloudAgentKind::ALL.into_iter().find(|k| k.as_str() == name)
    }
}

impl fmt::Display for CloudAgentKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a person uses a cloud agent for (the app's Kombi kind). Closed (ADR 0004). It is not [`CloudAgentKind`]: that
/// says what runs on the platform, this says how the person's chats with it are kept.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CloudAgentRole {
    /// An agent made from a template: each new chat is a new thread, and the person picks it like any agent.
    #[default]
    Agent,
    /// One long chat with memory: its main thread (`openMainThread`) is its one chat, and it is no choice of the
    /// agent picker.
    Assistant,
}

impl CloudAgentRole {
    /// Every role.
    pub const ALL: [CloudAgentRole; 2] = [CloudAgentRole::Agent, CloudAgentRole::Assistant];

    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            CloudAgentRole::Agent => "agent",
            CloudAgentRole::Assistant => "assistant",
        }
    }

    /// The role `name` spells exactly.
    pub fn parse(name: &str) -> Option<CloudAgentRole> {
        CloudAgentRole::ALL.into_iter().find(|r| r.as_str() == name)
    }
}

/// A key of a form that release 0.52.0 wrote and later releases ignore. It reads from a stored row or a request and
/// is never written back, so a row that holds it, or a client that still sends it, keeps working.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IgnoredKey;

impl<'de> Deserialize<'de> for IgnoredKey {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        serde::de::IgnoredAny::deserialize(deserializer).map(|_| IgnoredKey)
    }
}

/// The id of a cloud agent, which is also its name on the platform:
/// `k-<24 hex digits of the owner key>-<6 of a-z and 0-9>`, 33 characters.
///
/// The owner part ties the id to its owner, so an id names nobody else's agent. It is a pseudonym,
/// not a secret, and it is not the capability: every call still checks the owner.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CloudAgentId(String);

/// A text that is not a cloud agent's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a cloud agent id: k-<24 hex digits>-<6 of a-z and 0-9>")]
pub struct BadCloudAgentId;

impl CloudAgentId {
    /// The id of the agent of `owner` (24 hex digits) with the random part `suffix` (6 of `a-z` and
    /// `0-9`, drawn by the application).
    ///
    /// # Errors
    ///
    /// [`BadCloudAgentId`] when either part has another shape.
    pub fn new(owner: &str, suffix: &str) -> Result<Self, BadCloudAgentId> {
        Self::parse(&format!("k-{owner}-{suffix}"))
    }

    /// The id `text` spells.
    ///
    /// # Errors
    ///
    /// [`BadCloudAgentId`] for any other shape.
    pub fn parse(text: &str) -> Result<Self, BadCloudAgentId> {
        let rest = text.strip_prefix("k-").ok_or(BadCloudAgentId)?;
        let (owner, suffix) = rest.split_once('-').ok_or(BadCloudAgentId)?;
        let owner_ok = owner.len() == ID_OWNER_CHARS
            && owner
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        let suffix_ok = suffix.len() == ID_SUFFIX_CHARS
            && suffix
                .bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase());
        if owner_ok && suffix_ok {
            Ok(CloudAgentId(text.to_owned()))
        } else {
            Err(BadCloudAgentId)
        }
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The owner key the id carries (24 hex digits).
    pub fn owner(&self) -> &str {
        &self.0[2..2 + ID_OWNER_CHARS]
    }
}

impl TryFrom<String> for CloudAgentId {
    type Error = BadCloudAgentId;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        CloudAgentId::parse(&text)
    }
}

impl From<CloudAgentId> for String {
    fn from(id: CloudAgentId) -> String {
        id.0
    }
}

impl fmt::Display for CloudAgentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a person fills to make a cloud agent (ADR 0131, decision 2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudAgentForm {
    /// The kind.
    pub kind: CloudAgentKind,
    /// The title it is listed with.
    pub title: String,
    /// What it does, in one line.
    pub description: String,
    /// Its instructions, Markdown: the folder's `instructions.md`.
    pub instructions: String,
    /// The id of one of the deployment's models.
    pub model: String,
    /// The ids of the deployment's tool servers it has on every new thread.
    #[serde(default)]
    pub tool_servers: BTreeSet<String>,
    /// Its skills (ADR 0131, amendment 14): up to [`MAX_SKILLS`], written to the agent's folder as
    /// `skills/<name>/SKILL.md`. A skill is text the agent follows and grants no tool. A form with
    /// none, or from a client that predates skills, has an empty list; an update replaces the list.
    #[serde(default)]
    pub skills: Vec<CloudAgentSkill>,
    /// What the person uses it for. Absent: an agent on a create, and the agent's own role on an update. A form
    /// that holds the default writes no key, so a row of a person who never set it reads as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<CloudAgentRole>,
    /// What it reads on each tool server that has one address per agent (`toolServers[].personStamp`), by the
    /// server's id: the last segment of the address the orchestrator calls for this agent. Not a secret and
    /// not a right: the server decides, at every call, whether the person may read it for this agent. Absent
    /// on an edit: what the agent has is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_bindings: Option<BTreeMap<String, String>>,
    /// The setting `githubCall` of release 0.52.0, removed: every call from GitHub is a GitHub run now. A form that
    /// names it is read and the word is dropped; it is never written.
    #[serde(default, rename = "githubCall", skip_serializing)]
    pub removed_github_call: IgnoredKey,
}

impl CloudAgentForm {
    /// The role, [`CloudAgentRole::Agent`] when the form names none.
    pub fn role(&self) -> CloudAgentRole {
        self.role.unwrap_or_default()
    }

    /// The form to keep: a field that holds its default is left out, so the stored text stays what a replica without
    /// the field reads.
    #[must_use]
    pub fn normalized(mut self) -> Self {
        self.role = self.role.filter(|r| *r != CloudAgentRole::default());
        // a server the agent does not have any more takes its binding with it
        let servers = &self.tool_servers;
        self.tool_bindings = self.tool_bindings.and_then(|mut bindings| {
            bindings.retain(|server, _| servers.contains(server));
            (!bindings.is_empty()).then_some(bindings)
        });
        self
    }

    /// An edit's form: a field the edit leaves out keeps what `current` holds (a client that predates the field
    /// cannot reset it).
    #[must_use]
    pub fn over(mut self, current: &CloudAgentForm) -> Self {
        self.role = self.role.or(current.role);
        self.tool_bindings = self.tool_bindings.or_else(|| current.tool_bindings.clone());
        self
    }

    /// What the agent reads on the tool server `server`; `None` when nobody said, or when it is not a
    /// value [`check_form`] passes (a row written by hand never becomes part of an address).
    pub fn tool_binding(&self, server: &str) -> Option<&str> {
        self.tool_servers
            .contains(server)
            .then_some(self.tool_bindings.as_ref()?)?
            .get(server)
            .map(String::as_str)
            .filter(|value| is_tool_binding(value))
    }
}

/// Whether `value` may be a tool binding: 1 to [`MAX_TOOL_BINDING_BYTES`] of `a-z`, `A-Z`, `0-9`, `_` and
/// `-`. It becomes one segment of a path, so it holds no `/`, no `.` and nothing a URL would escape.
pub fn is_tool_binding(value: &str) -> bool {
    (1..=MAX_TOOL_BINDING_BYTES).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

impl CloudAgentForm {
    /// The `instructions.md` the engine reads: a frontmatter block of the agent's id and its description, then the person's
    /// instructions. The engine does not start on a folder whose agent has no name or no description. The block is ours and comes
    /// first, so a block the instructions open with is text and sets nothing; the description is a YAML double-quoted string (JSON
    /// is one), so it cannot add a key.
    pub fn instructions_md(&self, id: &CloudAgentId) -> String {
        let quoted = serde_json::to_string(&self.description).unwrap_or_default();
        format!(
            "---\nname: {}\ndescription: {quoted}\n---\n\n{}",
            id.as_str(),
            self.instructions
        )
    }
}

/// One skill of a Kombi, in the Agent Skills format (ADR 0131, amendment 14): a `name` and a
/// `description` that sit in the prompt, and the `text` that loads when the agent uses the skill.
///
/// The `text` is the body only. The orchestrator writes the frontmatter itself from `name` and
/// `description` ([`skill_md`](Self::skill_md)), so a skill cannot carry a setting of its own: a
/// `text` that opens a frontmatter block is refused ([`FormRule::Frontmatter`]).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudAgentSkill {
    /// 1 to 64 of `a-z`, `0-9` and `-`, not opening or closing with `-`, no `--`: the folder's name.
    pub name: String,
    /// When to use the skill, one line of 1 to 1024 characters.
    pub description: String,
    /// The skill's Markdown body.
    pub text: String,
    /// Extra text files by path, `references/...` or `assets/...`. Absent: none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, String>,
}

/// A skill as a member of a shared Kombi sees it: the name and the description, never the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSummary {
    /// The skill's name.
    pub name: String,
    /// When to use it.
    pub description: String,
}

impl fmt::Debug for CloudAgentSkill {
    /// The name, and the sizes; never the person's text.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CloudAgentSkill")
            .field("name", &self.name)
            .field("bytes", &self.size_bytes())
            .finish_non_exhaustive()
    }
}

impl CloudAgentSkill {
    /// The bytes the size limit counts: the description, the text and the text of every file.
    pub fn size_bytes(&self) -> usize {
        self.description.len()
            + self.text.len()
            + self.files.values().map(String::len).sum::<usize>()
    }

    /// The name and the description, which a member of a shared Kombi may see.
    pub fn summary(&self) -> SkillSummary {
        SkillSummary {
            name: self.name.clone(),
            description: self.description.clone(),
        }
    }

    /// The path of the skill's `SKILL.md` in the agent's folder.
    pub fn path(&self) -> String {
        format!("skills/{}/SKILL.md", self.name)
    }

    /// The `SKILL.md` the engine reads: a frontmatter block of the name and the description, then the
    /// text. The description is a YAML double-quoted string (JSON is one), so no description can add
    /// a key. Call it for a skill that [`check_form`] passed.
    pub fn skill_md(&self) -> String {
        let quoted = serde_json::to_string(&self.description).unwrap_or_default();
        format!(
            "---\nname: {}\ndescription: {quoted}\n---\n\n{}",
            self.name, self.text
        )
    }

    /// Whether the skill may be written to a folder: its name and its file paths are plain. An adapter
    /// asks it again before it builds a path, so a form that did not pass [`check_form`] writes
    /// nothing outside `skills/<name>/`.
    pub fn is_writable(&self) -> bool {
        skill_name_rule(&self.name).is_none()
            && self.files.len() <= MAX_SKILL_FILES
            && self.files.keys().all(|path| skill_file_path_ok(path))
    }

    /// The path of an extra file in the agent's folder.
    pub fn file_path(&self, file: &str) -> String {
        format!("skills/{}/{file}", self.name)
    }
}

/// What a form's skills may weigh: the count and the sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillLimits {
    /// The most skills, [`MAX_SKILLS`].
    pub max_skills: usize,
    /// The most bytes of one skill ([`DEFAULT_MAX_SKILL_BYTES`] unless the deployment sets it).
    pub max_skill_bytes: usize,
    /// The most bytes of all the skills of one agent ([`DEFAULT_MAX_SKILLS_TOTAL_BYTES`] unless set).
    pub max_total_bytes: usize,
}

impl Default for SkillLimits {
    fn default() -> Self {
        SkillLimits {
            max_skills: MAX_SKILLS,
            max_skill_bytes: DEFAULT_MAX_SKILL_BYTES,
            max_total_bytes: DEFAULT_MAX_SKILLS_TOTAL_BYTES,
        }
    }
}

/// What the deployment offers a form: the kinds it makes, its models and its tool servers, by id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CloudAgentOffer {
    /// The kinds a person may make.
    pub kinds: BTreeSet<CloudAgentKind>,
    /// The model ids a form may name.
    pub models: BTreeSet<String>,
    /// The tool server ids a form may name.
    pub tool_servers: BTreeSet<String>,
    /// Those of [`tool_servers`](Self::tool_servers) that have one address per agent, for which a form may
    /// hold a binding.
    pub per_agent_tool_servers: BTreeSet<String>,
    /// The limits of a form's skills.
    pub skills: SkillLimits,
}

/// Which rule a field breaks. Closed: the client maps each to its own words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormRule {
    /// Empty, or only blanks.
    Empty,
    /// Longer than its limit.
    TooLong,
    /// Holds a control character.
    ControlCharacter,
    /// A one-line field holds a line break.
    LineBreak,
    /// Names something the deployment does not offer: a kind, a model or a tool server.
    NotOffered,
    /// More items than the limit.
    TooMany,
    /// The instructions open a frontmatter block: the first line is `---`. The agent engine reads
    /// such a block as the agent's own settings, so a person may not write one.
    Frontmatter,
    /// Not in the shape the format wants: a skill's name, or the path of a skill's file.
    Format,
    /// Names something another item of the form already names: a skill's name.
    Duplicate,
    /// Names an `own.` model of a key the person has not set, or whose key does not list that model (a
    /// person's own model key). The key is the person's alone: another person's model is the same answer.
    OwnKeyMissing,
    /// Holds a character that draws nothing: a person cannot see it and a model can read it. Only a save to a
    /// person's skill library is held to it ([`check_library_skill`](crate::skill_library::check_library_skill)).
    HiddenCharacter,
}

impl FormRule {
    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            FormRule::Empty => "empty",
            FormRule::TooLong => "too_long",
            FormRule::ControlCharacter => "control_character",
            FormRule::LineBreak => "line_break",
            FormRule::NotOffered => "not_offered",
            FormRule::TooMany => "too_many",
            FormRule::Frontmatter => "frontmatter",
            FormRule::Format => "format",
            FormRule::Duplicate => "duplicate",
            FormRule::OwnKeyMissing => "own_key_missing",
            FormRule::HiddenCharacter => "hidden_character",
        }
    }
}

/// One broken rule: the field (`title`, `toolServers[websearch]`) and the rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormIssue {
    /// The form's field, in the wire's spelling.
    pub field: String,
    /// The rule it breaks.
    pub rule: FormRule,
}

impl FormIssue {
    pub(crate) fn new(field: impl Into<String>, rule: FormRule) -> Self {
        FormIssue {
            field: field.into(),
            rule,
        }
    }
}

/// Checks `form` against the rules and against what `offer` holds. Every issue is returned, a field
/// once, in the order of the form's fields.
///
/// # Errors
///
/// The issues, never empty.
pub fn check_form(form: &CloudAgentForm, offer: &CloudAgentOffer) -> Result<(), Vec<FormIssue>> {
    let mut issues = Vec::new();
    if !offer.kinds.contains(&form.kind) {
        issues.push(FormIssue::new("kind", FormRule::NotOffered));
    }
    if let Some(rule) = text_rule(&form.title, MAX_TITLE_CHARS, true) {
        issues.push(FormIssue::new("title", rule));
    }
    if let Some(rule) = text_rule(&form.description, MAX_DESCRIPTION_CHARS, true) {
        issues.push(FormIssue::new("description", rule));
    }
    let instructions = if form.instructions.trim().is_empty() {
        Some(FormRule::Empty)
    } else if form.instructions.len() > MAX_INSTRUCTIONS_BYTES {
        Some(FormRule::TooLong)
    } else if form
        .instructions
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        Some(FormRule::ControlCharacter)
    } else if opens_frontmatter(&form.instructions) {
        Some(FormRule::Frontmatter)
    } else {
        None
    };
    if let Some(rule) = instructions {
        issues.push(FormIssue::new("instructions", rule));
    }
    if !offer.models.contains(&form.model) {
        issues.push(FormIssue::new("model", FormRule::NotOffered));
    }
    if form.tool_servers.len() > MAX_TOOL_SERVERS {
        issues.push(FormIssue::new("toolServers", FormRule::TooMany));
    }
    for id in &form.tool_servers {
        if !offer.tool_servers.contains(id) {
            issues.push(FormIssue::new(
                format!("toolServers[{id}]"),
                FormRule::NotOffered,
            ));
        }
    }
    for (id, value) in form.tool_bindings.iter().flatten() {
        let rule = if !form.tool_servers.contains(id) || !offer.per_agent_tool_servers.contains(id)
        {
            FormRule::NotOffered
        } else if !is_tool_binding(value) {
            FormRule::Format
        } else {
            continue;
        };
        issues.push(FormIssue::new(format!("toolBindings[{id}]"), rule));
    }
    check_skills(&form.skills, &offer.skills, &mut issues);
    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
}

/// The issues of one skill alone, as the skills catalogue checks each entry when it loads: the rules
/// of a form's skill, at `skills[0]`.
///
/// # Errors
/// Every issue, when the skill breaks a rule.
pub fn check_skill(skill: &CloudAgentSkill, limits: &SkillLimits) -> Result<(), Vec<FormIssue>> {
    let mut issues = Vec::new();
    check_skills(std::slice::from_ref(skill), limits, &mut issues);
    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
}

/// The issues of a form's skills (ADR 0131, amendment 14), each at `skills[<index>]`.
fn check_skills(skills: &[CloudAgentSkill], limits: &SkillLimits, issues: &mut Vec<FormIssue>) {
    if skills.len() > limits.max_skills {
        // Nothing else is read: a list this long is refused whole.
        issues.push(FormIssue::new("skills", FormRule::TooMany));
        return;
    }
    let total = skills
        .iter()
        .fold(0usize, |sum, s| sum.saturating_add(s.size_bytes()));
    if total > limits.max_total_bytes {
        issues.push(FormIssue::new("skills", FormRule::TooLong));
    }
    let mut seen = BTreeSet::new();
    for (i, skill) in skills.iter().enumerate() {
        let at = format!("skills[{i}]");
        if let Some(rule) = skill_name_rule(&skill.name) {
            issues.push(FormIssue::new(format!("{at}.name"), rule));
        } else if !seen.insert(skill.name.as_str()) {
            issues.push(FormIssue::new(format!("{at}.name"), FormRule::Duplicate));
        }
        if let Some(rule) = text_rule(&skill.description, MAX_SKILL_DESCRIPTION_CHARS, true) {
            issues.push(FormIssue::new(format!("{at}.description"), rule));
        }
        let text = if skill.text.trim().is_empty() {
            Some(FormRule::Empty)
        } else if has_control(&skill.text) {
            Some(FormRule::ControlCharacter)
        } else if opens_frontmatter(&skill.text) {
            Some(FormRule::Frontmatter)
        } else {
            None
        };
        if let Some(rule) = text {
            issues.push(FormIssue::new(format!("{at}.text"), rule));
        }
        if skill.files.len() > MAX_SKILL_FILES {
            issues.push(FormIssue::new(format!("{at}.files"), FormRule::TooMany));
        } else {
            for (path, body) in &skill.files {
                if !skill_file_path_ok(path) {
                    issues.push(FormIssue::new(
                        format!("{at}.files[{path}]"),
                        FormRule::Format,
                    ));
                } else if has_control(body) {
                    issues.push(FormIssue::new(
                        format!("{at}.files[{path}]"),
                        FormRule::ControlCharacter,
                    ));
                }
            }
        }
        if skill.size_bytes() > limits.max_skill_bytes {
            issues.push(FormIssue::new(at, FormRule::TooLong));
        }
    }
}

/// Whether `text` holds a control character other than a line break or a tab.
fn has_control(text: &str) -> bool {
    text.chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
}

/// The rule a skill's name breaks, if any: 1 to 64 of `a-z`, `0-9` and `-`, no `-` at either end and
/// no `--`.
fn skill_name_rule(name: &str) -> Option<FormRule> {
    if name.is_empty() {
        Some(FormRule::Empty)
    } else if name.chars().count() > MAX_SKILL_NAME_CHARS {
        Some(FormRule::TooLong)
    } else if name
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
    {
        None
    } else {
        Some(FormRule::Format)
    }
}

/// Whether `path` is a plain path of at most four segments under `references/` or `assets/`: each
/// segment of letters, digits, `.`, `_` and `-`, none opening with a dot.
fn skill_file_path_ok(path: &str) -> bool {
    if path.len() > MAX_SKILL_PATH_BYTES {
        return false;
    }
    let segments: Vec<&str> = path.split('/').collect();
    segments.len() >= 2
        && segments.len() <= MAX_SKILL_PATH_SEGMENTS
        && SKILL_FILE_FOLDERS.contains(&segments[0])
        && segments[1..].iter().all(|s| {
            !s.is_empty()
                && s.len() <= MAX_SKILL_SEGMENT_BYTES
                && !s.starts_with('.')
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        })
}

/// Whether `text` opens a frontmatter block as the agent engine reads one: after an optional
/// U+FEFF, the first line is `---` and only trailing whitespace (a `\r` included).
fn opens_frontmatter(text: &str) -> bool {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let first = text.split('\n').next().unwrap_or("");
    first
        .strip_prefix("---")
        .is_some_and(|rest| rest.trim_end().is_empty())
}

/// The rule a one-line text of at most `max` characters breaks, if any.
pub(crate) fn text_rule(text: &str, max: usize, one_line: bool) -> Option<FormRule> {
    if text.trim().is_empty() {
        Some(FormRule::Empty)
    } else if text.chars().count() > max {
        Some(FormRule::TooLong)
    } else if one_line && text.chars().any(|c| c == '\n' || c == '\r') {
        Some(FormRule::LineBreak)
    } else if text.chars().any(char::is_control) {
        Some(FormRule::ControlCharacter)
    } else {
        None
    }
}

/// Where a cloud agent is, as the person sees it. Closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudAgentState {
    /// Being made, or waking: a message waits for it.
    Starting,
    /// Ready for a message.
    Ready,
    /// Scaled to zero; a message wakes it.
    Sleeping,
    /// Being deleted; its place under the limit is freed once it is gone.
    Deleting,
    /// Blocked for a reason that waiting does not fix. The person can delete it.
    Failed,
}

impl CloudAgentState {
    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            CloudAgentState::Starting => "starting",
            CloudAgentState::Ready => "ready",
            CloudAgentState::Sleeping => "sleeping",
            CloudAgentState::Deleting => "deleting",
            CloudAgentState::Failed => "failed",
        }
    }
}

/// The codes of the cloud-agent procedures (ADR 0131, decision 6). Closed: a client maps each to
/// its words, and decides from the [`class`](Self::class).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudAgentErrorCode {
    /// The deployment has no `cloudAgents` section.
    CloudAgentsOff,
    /// A field breaks its rule.
    CloudAgentInvalid,
    /// The platform refused at the person's limit.
    CloudAgentLimit,
    /// The person's other create or delete held the lock too long.
    CloudAgentBusy,
    /// No such agent of the caller.
    CloudAgentNotFound,
    /// The agent is still starting.
    AgentNotReady,
    /// A share link that is unknown, revoked or forged, all one answer.
    CloudAgentShareNotFound,
    /// The `state` of the GitHub redirect is expired, forged or not the caller's.
    GithubAppState,
    /// GitHub or the platform failed during the exchange of a GitHub App's code.
    GithubAppExchange,
    /// An invitation to a cloud agent that is unknown, expired, revoked or taken, all one answer.
    CloudAgentInvitationNotFound,
    /// The cloud agent has as many open and accepted invitations as it may.
    CloudAgentInvitationLimit,
    /// The cloud agent is of a kind that takes no invitation (a coder).
    CloudAgentNotShareable,
    /// The deployment has no `marketplace.skills` catalogue.
    SkillMarketplaceOff,
    /// The skills catalogue holds no skill of that id.
    SkillMarketplaceItemNotFound,
}

impl CloudAgentErrorCode {
    /// Every code.
    pub const ALL: [CloudAgentErrorCode; 14] = [
        CloudAgentErrorCode::CloudAgentsOff,
        CloudAgentErrorCode::CloudAgentInvalid,
        CloudAgentErrorCode::CloudAgentLimit,
        CloudAgentErrorCode::CloudAgentBusy,
        CloudAgentErrorCode::CloudAgentNotFound,
        CloudAgentErrorCode::AgentNotReady,
        CloudAgentErrorCode::CloudAgentShareNotFound,
        CloudAgentErrorCode::GithubAppState,
        CloudAgentErrorCode::GithubAppExchange,
        CloudAgentErrorCode::CloudAgentInvitationNotFound,
        CloudAgentErrorCode::CloudAgentInvitationLimit,
        CloudAgentErrorCode::CloudAgentNotShareable,
        CloudAgentErrorCode::SkillMarketplaceOff,
        CloudAgentErrorCode::SkillMarketplaceItemNotFound,
    ];

    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            CloudAgentErrorCode::CloudAgentsOff => "cloud_agents_off",
            CloudAgentErrorCode::CloudAgentInvalid => "cloud_agent_invalid",
            CloudAgentErrorCode::CloudAgentLimit => "cloud_agent_limit",
            CloudAgentErrorCode::CloudAgentBusy => "cloud_agent_busy",
            CloudAgentErrorCode::CloudAgentNotFound => "cloud_agent_not_found",
            CloudAgentErrorCode::AgentNotReady => "agent_not_ready",
            CloudAgentErrorCode::CloudAgentShareNotFound => "cloud_agent_share_not_found",
            CloudAgentErrorCode::GithubAppState => "github_app_state",
            CloudAgentErrorCode::GithubAppExchange => "github_app_exchange",
            CloudAgentErrorCode::CloudAgentInvitationNotFound => "cloud_agent_invitation_not_found",
            CloudAgentErrorCode::CloudAgentInvitationLimit => "cloud_agent_invitation_limit",
            CloudAgentErrorCode::CloudAgentNotShareable => "cloud_agent_not_shareable",
            CloudAgentErrorCode::SkillMarketplaceOff => "skill_marketplace_off",
            CloudAgentErrorCode::SkillMarketplaceItemNotFound => "skill_marketplace_item_not_found",
        }
    }

    /// The class a caller decides from.
    pub const fn class(self) -> ErrorClass {
        match self {
            CloudAgentErrorCode::CloudAgentsOff | CloudAgentErrorCode::SkillMarketplaceOff => {
                ErrorClass::Unsupported
            }
            CloudAgentErrorCode::CloudAgentInvalid | CloudAgentErrorCode::GithubAppState => {
                ErrorClass::Invalid
            }
            CloudAgentErrorCode::CloudAgentLimit
            | CloudAgentErrorCode::CloudAgentInvitationLimit
            | CloudAgentErrorCode::CloudAgentNotShareable => ErrorClass::Rejected,
            CloudAgentErrorCode::CloudAgentBusy => ErrorClass::Conflict,
            CloudAgentErrorCode::CloudAgentNotFound
            | CloudAgentErrorCode::CloudAgentShareNotFound
            | CloudAgentErrorCode::CloudAgentInvitationNotFound
            | CloudAgentErrorCode::SkillMarketplaceItemNotFound => ErrorClass::NotFound,
            CloudAgentErrorCode::AgentNotReady | CloudAgentErrorCode::GithubAppExchange => {
                ErrorClass::Transient
            }
        }
    }
}

/// A person's tier, as a source says it: 1 to 64 bytes of `a-z`, `0-9`, `.`, `_` and `-`. The names
/// are a deployment's; none is written in this code.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Tier(String);

/// A text that is not a tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a tier: 1 to 64 of a-z, 0-9, '.', '_' and '-'")]
pub struct BadTier;

impl Tier {
    /// The tier `text` spells.
    ///
    /// # Errors
    ///
    /// [`BadTier`] for any other shape.
    pub fn parse(text: &str) -> Result<Self, BadTier> {
        let ok = !text.is_empty()
            && text.len() <= MAX_TIER_BYTES
            && text.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
            });
        if ok {
            Ok(Tier(text.to_owned()))
        } else {
            Err(BadTier)
        }
    }

    /// The tier as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Tier {
    type Error = BadTier;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        Tier::parse(&text)
    }
}

impl From<Tier> for String {
    fn from(tier: Tier) -> String {
        tier.0
    }
}

/// The optional limit of cloud agents per person, by tier (ADR 0131, decision 4). Built only from a
/// deployment's configuration; a deployment without it has no limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TierLimits {
    table: BTreeMap<Tier, u32>,
    unknown: u32,
}

/// A table with a zero in it: a limit is at least 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a limit is at least 1")]
pub struct ZeroLimit;

impl TierLimits {
    /// The limits of `table`, and `unknown` for a tier the table lacks or no tier at all.
    ///
    /// # Errors
    ///
    /// [`ZeroLimit`] when a number is 0.
    pub fn new(table: BTreeMap<Tier, u32>, unknown: u32) -> Result<Self, ZeroLimit> {
        if unknown == 0 || table.values().any(|n| *n == 0) {
            return Err(ZeroLimit);
        }
        Ok(TierLimits { table, unknown })
    }

    /// The limit of a person of `tier`. A tier the table lacks, or none, gets the `unknown` limit
    /// (fail closed).
    pub fn limit_for(&self, tier: Option<&Tier>) -> u32 {
        tier.and_then(|t| self.table.get(t))
            .copied()
            .unwrap_or(self.unknown)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn offer() -> CloudAgentOffer {
        CloudAgentOffer {
            kinds: [CloudAgentKind::Folder].into(),
            models: ["m1".to_owned()].into(),
            tool_servers: ["websearch".to_owned()].into(),
            per_agent_tool_servers: Default::default(),
            skills: SkillLimits::default(),
        }
    }

    fn form() -> CloudAgentForm {
        CloudAgentForm {
            kind: CloudAgentKind::Folder,
            title: "Trip planner".to_owned(),
            description: "Plans a trip".to_owned(),
            instructions: "You plan trips.\n\nAsk first.".to_owned(),
            model: "m1".to_owned(),
            tool_servers: ["websearch".to_owned()].into(),
            skills: Vec::new(),
            role: None,
            tool_bindings: None,
            removed_github_call: IgnoredKey,
        }
    }

    fn skill(name: &str) -> CloudAgentSkill {
        CloudAgentSkill {
            name: name.to_owned(),
            description: "Plans a trip step by step.".to_owned(),
            text: "# Steps\n\n1. Ask where.\n".to_owned(),
            files: BTreeMap::new(),
        }
    }

    fn rules(f: &CloudAgentForm) -> Vec<(String, FormRule)> {
        check_form(f, &offer())
            .err()
            .unwrap_or_default()
            .into_iter()
            .map(|i| (i.field, i.rule))
            .collect()
    }

    #[test]
    fn a_sound_form_passes() {
        assert_eq!(check_form(&form(), &offer()), Ok(()));
    }

    #[test]
    fn each_rule_names_its_field() {
        type Change = fn(&mut CloudAgentForm);
        let cases: [(Change, &str, FormRule); 12] = [
            (
                |f| f.kind = CloudAgentKind::Coder,
                "kind",
                FormRule::NotOffered,
            ),
            (|f| f.title = "  ".into(), "title", FormRule::Empty),
            (|f| f.title = "x".repeat(81), "title", FormRule::TooLong),
            (
                |f| f.title = "a\u{7}b".into(),
                "title",
                FormRule::ControlCharacter,
            ),
            (
                |f| f.description = "one\ntwo".into(),
                "description",
                FormRule::LineBreak,
            ),
            (
                |f| f.description = "x".repeat(161),
                "description",
                FormRule::TooLong,
            ),
            (
                |f| f.instructions = "\n\n".into(),
                "instructions",
                FormRule::Empty,
            ),
            (
                |f| f.instructions = "x".repeat(MAX_INSTRUCTIONS_BYTES + 1),
                "instructions",
                FormRule::TooLong,
            ),
            (
                |f| f.instructions = "a\u{0}b".into(),
                "instructions",
                FormRule::ControlCharacter,
            ),
            (|f| f.model = "other".into(), "model", FormRule::NotOffered),
            (
                |f| {
                    f.tool_servers.insert("mine".into());
                },
                "toolServers[mine]",
                FormRule::NotOffered,
            ),
            (
                |f| f.tool_servers = (0..9).map(|i| format!("s{i}")).collect(),
                "toolServers",
                FormRule::TooMany,
            ),
        ];
        for (change, field, rule) in cases {
            let mut f = form();
            change(&mut f);
            let got = rules(&f);
            assert!(
                got.contains(&(field.to_owned(), rule)),
                "{field} {rule:?} in {got:?}"
            );
        }
    }

    #[test]
    fn a_binding_is_one_path_segment_of_a_chosen_per_agent_server() {
        let mut offer = offer();
        offer.tool_servers.insert("documents".to_owned());
        offer.per_agent_tool_servers.insert("documents".to_owned());
        let with = |server: &str, value: &str| {
            let mut f = form();
            f.tool_servers.insert("documents".to_owned());
            f.tool_bindings = Some([(server.to_owned(), value.to_owned())].into());
            f
        };
        for good in ["c", "01J9ZK_col-7", &"x".repeat(MAX_TOOL_BINDING_BYTES)] {
            let f = with("documents", good);
            assert_eq!(check_form(&f, &offer), Ok(()), "{good}");
            assert_eq!(f.tool_binding("documents"), Some(good));
        }
        for bad in [
            "",
            ".",
            "..",
            "a/b",
            "a%2Fb",
            "a?b",
            "a#b",
            "a b",
            "a\nb",
            "\u{e9}",
            &"x".repeat(MAX_TOOL_BINDING_BYTES + 1),
        ] {
            let f = with("documents", bad);
            let issue = FormIssue::new("toolBindings[documents]".to_owned(), FormRule::Format);
            assert_eq!(check_form(&f, &offer), Err(vec![issue]), "{bad:?}");
            // and a row written by hand is no address either
            assert_eq!(f.tool_binding("documents"), None, "{bad:?}");
        }
        // a server with one address for everybody, and one the agent does not have
        for server in ["websearch", "other"] {
            let issue = FormIssue::new(format!("toolBindings[{server}]"), FormRule::NotOffered);
            assert_eq!(check_form(&with(server, "c"), &offer), Err(vec![issue]));
        }
    }

    #[test]
    fn an_edit_that_names_no_binding_keeps_it_and_one_that_drops_the_server_drops_it() {
        let mut current = form();
        current.tool_servers.insert("documents".to_owned());
        current.tool_bindings = Some([("documents".to_owned(), "col-1".to_owned())].into());

        let mut old_client = current.clone();
        old_client.tool_bindings = None;
        let kept = old_client.over(&current).normalized();
        assert_eq!(kept.tool_binding("documents"), Some("col-1"));

        let dropped = form().over(&current).normalized();
        assert_eq!(dropped.tool_bindings, None);

        let mut cleared = current.clone();
        cleared.tool_bindings = Some(BTreeMap::new());
        assert_eq!(cleared.over(&current).normalized().tool_bindings, None);

        // a form that holds none writes no key: a replica that predates the field reads the row
        let text = serde_json::to_string(&form().normalized()).unwrap();
        assert!(!text.contains("toolBindings"), "{text}");
    }

    #[test]
    fn instructions_that_open_a_frontmatter_block_are_refused() {
        for text in [
            "---\ntools: [x]\n---\nhi",
            "\u{feff}---\ntools: [x]\n---\nhi",
            "---\r\ntools: [x]\r\n---\r\nhi",
            "---  \t\ntools: [x]\n---\nhi",
            "---",
        ] {
            let mut f = form();
            f.instructions = text.into();
            assert_eq!(
                rules(&f),
                [("instructions".to_owned(), FormRule::Frontmatter)],
                "{text:?}"
            );
        }
        assert_eq!(FormRule::Frontmatter.as_str(), "frontmatter");
    }

    #[test]
    fn instructions_that_only_look_like_frontmatter_pass() {
        for text in [
            "You help.\n\n---\n\nThen ask.",
            "----\nrule",
            " ---\nrule",
            "\n---\nrule",
            "--- x\nrule",
            "\u{feff}\u{feff}---\nrule",
        ] {
            let mut f = form();
            f.instructions = text.into();
            assert_eq!(check_form(&f, &offer()), Ok(()), "{text:?}");
        }
    }

    #[test]
    fn every_issue_is_reported_at_once() {
        let mut f = form();
        f.title.clear();
        f.model = "other".into();
        assert_eq!(rules(&f).len(), 2);
    }

    #[test]
    fn the_instructions_keep_their_lines_and_tabs() {
        let mut f = form();
        f.instructions = "a\r\n\tb\n".into();
        assert_eq!(check_form(&f, &offer()), Ok(()));
    }

    #[test]
    fn an_id_has_one_shape() {
        let owner = "0123456789abcdef01234567";
        let id = CloudAgentId::new(owner, "a1b2c3").unwrap();
        assert_eq!(id.as_str(), "k-0123456789abcdef01234567-a1b2c3");
        assert_eq!(id.as_str().len(), 33);
        assert_eq!(id.owner(), owner);
        for bad in [
            "",
            "k-",
            "coder-0123456789abcdef01234567",
            "k-0123456789abcdef0123456-a1b2c3",
            "k-0123456789ABCDEF01234567-a1b2c3",
            "k-0123456789abcdef01234567-A1b2c3",
            "k-0123456789abcdef01234567-a1b2c",
            "k-0123456789abcdef01234567-a1b2c3d",
            "x-0123456789abcdef01234567-a1b2c3",
        ] {
            assert_eq!(CloudAgentId::parse(bad), Err(BadCloudAgentId), "{bad}");
        }
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(serde_json::from_str::<CloudAgentId>(&json).unwrap(), id);
        assert!(serde_json::from_str::<CloudAgentId>("\"k-x\"").is_err());
    }

    #[test]
    fn a_tier_has_one_shape() {
        assert!(Tier::parse("tier-1.a_b").is_ok());
        for bad in ["", "Upper", "a b", "a/b", &"x".repeat(65)] {
            assert_eq!(Tier::parse(bad), Err(BadTier), "{bad:?}");
        }
    }

    #[test]
    fn an_unknown_tier_or_none_gets_the_unknown_limit() {
        let a = Tier::parse("a").unwrap();
        let b = Tier::parse("b").unwrap();
        let limits = TierLimits::new([(a.clone(), 3), (b.clone(), 7)].into(), 1).unwrap();
        assert_eq!(limits.limit_for(Some(&a)), 3);
        assert_eq!(limits.limit_for(Some(&b)), 7);
        assert_eq!(limits.limit_for(Some(&Tier::parse("c").unwrap())), 1);
        assert_eq!(limits.limit_for(None), 1);
        assert_eq!(TierLimits::new(BTreeMap::new(), 0), Err(ZeroLimit));
        assert_eq!(TierLimits::new([(a, 0)].into(), 1), Err(ZeroLimit));
    }

    #[test]
    fn every_code_has_its_spelling_and_class() {
        let spelled: BTreeSet<&str> = CloudAgentErrorCode::ALL
            .iter()
            .map(|c| c.as_str())
            .collect();
        assert_eq!(spelled.len(), CloudAgentErrorCode::ALL.len());
        assert_eq!(
            CloudAgentErrorCode::CloudAgentLimit.class(),
            ErrorClass::Rejected
        );
        assert_eq!(
            CloudAgentErrorCode::AgentNotReady.class(),
            ErrorClass::Transient
        );
        assert_eq!(
            CloudAgentErrorCode::CloudAgentBusy.class(),
            ErrorClass::Conflict
        );
        for code in CloudAgentErrorCode::ALL {
            let json = serde_json::to_string(&code).unwrap();
            assert_eq!(json, format!("\"{}\"", code.as_str()));
        }
    }

    #[test]
    fn a_form_refuses_a_member_it_does_not_know() {
        let json = serde_json::json!({
            "kind": "folder", "title": "t", "description": "d", "instructions": "i",
            "model": "m1", "toolServers": [], "secret": "x"
        });
        assert!(serde_json::from_value::<CloudAgentForm>(json).is_err());
    }

    fn with_skills(skills: Vec<CloudAgentSkill>) -> CloudAgentForm {
        let mut f = form();
        f.skills = skills;
        f
    }

    #[test]
    fn a_form_with_skills_passes_and_a_form_without_the_member_still_reads() {
        let f = with_skills(vec![skill("trip-planner"), skill("a1")]);
        assert_eq!(check_form(&f, &offer()), Ok(()));
        // an old client's body has no `skills`: it is none
        let json = serde_json::json!({
            "kind": "folder", "title": "t", "description": "d", "instructions": "i",
            "model": "m1", "toolServers": []
        });
        let f: CloudAgentForm = serde_json::from_value(json).unwrap();
        assert!(f.skills.is_empty());
    }

    #[test]
    fn a_skill_name_follows_the_agent_skills_rules() {
        for ok in ["a", "trip-planner", "x1-y2", &"a".repeat(64)] {
            assert_eq!(
                check_form(&with_skills(vec![skill(ok)]), &offer()),
                Ok(()),
                "{ok}"
            );
        }
        for (bad, rule) in [
            ("", FormRule::Empty),
            ("Trip", FormRule::Format),
            ("-trip", FormRule::Format),
            ("trip-", FormRule::Format),
            ("trip--planner", FormRule::Format),
            ("trip planner", FormRule::Format),
            ("trip_planner", FormRule::Format),
            ("../x", FormRule::Format),
            ("tr\u{ef}p", FormRule::Format),
            (&"a".repeat(65), FormRule::TooLong),
        ] {
            assert_eq!(
                rules(&with_skills(vec![skill(bad)])),
                [("skills[0].name".to_owned(), rule)],
                "{bad:?}"
            );
        }
    }

    #[test]
    fn two_skills_may_not_share_a_name() {
        let f = with_skills(vec![skill("a"), skill("b"), skill("a")]);
        assert_eq!(
            rules(&f),
            [("skills[2].name".to_owned(), FormRule::Duplicate)]
        );
    }

    #[test]
    fn a_skill_description_is_one_line_of_at_most_1024_characters() {
        let cases: [(String, FormRule); 4] = [
            ("  ".into(), FormRule::Empty),
            ("a\nb".into(), FormRule::LineBreak),
            ("x".repeat(1025), FormRule::TooLong),
            ("a\u{7}b".into(), FormRule::ControlCharacter),
        ];
        for (text, rule) in cases {
            let mut s = skill("a");
            s.description = text;
            assert_eq!(
                rules(&with_skills(vec![s])),
                [("skills[0].description".to_owned(), rule)]
            );
        }
        let mut s = skill("a");
        s.description = "x".repeat(1024);
        assert_eq!(check_form(&with_skills(vec![s]), &offer()), Ok(()));
    }

    #[test]
    fn a_skill_text_may_not_open_a_frontmatter_block_so_it_sets_no_tools_and_no_model() {
        for text in [
            "---\nallowed-tools: Bash\n---\nhi",
            "---\nmodel: other\n---\nhi",
            "---\ntools: [x]\n---\nhi",
            "\u{feff}---\r\ntools: [x]\r\n---\r\nhi",
        ] {
            let mut s = skill("a");
            s.text = text.into();
            assert_eq!(
                rules(&with_skills(vec![s])),
                [("skills[0].text".to_owned(), FormRule::Frontmatter)],
                "{text:?}"
            );
        }
        let mut s = skill("a");
        s.text = "Use it.\n\n---\n\nThen stop.".into();
        assert_eq!(check_form(&with_skills(vec![s]), &offer()), Ok(()));
    }

    #[test]
    fn a_skill_text_is_not_empty_and_has_no_control_character() {
        let mut s = skill("a");
        s.text = "\n ".into();
        assert_eq!(
            rules(&with_skills(vec![s])),
            [("skills[0].text".to_owned(), FormRule::Empty)]
        );
        let mut s = skill("a");
        s.text = "a\u{0}b".into();
        assert_eq!(
            rules(&with_skills(vec![s])),
            [("skills[0].text".to_owned(), FormRule::ControlCharacter)]
        );
    }

    #[test]
    fn a_skill_over_the_size_limit_is_refused_and_the_limit_is_configurable() {
        let mut big = skill("a");
        big.text = "x".repeat(DEFAULT_MAX_SKILL_BYTES + 1);
        assert_eq!(
            rules(&with_skills(vec![big.clone()])),
            [("skills[0]".to_owned(), FormRule::TooLong)]
        );
        // the files count too
        let mut s = skill("a");
        s.text = "x".repeat(DEFAULT_MAX_SKILL_BYTES - 10);
        s.files.insert("references/a.md".into(), "y".repeat(100));
        assert_eq!(
            rules(&with_skills(vec![s])),
            [("skills[0]".to_owned(), FormRule::TooLong)]
        );
        let mut roomy = offer();
        roomy.skills.max_skill_bytes = DEFAULT_MAX_SKILL_BYTES * 2;
        roomy.skills.max_total_bytes = DEFAULT_MAX_SKILL_BYTES * 4;
        assert_eq!(check_form(&with_skills(vec![big]), &roomy), Ok(()));
        let mut tight = offer();
        tight.skills.max_skill_bytes = 10;
        let mut s = skill("a");
        s.description = "d".into();
        s.text = "x".repeat(11);
        assert_eq!(
            check_form(&with_skills(vec![s]), &tight)
                .unwrap_err()
                .iter()
                .map(|i| (i.field.as_str(), i.rule))
                .collect::<Vec<_>>(),
            [("skills[0]", FormRule::TooLong)]
        );
    }

    #[test]
    fn more_than_1000_skills_are_refused_and_1000_pass() {
        let many = |n: usize| -> Vec<CloudAgentSkill> {
            (0..n)
                .map(|i| {
                    let mut s = skill(&format!("s{i}"));
                    s.text = "x".into();
                    s.description = "d".into();
                    s
                })
                .collect()
        };
        assert_eq!(MAX_SKILLS, 1000);
        assert_eq!(check_form(&with_skills(many(1000)), &offer()), Ok(()));
        assert_eq!(
            rules(&with_skills(many(1001))),
            [("skills".to_owned(), FormRule::TooMany)]
        );
    }

    #[test]
    fn all_the_skills_together_have_a_limit_too() {
        let mut o = offer();
        o.skills.max_total_bytes = 100;
        let mut a = skill("a");
        a.description = "d".into();
        a.text = "x".repeat(60);
        let mut b = a.clone();
        b.name = "b".into();
        assert_eq!(
            check_form(&with_skills(vec![a, b]), &o)
                .unwrap_err()
                .iter()
                .map(|i| (i.field.as_str(), i.rule))
                .collect::<Vec<_>>(),
            [("skills", FormRule::TooLong)]
        );
    }

    #[test]
    fn a_skill_file_sits_under_references_or_assets_with_a_plain_path() {
        for ok in ["references/api.md", "assets/a/b.txt", "references/x-1_2.v3"] {
            let mut s = skill("a");
            s.files.insert(ok.into(), "text".into());
            assert_eq!(check_form(&with_skills(vec![s]), &offer()), Ok(()), "{ok}");
        }
        for bad in [
            "SKILL.md",
            "references",
            "references/",
            "/etc/passwd",
            "references/../SKILL.md",
            "references//a",
            "references/./a",
            "scripts/run.sh",
            "other/a.md",
            "references/a\\b",
            "references/.hidden",
            "references/a/b/c/d/e.md",
        ] {
            let mut s = skill("a");
            s.files.insert(bad.into(), "text".into());
            assert_eq!(
                rules(&with_skills(vec![s])),
                [(format!("skills[0].files[{bad}]"), FormRule::Format)],
                "{bad}"
            );
        }
        let mut s = skill("a");
        s.files.insert("references/a.md".into(), "a\u{0}".into());
        assert_eq!(
            rules(&with_skills(vec![s])),
            [(
                "skills[0].files[references/a.md]".to_owned(),
                FormRule::ControlCharacter
            )]
        );
        let mut s = skill("a");
        for i in 0..=MAX_SKILL_FILES {
            s.files.insert(format!("references/f{i}.md"), "t".into());
        }
        assert_eq!(
            rules(&with_skills(vec![s])),
            [("skills[0].files".to_owned(), FormRule::TooMany)]
        );
    }

    #[test]
    fn a_skill_renders_as_a_skill_md_the_engine_reads() {
        let mut s = skill("trip-planner");
        s.description = "Use when: planning \"a\" trip\\".into();
        let md = s.skill_md();
        assert!(md.starts_with("---\nname: trip-planner\ndescription: \"Use when: planning \\\"a\\\" trip\\\\\"\n---\n\n# Steps"));
        assert_eq!(s.path(), "skills/trip-planner/SKILL.md");
    }

    #[test]
    fn a_member_sees_a_skills_name_and_description_only() {
        let mut s = skill("a");
        s.files.insert("references/a.md".into(), "secret".into());
        let summary = s.summary();
        assert_eq!(summary.name, "a");
        assert_eq!(summary.description, s.description);
        let json = serde_json::to_string(&summary).unwrap();
        assert!(
            !json.contains("Steps") && !json.contains("secret"),
            "{json}"
        );
    }

    #[test]
    fn the_wire_form_of_a_skill_refuses_a_member_it_does_not_know() {
        let json = serde_json::json!({
            "name": "a", "description": "d", "text": "t", "tools": ["x"]
        });
        assert!(serde_json::from_value::<CloudAgentSkill>(json).is_err());
        let json = serde_json::json!({"name": "a", "description": "d", "text": "t"});
        assert!(
            serde_json::from_value::<CloudAgentSkill>(json)
                .unwrap()
                .files
                .is_empty()
        );
    }
}
