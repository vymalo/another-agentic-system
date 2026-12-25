//! A tool call that waits for the person's yes, and the person's answer (`approvals/v1`, ADR 0135,
//! `docs/api/approvals-v1.md`).
//!
//! The names start with `ToolApproval`, never `Approval`: [`HandoffApproval`](crate::HandoffApproval)
//! is a team's step and stays apart.
//!
//! This module holds the two events of the log and the bounds they keep, and none of it does I/O:
//!
//! * [`ToolApprovalAsked`] (`tool_approval_asked`): the agent holds a call, and says which one, what
//!   it asks and with which arguments;
//! * [`ToolApprovalAnswered`] (`tool_approval_answered`): the decision, and who gave it (the
//!   person, or the permission mode that answered for them: the log never says a person pressed
//!   what a mode answered).
//!
//! Every value is **checked at the door and refused as a whole** when it breaks a bound (fail
//! closed, as [`QuestionsAskedData::from_value`](crate::QuestionsAskedData::from_value) does): a
//! cut value would show the person something other than what runs. This slice has no producer: the
//! types and the kinds are readable everywhere first, so that a reader that ships before a writer
//! does not meet a kind it cannot read.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The media type of the data part that carries an ask over A2A: the JSON of [`ToolApprovalAsked`],
/// beside the words of an `input-required` status.
pub const TOOL_APPROVAL_MEDIA_TYPE: &str = "application/vnd.vymalo.approval+json";

/// The media type of the data part that carries the answer over A2A: `{callId, decision}`, the only
/// part of a message on the task that waits.
pub const TOOL_APPROVAL_ANSWER_MEDIA_TYPE: &str = "application/vnd.vymalo.approval-answer+json";

/// The most characters of a call's id or a tool's name (one line).
pub const MAX_TOOL_APPROVAL_ID_CHARS: usize = 128;

/// The most bytes of the question an agent shows beside the call.
pub const MAX_TOOL_APPROVAL_QUESTION_BYTES: usize = 4096;

/// The most bytes of the arguments' JSON (16 KiB).
pub const MAX_TOOL_APPROVAL_ARGUMENT_BYTES: usize = 16 * 1024;

/// The most characters of the reason a refusal gives.
pub const MAX_TOOL_APPROVAL_REASON_CHARS: usize = 500;

/// Why a value is not read as an approval's event.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ToolApprovalRefused {
    /// The value is not of this contract (wrong shape, a member of another type).
    #[error("the value is not a tool approval: {0}")]
    NotAnApproval(String),
    /// The value breaks a bound; the text names the member, never its content.
    #[error("the tool approval breaks a bound: {0}")]
    Broken(String),
}

/// `tool_approval_asked`: the agent holds one tool call until the person decides.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolApprovalAsked {
    /// The call the agent waits on: what the answer names, and what a redelivery of the ask is
    /// told apart by.
    pub call_id: String,
    /// The tool's name.
    pub tool: String,
    /// What the agent asks, in words (the text an old client shows as the status).
    pub question: String,
    /// What the call runs with, as the engine reports it. Absent when the agent sent none, or when
    /// the application does not record step input (`drop_step_io`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Map<String, Value>>,
    /// The arguments were cut, or are missing for a call that has some: they are not what runs, and
    /// a client disables Allow or says so.
    #[serde(default)]
    pub arguments_cut: bool,
    /// The run the call belongs to, as the agent names it, so a client that follows the run does
    /// not have to find it in the log. Absent when the agent names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// When the agent refuses the call by itself if nobody has answered. Absent when it waits as
    /// long as it takes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<jiff::Timestamp>,
}

// The arguments are JSON read from text, and a JSON number cannot be NaN, so equality is
// reflexive (the same argument `QuestionsAskedData` makes for its set).
impl Eq for ToolApprovalAsked {}

impl ToolApprovalAsked {
    /// Builds an ask and checks it.
    ///
    /// # Errors
    /// [`ToolApprovalRefused::Broken`] when a bound is broken.
    pub fn new(
        call_id: impl Into<String>,
        tool: impl Into<String>,
        question: impl Into<String>,
        arguments: Option<Map<String, Value>>,
        arguments_cut: bool,
    ) -> Result<Self, ToolApprovalRefused> {
        let asked = Self {
            call_id: call_id.into(),
            tool: tool.into(),
            question: question.into(),
            arguments,
            arguments_cut,
            run: None,
            expires_at: None,
        };
        asked.check()?;
        Ok(asked)
    }

