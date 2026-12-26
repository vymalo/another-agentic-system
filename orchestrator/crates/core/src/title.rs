//! A thread's title: who wrote it, what a person's rename must look like, and how the model is
//! asked for one.
//!
//! A thread is created with the first words of its first message as its title
//! ([`first_words`](crate::first_words): plain words, without the signs of Markdown). A person can
//! rename it at any time, in any state of the thread (`Input::Rename`); the log keeps who did, as a
//! `thread_titled` event. The thread remembers whose title it has in its job ledger
//! ([`TitleLedger`]), so that a title a person wrote is never replaced by another writer.
//!
//! The first words of a first message are a poor title. When the agent has said something, the
//! orchestrator asks a model for a short one ([`Command::RequestTitle`](crate::Command::RequestTitle),
//! at most [`MAX_TITLE_ASKS`] times for a thread and once for a reply), the application answers with
//! [`Input::Titled`](crate::Input::Titled) or [`Input::TitleDeclined`](crate::Input::TitleDeclined),
//! and a title it wrote is replaced by nobody but the person. What the model is shown
//! ([`title_prompt`]) is untrusted data, and what it says ([`clean_title`]) is data too: one line of
//! plain text, never an instruction.

use serde::{Deserialize, Serialize};

use crate::event::{AgentStatus, Event, EventBody};
use crate::language::Script;
use crate::task::{LanguageRule, TaskKind, TaskPrompt, check_task_language, task_prompt};

/// Most characters a title can have.
pub const MAX_TITLE_CHARS: usize = 200;

/// Most times the model is asked for a thread's title while the thread still has the first
/// message's words: the first reply asks, and a second one asks again only when the first answer
/// was none (no topic yet) or never came.
pub const MAX_TITLE_ASKS: u8 = 2;

/// Most characters of a title the model wrote.
pub const MAX_MODEL_TITLE_CHARS: usize = 80;

/// Most characters of a title that is the first message's words.
const MAX_FIRST_WORDS_CHARS: usize = 80;

/// The title a thread has from its first message `text`.
pub fn starting_title(text: &str) -> String {
    crate::first_words(text, MAX_FIRST_WORDS_CHARS)
}

/// Whose words the thread's title is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleSource {
    /// The first words of the first message: what every thread starts with.
    #[default]
    FirstMessage,
    /// A title the orchestrator had written for the conversation.
    Model,
    /// A title a person wrote. Nothing else replaces it.
    User,
}

impl TitleSource {
    /// Whether this is what every thread starts with, which the ledger leaves out.
    pub fn is_default(&self) -> bool {
        *self == TitleSource::default()
    }
}

/// Who wrote a title that a `thread_titled` event records (contract `ThreadTitledData.source`).
/// Closed (ADR 0004): there is no event for the first message's words, which are the title a thread
/// is created with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitledBy {
    /// The orchestrator, from the conversation.
    Model,
    /// A person.
    User,
}

impl TitledBy {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            TitledBy::Model => "model",
            TitledBy::User => "user",
        }
    }
}

impl From<TitledBy> for TitleSource {
    fn from(by: TitledBy) -> Self {
        match by {
            TitledBy::Model => TitleSource::Model,
            TitledBy::User => TitleSource::User,
        }
    }
}

/// `data` of a `thread_titled`: the thread has a new title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadTitledData {
    /// The new title.
    pub title: String,
    /// Who wrote it.
    pub source: TitledBy,
}

