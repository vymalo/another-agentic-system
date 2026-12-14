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
/// The longest tier, in bytes.
pub const MAX_TIER_BYTES: usize = 64;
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
    fn new(field: impl Into<String>, rule: FormRule) -> Self {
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
    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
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
fn text_rule(text: &str, max: usize, one_line: bool) -> Option<FormRule> {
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
}

impl CloudAgentErrorCode {
    /// Every code.
    pub const ALL: [CloudAgentErrorCode; 9] = [
        CloudAgentErrorCode::CloudAgentsOff,
        CloudAgentErrorCode::CloudAgentInvalid,
        CloudAgentErrorCode::CloudAgentLimit,
        CloudAgentErrorCode::CloudAgentBusy,
        CloudAgentErrorCode::CloudAgentNotFound,
        CloudAgentErrorCode::AgentNotReady,
        CloudAgentErrorCode::CloudAgentShareNotFound,
        CloudAgentErrorCode::GithubAppState,
        CloudAgentErrorCode::GithubAppExchange,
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
        }
    }

    /// The class a caller decides from.
    pub const fn class(self) -> ErrorClass {
        match self {
            CloudAgentErrorCode::CloudAgentsOff => ErrorClass::Unsupported,
            CloudAgentErrorCode::CloudAgentInvalid | CloudAgentErrorCode::GithubAppState => {
                ErrorClass::Invalid
            }
            CloudAgentErrorCode::CloudAgentLimit => ErrorClass::Rejected,
            CloudAgentErrorCode::CloudAgentBusy => ErrorClass::Conflict,
            CloudAgentErrorCode::CloudAgentNotFound
            | CloudAgentErrorCode::CloudAgentShareNotFound => ErrorClass::NotFound,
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
}
