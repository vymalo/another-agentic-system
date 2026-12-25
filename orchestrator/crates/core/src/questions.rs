//! Question sets an agent asks the person, and the answers (`questions/v1`, ADR 0129,
//! `docs/api/questions-v1.md`).
//!
//! The types, the limits and the checks are the crate `adam-questions` of adam-rs (pure: serde and
//! nothing else), so that every implementation checks the same rules with the same codes. This
//! module holds what the orchestrator decides on top of them, and none of it does I/O:
//!
//! * the two events of the log, [`QuestionsAskedData`] (`questions_asked`: the agent paused with a
//!   set) and [`QuestionsAnsweredData`] (`questions_answered`: the person's answer, once it was
//!   checked and sent);
//! * the set an adapter reads from an agent's status ([`QuestionsAskedData::from_value`]), which is
//!   checked with the crate and **fails closed**: a set that breaks a rule is refused as a whole;
//! * the set of one `text` question that stands for an `input_required` with no set
//!   ([`text_set`]), so that a client has one renderer;
//! * the words that go to the agent beside the data part ([`answer_text`]);
//! * the set for a client that does not read an option's `code` ([`without_code`]).
//!
//! A file's media type and the thread's files are I/O: the application checks the answer with
//! [`adam_questions::validate_answers_with`] before anything is written.

use adam_questions::{Answers, Kind, QuestionSet, Spec, limits};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub use adam_questions::{
    ANSWER_MEDIA_TYPE as QUESTIONS_ANSWER_MEDIA_TYPE, AnswerCode, AnswerError, FileLookup,
    SET_MEDIA_TYPE as QUESTIONS_SET_MEDIA_TYPE, validate_answers_with,
};
/// The types of the contract, as the crate has them.
pub use adam_questions::{Answers as QuestionAnswers, QuestionSet as QuestionsSet};

/// The id of the one question of the set that stands for an `input_required` with no set
/// (`docs/api/questions-v1/2-answers-and-helpers.md`, section 8).
pub const TEXT_QUESTION_ID: &str = "answer";

/// What the person's words are called when the agent asked with no set.
const TEXT_PROMPT: &str = "Your answer";

/// Why a set is not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QuestionsRefused {
    /// The data part is not a set of this contract (wrong shape, an unknown kind, a member a kind
    /// does not take).
    #[error("the data part is not a question set: {0}")]
    NotASet(String),
    /// The set breaks a rule of its own (a limit, an id, a bound).
    #[error("the question set breaks a rule: {0}")]
    Broken(String),
}

/// `questions_asked`: the agent paused with a question set. The set is **data**: the client draws
/// it, the agent never does, and nothing in it is a secret.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionsAskedData {
    /// The set's id, the agent's: what an answer names.
    pub ask_id: String,
    /// The set, as the crate types it.
    pub set: QuestionSet,
}

// A set holds no floating-point number that could be NaN: a JSON number cannot be one, and the
// members that carry a number are decimal strings (section 3), so equality is reflexive.
impl Eq for QuestionsAskedData {}

impl QuestionsAskedData {
    /// Reads the set an agent sent (the JSON of the data part of
    /// [`QUESTIONS_SET_MEDIA_TYPE`]) and checks it with the crate. An `explore` is dropped from
    /// every option: this build starts no helper from a question, and the contract drops an explore
    /// it cannot offer (section 9, fail closed).
    ///
    /// # Errors
    /// [`QuestionsRefused`] for a set that does not parse or breaks a rule; the adapter then shows
    /// the status's words as one text question.
    pub fn from_value(value: &Value) -> Result<Self, QuestionsRefused> {
        if value.to_string().len() > limits::MAX_SET_BYTES {
            return Err(QuestionsRefused::Broken(
                "the set is over 64 KiB".to_owned(),
            ));
        }
        let mut set: QuestionSet = serde_json::from_value(value.clone())
            .map_err(|e| QuestionsRefused::NotASet(e.to_string()))?;
        for question in &mut set.questions {
            match &mut question.spec {
                Spec::Single { options } | Spec::Multiple { options, .. } => {
                    for option in options {
                        option.explore = None;
                    }
                }
                Spec::Text { .. } | Spec::Number { .. } | Spec::Date { .. } | Spec::File { .. } => {
                }
            }
        }
        set.validate()
            .map_err(|e| QuestionsRefused::Broken(e.to_string()))?;
        Ok(Self {
            ask_id: set.ask_id.clone(),
            set,
        })
    }