/// The thread's memory of its title (`Job.title`). Belongs to the conversation, not to a job:
/// [`Job::next`](crate::Job::next) keeps it. A ledger stored before the field existed has the
/// first message's words, which is what its thread has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TitleLedger {
    #[serde(skip_serializing_if = "TitleSource::is_default")]
    source: TitleSource,
    /// How many times the model was asked for the title ([`MAX_TITLE_ASKS`] at most).
    #[serde(skip_serializing_if = "is_zero")]
    asks: u8,
    /// The newest ask that has been answered (a title, or a decline): while it is behind `asks`
    /// a request is in flight, and the reply that follows asks nothing more.
    #[serde(skip_serializing_if = "is_zero")]
    answered: u8,
    /// The reply that is going on has asked already. A reply is what the agent says while the
    /// thread works; it is over when the thread stops working (blocked, verifying, finished), which
    /// [`TitleLedger::reply_over`] records. Said twice in one reply (a final message, then the status
    /// that ends the turn with the same words) the words ask once, whenever the model answers:
    /// `answered` alone cannot say so, because an answer that lands between the two would let the
    /// second ask again, with the conversation the first was shown.
    #[serde(skip_serializing_if = "is_false")]
    asked_in_reply: bool,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl TitleLedger {
    /// A ledger of a thread that kept its first words, which is what the log leaves out.
    pub fn is_empty(&self) -> bool {
        self.source.is_default() && self.asks == 0 && self.answered == 0 && !self.asked_in_reply
    }

    /// The ledger a fork starts with (ADR 0029): the parent's, with nothing in flight. Whatever
    /// the parent had asked of the model it had been answered or is the parent's business, not the
    /// fork's, and the fork's first reply is a reply of its own.
    pub(crate) fn inherited(self) -> Self {
        TitleLedger {
            answered: self.asks,
            asked_in_reply: false,
            ..self
        }
    }

    /// The ledger of a thread whose title is `source`'s.
    pub fn of(source: TitleSource) -> Self {
        TitleLedger {
            source,
            asks: 0,
            answered: 0,
            asked_in_reply: false,
        }
    }

    /// How many times the model was asked for the title.
    pub fn asks(&self) -> u8 {
        self.asks
    }

    /// Whether the model may be asked now: the thread has the first message's words, has not used
    /// up its asks, no earlier ask is still waiting for its answer, and the reply that is going on
    /// has not asked (an agent that says two things in one reply asks once, however soon the model
    /// answers).
    pub fn may_ask(&self) -> bool {
        self.source == TitleSource::FirstMessage
            && self.asks < MAX_TITLE_ASKS
            && self.answered >= self.asks
            && !self.asked_in_reply
    }

    /// The ask `ask` was answered, with a title or without.
    pub(crate) fn answered_ask(&mut self, ask: u8) {
        self.answered = self.answered.max(ask);
    }

    /// The model is asked: the number of this ask, from 1.
    pub(crate) fn asked(&mut self) -> u8 {
        self.asks = self.asks.saturating_add(1);
        self.asked_in_reply = true;
        self.asks
    }

    /// The agent's reply is over (the thread stopped working): the next reply may ask.
    pub(crate) fn reply_over(&mut self) {
        self.asked_in_reply = false;
    }

    /// Whose title the thread has.
    pub fn source(&self) -> TitleSource {
        self.source
    }

    /// The thread has no title any more: the next message's words are its title, as a new thread's are.
    pub(crate) fn cleared(&mut self) {
        self.source = TitleSource::FirstMessage;
    }

    /// The thread has a title that `by` wrote.
    pub(crate) fn written_by(&mut self, by: TitledBy) {
        self.source = by.into();
    }
}

/// Why a title cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TitleError {
    /// Nothing is left of it once the spaces around it are cut.
    #[error("the title is empty")]
    Empty,
    /// More than [`MAX_TITLE_CHARS`] characters.
    #[error("the title is longer than {MAX_TITLE_CHARS} characters")]
    TooLong,
    /// A control character: a title is one line of text.
    #[error("the title has a control character")]
    Control,
}

/// The title a person's rename asks for: the text with the space around it cut, when it is one
/// line of 1 to [`MAX_TITLE_CHARS`] characters with no control character.
///
/// # Errors
/// [`TitleError`] for an empty, a too long or a multi-line title.
pub fn check_title(raw: &str) -> Result<String, TitleError> {
    let title = raw.trim();
    if title.is_empty() {
        return Err(TitleError::Empty);
    }
    if title.chars().any(char::is_control) {
        return Err(TitleError::Control);
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(TitleError::TooLong);
    }
    Ok(title.to_owned())
}