    /// The same ask, naming the run the call belongs to.
    ///
    /// # Errors
    /// [`ToolApprovalRefused::Broken`] when the run is over a bound.
    pub fn with_run(mut self, run: impl Into<String>) -> Result<Self, ToolApprovalRefused> {
        self.run = Some(run.into());
        self.check()?;
        Ok(self)
    }

    /// The same ask, with the time the agent stops waiting.
    #[must_use]
    pub fn with_expiry(mut self, at: jiff::Timestamp) -> Self {
        self.expires_at = Some(at);
        self
    }

    /// Reads an ask an adapter was sent (the JSON of the event's `data`) and checks it. One that
    /// does not parse or breaks a bound is refused as a whole: the status's words stay the only
    /// ask (fail closed).
    ///
    /// # Errors
    /// [`ToolApprovalRefused`] for a value that does not parse or breaks a bound.
    pub fn from_value(value: &Value) -> Result<Self, ToolApprovalRefused> {
        let asked: Self = serde_json::from_value(value.clone())
            .map_err(|e| ToolApprovalRefused::NotAnApproval(e.to_string()))?;
        asked.check()?;
        Ok(asked)
    }

    /// Whether the ask holds its bounds, for the door of the core (whatever adapter sent it).
    ///
    /// # Errors
    /// [`ToolApprovalRefused::Broken`] naming the member that breaks one.
    pub fn check(&self) -> Result<(), ToolApprovalRefused> {
        one_line_id("callId", &self.call_id)?;
        one_line_id("tool", &self.tool)?;
        if let Some(run) = &self.run {
            one_line_id("run", run)?;
        }
        if self.question.len() > MAX_TOOL_APPROVAL_QUESTION_BYTES {
            return Err(broken("question is over 4096 bytes"));
        }
        if let Some(arguments) = &self.arguments {
            // a map of strings and JSON values always serialises
            let size = serde_json::to_string(arguments).map_or(usize::MAX, |s| s.len());
            if size > MAX_TOOL_APPROVAL_ARGUMENT_BYTES {
                return Err(broken("arguments are over 16 KiB"));
            }
        }
        Ok(())
    }
}

/// What the person (or a mode) decided.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolApprovalDecision {
    /// Run the call.
    Allow,
    /// Do not run it. The reason is optional: a refusal needs none, and the run goes on.
    Refuse {
        /// Why, in the person's words (at most 500 characters).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
}

/// Who gave the decision. Each has its own spelling, so that the log never says a person pressed what a
/// permission mode answered for them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolApprovalBy {
    /// The person, by hand.
    Person,
    /// The permission mode that answered for the person (its name, as the engine spells it).
    Mode(String),
    /// Nobody: the time to answer ran out, and the call was refused. Never an allow.
    Expiry,
}

/// `tool_approval_answered`: the decision on a held call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolApprovalAnswered {
    /// The call the answer is for ([`ToolApprovalAsked::call_id`]).
    pub call_id: String,
    /// Allow or refuse.
    pub decision: ToolApprovalDecision,
    /// Who decided.
    pub by: ToolApprovalBy,
}

impl ToolApprovalAnswered {
    /// Builds an answer and checks it.
    ///
    /// # Errors
    /// [`ToolApprovalRefused::Broken`] when a bound is broken.
    pub fn new(
        call_id: impl Into<String>,
        decision: ToolApprovalDecision,
        by: ToolApprovalBy,
    ) -> Result<Self, ToolApprovalRefused> {
        let answered = Self {
            call_id: call_id.into(),
            decision,
            by,
        };
        answered.check()?;
        Ok(answered)
    }

    /// Reads an answer from the JSON of an event's `data` and checks it.
    ///
    /// # Errors
    /// [`ToolApprovalRefused`] for a value that does not parse or breaks a bound.
    pub fn from_value(value: &Value) -> Result<Self, ToolApprovalRefused> {
        let answered: Self = serde_json::from_value(value.clone())
            .map_err(|e| ToolApprovalRefused::NotAnApproval(e.to_string()))?;
        answered.check()?;
        Ok(answered)
    }

    /// Whether the answer holds its bounds.
    ///
    /// # Errors
    /// [`ToolApprovalRefused::Broken`] naming the member that breaks one.
    pub fn check(&self) -> Result<(), ToolApprovalRefused> {
        one_line_id("callId", &self.call_id)?;
        if let ToolApprovalDecision::Refuse {
            reason: Some(reason),
        } = &self.decision
            && reason.chars().count() > MAX_TOOL_APPROVAL_REASON_CHARS
        {
            return Err(broken("reason is over 500 characters"));
        }
        if let ToolApprovalBy::Mode(mode) = &self.by {
            one_line_id("by", mode)?;
        }
        Ok(())
    }
}