    /// Whether the set still holds the rules, for the door of the core (whatever adapter sent it).
    pub fn check(&self) -> Result<(), QuestionsRefused> {
        if self.ask_id != self.set.ask_id {
            return Err(QuestionsRefused::Broken(
                "askId is not the set's askId".to_owned(),
            ));
        }
        self.set
            .validate()
            .map_err(|e| QuestionsRefused::Broken(e.to_string()))
    }
}

/// How a set ended (`questions_answered.outcome`). Closed (ADR 0004).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerOutcome {
    /// One entry a question.
    Answered,
    /// Not now: the person skipped the whole set.
    Skipped,
    /// The person sent the set back to dig deeper on an option.
    Investigate,
}

impl AnswerOutcome {
    /// The outcome an answer states.
    pub fn of(answers: &Answers) -> Self {
        if answers.skipped == Some(true) {
            AnswerOutcome::Skipped
        } else if answers.investigate.is_some() {
            AnswerOutcome::Investigate
        } else {
            AnswerOutcome::Answered
        }
    }

    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            AnswerOutcome::Answered => "answered",
            AnswerOutcome::Skipped => "skipped",
            AnswerOutcome::Investigate => "investigate",
        }
    }
}

/// `questions_answered`: the person answered a set, and the answer passed the checks and was sent
/// to the agent. Written once, in the same commit as the message that carries the answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionsAnsweredData {
    /// The set that was answered.
    pub ask_id: String,
    /// How it ended.
    pub outcome: AnswerOutcome,
    /// The answer, as the person sent it.
    pub answers: Answers,
}

// As for [`QuestionsAskedData`]: the answer holds strings and JSON values read from a document.
impl Eq for QuestionsAnsweredData {}

impl QuestionsAnsweredData {
    /// The record of `answers`.
    pub fn of(answers: &Answers) -> Self {
        Self {
            ask_id: answers.ask_id.clone(),
            outcome: AnswerOutcome::of(answers),
            answers: answers.clone(),
        }
    }

    /// The answer in a data part's own form (`{askId, answers | skipped | investigate}`).
    pub fn value(&self) -> Value {
        serde_json::to_value(&self.answers).unwrap_or(Value::Null)
    }

    /// Reads the answer a data part of [`QUESTIONS_ANSWER_MEDIA_TYPE`] holds. `None` for a value
    /// that is not an answer's shape.
    pub fn from_data(value: &Value) -> Option<Self> {
        serde_json::from_value::<Answers>(value.clone())
            .ok()
            .map(|answers| Self::of(&answers))
    }
}

/// The set of one required `text` question that stands for an `input_required` with no set (or with
/// a set that broke a rule): the agent's words are its `intro`, and the answer goes back as text.
/// `ask_id` is the id of the interrupt, so one answer is for one pause. `None` only if `ask_id` is
/// not a valid id.
pub fn text_set(ask_id: &str, words: Option<&str>) -> Option<QuestionSet> {
    let mut set = json!({
        "v": limits::VERSION,
        "askId": ask_id,
        "questions": [{
            "id": TEXT_QUESTION_ID,
            "kind": "text",
            "prompt": TEXT_PROMPT,
            "multiline": true,
        }],
    });
    if let Some(words) = words.map(str::trim).filter(|w| !w.is_empty()) {
        set["intro"] = Value::String(cut(words, limits::MAX_MARKDOWN_BYTES));
    }
    let set: QuestionSet = serde_json::from_value(set).ok()?;
    set.validate().ok()?;
    Some(set)
}

/// Whether `set` is the one [`text_set`] makes: an answer to it goes back to the agent as text.
pub fn is_text_set(set: &QuestionSet) -> bool {
    matches!(
        set.questions.as_slice(),
        [q] if q.id == TEXT_QUESTION_ID && q.spec.kind() == Kind::Text
    ) && set.title.is_none()
}

/// `set` for a client that does not read an option's `code`: each code is moved into its question's
/// `description` (Markdown), under the label of its option, so that the person still sees it before
/// the options. Such a client refuses a set with a member it does not know. `None` when no option
/// has a code: the set is then the same for every client.
///
/// A description has a limit of its own. A code that no longer fits is replaced by words that say
/// so, and by nothing when the words do not fit either: the set keeps the rules of the contract.
pub fn without_code(set: &QuestionSet) -> Option<QuestionSet> {
    let mut set = set.clone();
    let mut moved = false;
    for question in &mut set.questions {
        let (Spec::Single { options } | Spec::Multiple { options, .. }) = &mut question.spec else {
            continue;
        };
        for option in options {
            let Some(code) = option.code.take() else {
                continue;
            };
            moved = true;
            let words = question.description.get_or_insert_default();
            let gap = if words.is_empty() { "" } else { "\n\n" };
            let block = format!("{gap}{}", code_block(&option.label, &code));
            let note = format!("{gap}{}: the code is too long to show here.", option.label);
            if let Some(fits) = [block, note]
                .into_iter()
                .find(|more| words.len() + more.len() <= limits::MAX_MARKDOWN_BYTES)
            {
                words.push_str(&fits);
            }
        }
        // an empty description is not a description
        question.description = question.description.take().filter(|d| !d.is_empty());
    }
    moved.then_some(set)
}