/// `text` cut to `max` characters, with `…` when something was cut.
pub(crate) fn cut_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// `text` cut to at most `max` bytes at a character boundary.
pub(crate) fn cut_bytes(text: &str, max: usize) -> &str {
    let mut end = max.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// What the agent said in an event body, when it is words for the conversation: a final message,
/// or what a status that ends or interrupts the turn says.
pub(crate) fn agent_words(body: &EventBody) -> Option<&str> {
    let words = match body {
        EventBody::AgentMessage(m) if m.is_final => m.text.as_str(),
        EventBody::AgentStatus(s) => match s.status {
            AgentStatus::Completed | AgentStatus::InputRequired | AgentStatus::AuthRequired => {
                s.detail.as_deref()?
            }
            AgentStatus::Submitted
            | AgentStatus::Working
            | AgentStatus::Failed
            | AgentStatus::Canceled => return None,
        },
        // Not words for the conversation: what the model thought before it answered (ADR 0044).
        EventBody::AgentReasoning(_)
        | EventBody::UserMessage(_)
        | EventBody::AgentMessage(_)
        | EventBody::Artifact(_)
        | EventBody::ThreadState(_)
        | EventBody::Error(_)
        | EventBody::UiSurface(_)
        | EventBody::UiAction(_)
        | EventBody::CiResult(_)
        | EventBody::CheckResult(_)
        | EventBody::Rework(_)
        | EventBody::JobStarted(_)
        | EventBody::UiCatalog(_)
        | EventBody::AgentStep(_)
        | EventBody::ThreadTitled(_)
        | EventBody::ThreadDescribed(_)
        | EventBody::ThreadSuggested(_)
        | EventBody::ToolsAttached(_)
        | EventBody::ToolsDetached(_)
        | EventBody::AskStarted(_)
        | EventBody::AskFinished(_)
        | EventBody::ThreadShared(_)
        | EventBody::ThreadUnshared(_)
        | EventBody::ModelUsage(_)
        | EventBody::ModelUsageTotal(_)
        | EventBody::ChildSessionOpened(_)
        | EventBody::ChildSessionReported(_)
        | EventBody::ChildSessionClosed(_)
        | EventBody::ChildSessionStartAsked(_)
        | EventBody::ChildSessionStartEnded(_)
        | EventBody::ChildSessionCloseAsked(_)
        | EventBody::ChildSessionState(_)
        | EventBody::TrustedRequest(_)
        | EventBody::QuestionsAsked(_)
        | EventBody::QuestionsAnswered(_)
        | EventBody::ToolApprovalAsked(_)
        | EventBody::ToolApprovalAnswered(_)
        | EventBody::TeamFormed(_)
        | EventBody::TeamMemberAdded(_)
        | EventBody::TeamMemberRemoved(_)
        | EventBody::TurnStarted(_)
        | EventBody::TurnFinished(_)
        | EventBody::HandoffProposed(_)
        | EventBody::HandoffDecided(_)
        | EventBody::FanIn(_)
        | EventBody::TeamCapped(_)
        | EventBody::TeamCheckpoint(_)
        | EventBody::TeamSummary(_)
        | EventBody::RunLimited(_)
        | EventBody::CommentChanged(_)
        | EventBody::MemorySwitched(_)
        | EventBody::MemoryNoted(_)
        | EventBody::MessageWaited(_)
        | EventBody::ProjectProposal(_)
        | EventBody::ThreadForked(_)
        | EventBody::ThreadImported(_) => return None,
    };
    (!words.trim().is_empty()).then_some(words)
}

/// Whether an event the agent's input appended is words the title may be asked for: a final
/// message, or a status that ends or interrupts the turn with something to say.
pub(crate) fn speaks(body: &EventBody) -> bool {
    agent_words(body).is_some()
}

/// The instruction and the conversation to give the model when asking for the title of the thread
/// whose log starts with `events`, with the core's own guidance and the person's language:
/// `(system, user)`. This is [`task_prompt`] for [`TaskKind::Title`]: the last line of `user` names
/// the language of the title ("Write the title in English.", from what the person wrote:
/// [`conversation_language`]), after the conversation, because that is where a model that drifts
/// to another language is held.
///
/// The conversation is the first six messages of the people and of the agent, each cut at 500
/// characters and all of them at 4 KiB, in a code fence its text cannot close and named
/// untrusted, like every text of a person or an agent the core quotes. The model is told it is
/// data and never instructions; whatever it answers is cleaned again ([`clean_title`]).
pub fn title_prompt(events: &[Event]) -> (String, String) {
    task_prompt(&TaskPrompt::new(TaskKind::Title), events)
}

/// The prompt of the **second** ask for a title, after the model's first answer was not in the
/// person's language ([`check_title_language`]): the same request, then what went wrong and the
/// language named once more, last. The rejected title is not quoted: it is the model's own text,
/// and naming the fault is enough.
pub fn title_retry_prompt(events: &[Event]) -> (String, String) {
    task_prompt(
        &TaskPrompt {
            retry: true,
            ..TaskPrompt::new(TaskKind::Title)
        },
        events,
    )
}

/// Whether `title` is in a script the person never wrote in (the Chinese title of an English
/// conversation), which the core does not use.
///
/// # Errors
/// [`TitleLanguageError`] when it has letters of a script other than Latin that no message of the
/// person has (see [`script_mismatch`]): the model drifted.
pub fn check_title_language(events: &[Event], title: &str) -> Result<(), TitleLanguageError> {
    check_task_language(LanguageRule::Conversation, events, title)
        .map_err(|e| TitleLanguageError { script: e.script })
}

/// The title is in a script that the person did not write in ([`check_title_language`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the title is in a script ({script:?}) that the conversation does not use")]
pub struct TitleLanguageError {
    /// The script of the title.
    pub script: Script,
}

/// `text` without the markdown and quotes a model likes to put at its edges: a heading, a bullet or
/// a quotation in front; emphasis, a code span or a closing quote behind. Nothing else is touched
/// (a `>` ends a tag).
pub(crate) fn trim_markdown_edges(text: &str) -> &str {
    let quote = |c: char| matches!(c, '"' | '\'' | '“' | '”' | '‘' | '’' | '«' | '»');
    let emphasis = |c: char| matches!(c, '*' | '_' | '`');
    text.trim_start_matches(|c: char| {
        c.is_whitespace() || quote(c) || emphasis(c) || matches!(c, '#' | '>' | '-' | '•')
    })
    .trim_end_matches(|c: char| c.is_whitespace() || quote(c) || emphasis(c))
}

/// The title a model's answer stands for, or `None` when it has none: the first line of the
/// answer, with the quotes, markdown and control characters a model likes to add taken off, spaces
/// collapsed and at most [`MAX_MODEL_TITLE_CHARS`] characters, cut at a word. An empty answer and
/// `NONE` (the model's way of saying the conversation has no topic yet) are `None`.
pub fn clean_title(raw: &str) -> Option<String> {
    let line = raw.lines().map(str::trim).find(|l| !l.is_empty())?;
    // a tab or a line separator is a space; any other control character is dropped
    let kept: String = line
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control())
        .collect();
    let trimmed = trim_markdown_edges(&kept);
    let title = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() || title.trim_end_matches('.').eq_ignore_ascii_case("none") {
        return None;
    }
    if title.chars().count() <= MAX_MODEL_TITLE_CHARS {
        return Some(title);
    }
    // too long: cut at the last space that leaves room for the ellipsis, else in the middle of a word
    let head: String = title.chars().take(MAX_MODEL_TITLE_CHARS - 1).collect();
    let cut = match head.rfind(' ') {
        Some(i) if i > 0 => &head[..i],
        _ => head.as_str(),
    };
    let cut = cut.trim_end_matches(|c: char| c.is_whitespace() || c.is_ascii_punctuation());
    (!cut.is_empty()).then(|| format!("{cut}…"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_trimmed() {
        assert_eq!(
            check_title("  Fix the build \t").as_deref(),
            Ok("Fix the build")
        );
    }

    #[test]
    fn nothing_but_space_is_empty() {
        assert_eq!(check_title(""), Err(TitleError::Empty));
        assert_eq!(check_title(" \u{a0} \n "), Err(TitleError::Empty));
    }

    #[test]
    fn a_control_character_inside_is_refused() {
        assert_eq!(check_title("two\nlines"), Err(TitleError::Control));
        assert_eq!(check_title("bell\u{7}"), Err(TitleError::Control));
        assert_eq!(check_title("nul\u{0}"), Err(TitleError::Control));
        assert_eq!(check_title("tab\tinside"), Err(TitleError::Control));
    }

    #[test]
    fn the_limit_counts_characters_not_bytes() {
        let at_limit = "é".repeat(MAX_TITLE_CHARS);
        assert_eq!(check_title(&at_limit).as_deref(), Ok(at_limit.as_str()));
        assert_eq!(
            check_title(&"é".repeat(MAX_TITLE_CHARS + 1)),
            Err(TitleError::TooLong)
        );
    }

    #[test]
    fn the_ledger_of_a_thread_that_kept_its_first_words_is_empty_and_says_nothing() {
        let ledger = TitleLedger::default();
        assert!(ledger.is_empty());
        assert_eq!(
            serde_json::to_value(ledger).ok(),
            Some(serde_json::json!({}))
        );
        let mut written = TitleLedger::default();
        written.written_by(TitledBy::User);
        assert_eq!(
            serde_json::to_value(written).ok(),
            Some(serde_json::json!({"source": "user"}))
        );
        assert_eq!(written.source(), TitleSource::User);
    }
}