/// What a job knows of the approvals of its agent's run (`job.approval`): the one call that waits
/// for the person, and the last one that was answered. The core's rule that an answer counts once
/// reads this, inside the commit's version check, so two devices and a retry cannot run a call
/// twice and the loser can be told who answered.
///
/// Belongs to the job: [`Job::next`](crate::Job::next) forgets it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ApprovalLedger {
    /// The call the agent waits on, from its ask until the answer, a cancel, or the end of the
    /// task. While it is set, a message or a steer is refused (409): text is never read as an
    /// approval once the client showed the ask as one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
    /// The call answered last in this job, and who answered it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answered: Option<AnsweredCall>,
    /// How many calls this job has held: what the timer of one is told apart from the next's by.
    #[serde(skip_serializing_if = "is_zero")]
    pub asks: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// A call that was answered, and by whom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnsweredCall {
    /// The call.
    pub call_id: String,
    /// Who answered it.
    pub by: ToolApprovalBy,
}

impl ApprovalLedger {
    /// Whether the ledger says nothing (it is then left out of the stored job).
    pub fn is_empty(&self) -> bool {
        self.open.is_none() && self.answered.is_none() && self.asks == 0
    }

    /// Forgets the call that waits (the answer is kept: it is what a late press is told).
    pub fn close(&mut self) {
        self.open = None;
    }
}

fn broken(why: &str) -> ToolApprovalRefused {
    ToolApprovalRefused::Broken(why.to_owned())
}