/// `code` as a fenced block under `label`. The fence is longer than any run of backticks inside, so
/// that the code cannot end its own block.
fn code_block(label: &str, code: &str) -> String {
    let inside = code.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(3.max(inside + 1));
    format!("{label}:\n\n{fence}\n{}\n{fence}", code.trim_end())
}

/// `text` cut to `max` bytes on a character boundary.
fn cut(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

/// The words that go to the agent beside the answer's data part: each question with what was
/// chosen or written, the person's notes, and what was skipped. For a log and for a model that
/// reads text only (section 6). The set says what an option is called; an id the set does not know
/// is said as it is (the checks have refused such an answer already).
pub fn answer_text(set: &QuestionSet, answers: &Answers) -> String {
    if answers.skipped == Some(true) {
        return "The person chose Not now: they answered none of the questions. Go on without \
                the answers."
            .to_owned();
    }
    let mut out = String::new();
    if let Some(dig) = &answers.investigate {
        out.push_str(&format!(
            "The person asks you to dig deeper into option {} of question {} before they answer.\n",
            dig.option, dig.question
        ));
    }
    if let Some(title) = &set.title {
        out.push_str(&format!("Answers to \"{title}\":\n"));
    }
    for (n, question) in set.questions.iter().enumerate() {
        let line = match answers.answers.iter().find(|a| a.id == question.id) {
            None => "skipped".to_owned(),
            Some(a) if a.skipped == Some(true) => "skipped".to_owned(),
            Some(a) => {
                let mut said: Vec<String> = Vec::new();
                for choice in a.choices.iter().flatten() {
                    let label = question
                        .options()
                        .iter()
                        .find(|o| &o.id == choice)
                        .map_or(choice.as_str(), |o| o.label.as_str());
                    said.push(label.to_owned());
                }
                if let Some(other) = &a.other {
                    said.push(format!("Other: {other}"));
                }
                if let Some(value) = &a.value {
                    said.push(match &question.spec {
                        Spec::Number {
                            unit: Some(unit), ..
                        } => format!("{value} {unit}"),
                        _ => value.clone(),
                    });
                }
                if let Some(files) = &a.files {
                    said.push(format!("{} file(s)", files.len()));
                }
                let mut line = said.join(", ");
                if let Some(note) = &a.description {
                    line.push_str(&format!(" (note: {note})"));
                }
                line
            }
        };
        out.push_str(&format!("{}. {}: {line}\n", n + 1, question.prompt));
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn set_json() -> Value {
        json!({
            "v": 1, "askId": "ask-1", "title": "Before I book",
            "questions": [
                {"id": "venue", "kind": "single", "prompt": "Which venue?", "options": [
                    {"id": "a", "label": "Ilomba", "explore": {"mode": "spike", "agent": "x", "brief": "b"}},
                    {"id": "b", "label": "Framotel"}]},
                {"id": "budget", "kind": "number", "prompt": "Budget", "unit": "EUR", "required": false},
            ]
        })
    }

    #[test]
    fn a_set_is_read_with_the_crate_and_an_explore_is_dropped() {
        let read = QuestionsAskedData::from_value(&set_json()).unwrap();
        assert_eq!(read.ask_id, "ask-1");
        assert!(
            read.set.questions[0]
                .options()
                .iter()
                .all(|o| o.explore.is_none())
        );
        assert!(read.check().is_ok());
    }

    /// [`set_json`] with a `code` on each option of its first question.
    fn coded(first: &str, second: &str) -> QuestionSet {
        let mut set = set_json();
        set["questions"][0]["options"][0]["code"] = json!(first);
        set["questions"][0]["options"][1]["code"] = json!(second);
        QuestionsAskedData::from_value(&set).unwrap().set
    }

    #[test]
    fn a_set_with_no_code_is_the_same_for_every_client() {
        let set = QuestionsAskedData::from_value(&set_json()).unwrap().set;
        assert_eq!(without_code(&set), None);
    }

    #[test]
    fn a_client_that_does_not_read_code_sees_it_in_the_description() {
        let set = coded("let a = 1;\n", "```\nfenced\n```");
        let plain = without_code(&set).unwrap();
        assert!(plain.validate().is_ok());
        assert_eq!(
            plain.questions[0].description.as_deref(),
            Some("Ilomba:\n\n```\nlet a = 1;\n```\n\nFramotel:\n\n````\n```\nfenced\n```\n````")
        );
        assert!(
            plain.questions[0]
                .options()
                .iter()
                .all(|o| o.code.is_none())
        );
        // the question with no options is as it was, and so is the set itself
        assert_eq!(plain.questions[1], set.questions[1]);
        assert!(set.questions[0].options()[0].code.is_some());
    }

    #[test]
    fn a_code_too_long_for_the_description_is_said_in_words() {
        let set = coded(&"a".repeat(limits::MAX_CODE_BYTES), "let b = 2;");
        let plain = without_code(&set).unwrap();
        assert!(plain.validate().is_ok());
        assert_eq!(
            plain.questions[0].description.as_deref(),
            Some("Ilomba: the code is too long to show here.\n\nFramotel:\n\n```\nlet b = 2;\n```")
        );
    }

    #[test]
    fn a_full_description_keeps_its_limit() {
        let mut set = set_json();
        set["questions"][0]["description"] = json!("d".repeat(limits::MAX_MARKDOWN_BYTES));
        set["questions"][0]["options"][0]["code"] = json!("let a = 1;");
        let set = QuestionsAskedData::from_value(&set).unwrap().set;
        let plain = without_code(&set).unwrap();
        assert!(plain.validate().is_ok());
        assert_eq!(plain.questions[0].description, set.questions[0].description);
    }

    #[test]
    fn a_set_that_breaks_a_rule_is_refused() {
        let mut set = set_json();
        set["v"] = json!(2);
        assert!(QuestionsAskedData::from_value(&set).is_err());
        let mut set = set_json();
        set["questions"][0]["kind"] = json!("ranking");
        assert!(matches!(
            QuestionsAskedData::from_value(&set),
            Err(QuestionsRefused::NotASet(_))
        ));
        let mut set = set_json();
        set["questions"] = json!([]);
        assert!(matches!(
            QuestionsAskedData::from_value(&set),
            Err(QuestionsRefused::Broken(_))
        ));
    }

    #[test]
    fn an_input_required_with_no_set_is_one_text_question() {
        let set = text_set("int-7", Some("What is the branch?")).unwrap();
        assert_eq!(set.ask_id, "int-7");
        assert_eq!(set.intro.as_deref(), Some("What is the branch?"));
        assert!(is_text_set(&set));
        let long = "é".repeat(5000);
        let set = text_set("int-7", Some(&long)).unwrap();
        assert!(set.intro.unwrap().len() <= limits::MAX_MARKDOWN_BYTES);
        assert!(text_set("not valid!", None).is_none());
        let real = QuestionsAskedData::from_value(&set_json()).unwrap().set;
        assert!(!is_text_set(&real));
    }

    #[test]
    fn the_outcome_is_what_the_answer_says() {
        let answered: Answers =
            serde_json::from_value(json!({"askId": "a", "answers": []})).unwrap();
        let skipped: Answers =
            serde_json::from_value(json!({"askId": "a", "skipped": true})).unwrap();
        let dig: Answers = serde_json::from_value(
            json!({"askId": "a", "investigate": {"question": "q", "option": "o"}}),
        )
        .unwrap();
        assert_eq!(AnswerOutcome::of(&answered), AnswerOutcome::Answered);
        assert_eq!(AnswerOutcome::of(&skipped), AnswerOutcome::Skipped);
        assert_eq!(AnswerOutcome::of(&dig), AnswerOutcome::Investigate);
        let record = QuestionsAnsweredData::of(&skipped);
        assert_eq!(
            QuestionsAnsweredData::from_data(&record.value()).unwrap(),
            record
        );
    }

    #[test]
    fn the_words_for_the_agent_name_the_labels_the_notes_and_what_was_skipped() {
        let set = QuestionsAskedData::from_value(&set_json()).unwrap().set;
        let answers: Answers = serde_json::from_value(json!({
            "askId": "ask-1",
            "answers": [
                {"id": "venue", "choices": ["b"], "description": "closer"},
                {"id": "budget", "skipped": true}
            ]
        }))
        .unwrap();
        assert_eq!(
            answer_text(&set, &answers),
            "Answers to \"Before I book\":\n1. Which venue?: Framotel (note: closer)\n2. Budget: skipped"
        );
        let not_now: Answers =
            serde_json::from_value(json!({"askId": "ask-1", "skipped": true})).unwrap();
        assert!(answer_text(&set, &not_now).contains("Not now"));
    }
}