/// An id or a name: not empty, one line, at most 128 characters. The text names the member only.
fn one_line_id(member: &str, value: &str) -> Result<(), ToolApprovalRefused> {
    if value.is_empty() {
        return Err(ToolApprovalRefused::Broken(format!("{member} is empty")));
    }
    if value.chars().count() > MAX_TOOL_APPROVAL_ID_CHARS {
        return Err(ToolApprovalRefused::Broken(format!(
            "{member} is over 128 characters"
        )));
    }
    if value.chars().any(char::is_control) {
        return Err(ToolApprovalRefused::Broken(format!(
            "{member} is not one line"
        )));
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use serde_json::json;

    use super::*;

    fn ask() -> ToolApprovalAsked {
        ToolApprovalAsked::new(
            "call-1",
            "write_file",
            "Write notes.md?",
            Some(
                json!({"path": "notes.md"})
                    .as_object()
                    .cloned()
                    .unwrap_or_default(),
            ),
            false,
        )
        .unwrap()
    }

    #[test]
    fn an_ask_has_the_camel_case_shape_and_omits_what_is_absent() {
        assert_eq!(
            serde_json::to_value(ask()).unwrap(),
            json!({
                "callId": "call-1", "tool": "write_file", "question": "Write notes.md?",
                "arguments": {"path": "notes.md"}, "argumentsCut": false
            })
        );
        let bare = ToolApprovalAsked::new("c", "t", "q", None, true).unwrap();
        assert_eq!(
            serde_json::to_value(&bare).unwrap(),
            json!({"callId": "c", "tool": "t", "question": "q", "argumentsCut": true})
        );
    }

    #[test]
    fn an_ask_reads_back_and_a_missing_flag_is_not_cut() {
        let value = serde_json::to_value(ask()).unwrap();
        assert_eq!(ToolApprovalAsked::from_value(&value).unwrap(), ask());
        let read = ToolApprovalAsked::from_value(&json!({
            "callId": "c", "tool": "t", "question": "q"
        }))
        .unwrap();
        assert!(!read.arguments_cut);
        assert_eq!(read.arguments, None);
    }

    #[test]
    fn a_value_of_another_shape_is_refused() {
        assert!(matches!(
            ToolApprovalAsked::from_value(&json!({"callId": 7})),
            Err(ToolApprovalRefused::NotAnApproval(_))
        ));
        assert!(matches!(
            ToolApprovalAsked::from_value(
                &json!({"callId": "c", "tool": "t", "question": "q", "arguments": [1]})
            ),
            Err(ToolApprovalRefused::NotAnApproval(_))
        ));
    }

    #[test]
    fn the_id_and_the_tool_are_one_line_of_at_most_128_characters() {
        let at = |s: &str| ToolApprovalAsked::new(s, "t", "q", None, false).is_ok();
        assert!(at(&"a".repeat(128)));
        assert!(at(&"é".repeat(128)), "characters, not bytes");
        assert!(!at(&"a".repeat(129)));
        assert!(!at(""));
        assert!(!at("two\nlines"));
        assert!(!at("tab\there"));
        let tool = |s: &str| ToolApprovalAsked::new("c", s, "q", None, false).is_ok();
        assert!(tool(&"t".repeat(128)));
        assert!(!tool(&"t".repeat(129)));
        assert!(!tool(""));
        assert!(!tool("a\rb"));
    }

    #[test]
    fn the_question_is_at_most_4096_bytes() {
        let q = |n: usize| ToolApprovalAsked::new("c", "t", "q".repeat(n), None, false).is_ok();
        assert!(q(4096));
        assert!(!q(4097));
        // bytes, not characters: 2049 two-byte characters are 4098 bytes
        assert!(ToolApprovalAsked::new("c", "t", "é".repeat(2049), None, false).is_err());
    }

    #[test]
    fn the_arguments_are_at_most_16_kib_of_json() {
        let with = |n: usize| {
            let mut m = Map::new();
            m.insert("k".to_owned(), Value::String("x".repeat(n)));
            ToolApprovalAsked::new("c", "t", "q", Some(m), false)
        };
        // {"k":"…"} is 8 bytes around the text
        assert!(with(MAX_TOOL_APPROVAL_ARGUMENT_BYTES - 8).is_ok());
        assert!(with(MAX_TOOL_APPROVAL_ARGUMENT_BYTES - 7).is_err());
    }

    #[test]
    fn an_over_bound_ask_is_refused_when_read_from_a_value() {
        let value = json!({"callId": "c".repeat(129), "tool": "t", "question": "q"});
        assert!(matches!(
            ToolApprovalAsked::from_value(&value),
            Err(ToolApprovalRefused::Broken(_))
        ));
    }

    #[test]
    fn the_refusal_never_repeats_the_value() {
        let secret = "s3cret\nvalue";
        let err = ToolApprovalAsked::new(secret, "t", "q", None, false).unwrap_err();
        assert!(!err.to_string().contains("s3cret"), "{err}");
    }

    #[test]
    fn an_answer_has_the_tagged_shape_and_a_mode_is_not_a_person() {
        let by_hand =
            ToolApprovalAnswered::new("c", ToolApprovalDecision::Allow, ToolApprovalBy::Person)
                .unwrap();
        assert_eq!(
            serde_json::to_value(&by_hand).unwrap(),
            json!({"callId": "c", "decision": {"type": "allow"}, "by": "person"})
        );
        let by_mode = ToolApprovalAnswered::new(
            "c",
            ToolApprovalDecision::Refuse {
                reason: Some("not now".into()),
            },
            ToolApprovalBy::Mode("plan".into()),
        )
        .unwrap();
        let value = serde_json::to_value(&by_mode).unwrap();
        assert_eq!(
            value,
            json!({
                "callId": "c",
                "decision": {"type": "refuse", "reason": "not now"},
                "by": {"mode": "plan"}
            })
        );
        assert_ne!(
            serde_json::to_value(ToolApprovalBy::Person).unwrap(),
            serde_json::to_value(ToolApprovalBy::Mode("person".into())).unwrap()
        );
        assert_eq!(ToolApprovalAnswered::from_value(&value).unwrap(), by_mode);
    }

    #[test]
    fn a_refusal_needs_no_reason() {
        let refused = ToolApprovalAnswered::new(
            "c",
            ToolApprovalDecision::Refuse { reason: None },
            ToolApprovalBy::Person,
        )
        .unwrap();
        let value = serde_json::to_value(&refused).unwrap();
        assert_eq!(value["decision"], json!({"type": "refuse"}));
        assert_eq!(ToolApprovalAnswered::from_value(&value).unwrap(), refused);
    }

    #[test]
    fn the_reason_is_at_most_500_characters() {
        let with = |n: usize, c: char| {
            ToolApprovalAnswered::new(
                "c",
                ToolApprovalDecision::Refuse {
                    reason: Some(c.to_string().repeat(n)),
                },
                ToolApprovalBy::Person,
            )
            .is_ok()
        };
        assert!(with(500, 'a'));
        assert!(with(500, 'é'), "characters, not bytes");
        assert!(!with(501, 'a'));
    }

    #[test]
    fn an_answer_names_a_call_and_a_mode_of_one_line() {
        let answer = |id: &str, by: ToolApprovalBy| {
            ToolApprovalAnswered::new(id, ToolApprovalDecision::Allow, by).is_ok()
        };
        assert!(!answer("", ToolApprovalBy::Person));
        assert!(!answer(&"a".repeat(129), ToolApprovalBy::Person));
        assert!(!answer("c", ToolApprovalBy::Mode(String::new())));
        assert!(!answer("c", ToolApprovalBy::Mode("a\nb".into())));
        assert!(answer("c", ToolApprovalBy::Mode("acceptEdits".into())));
    }
}
