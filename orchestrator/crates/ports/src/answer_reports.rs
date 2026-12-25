//! The reports on an answer: a person flags an answer they found bad, and what they send is kept for
//! [`ANSWER_REPORT_KEEP_DAYS`] days.
//!
//! A report always carries the question and the answer text, because the person sees both before they
//! send it and the cloud may hold no copy of a thread that lives on their computer. It carries a closed
//! reason ([`ReportKind`]), an optional note and the ids that name the answer. It is read by support staff
//! and by nobody else; it is not training data and not an analytics event.
//!
//! The rows live beside the thread log in the same store ([`ThreadStore`](crate::ThreadStore)): a report
//! names its thread by an id with no foreign key, so erasing the thread does not erase the report, which
//! has its own age.

use std::fmt;

use jiff::Timestamp;
use orch_core::{ThreadId, UserId};
use uuid::Uuid;

/// How long a report is kept: ninety days from its creation (the owner's decision of 2026-12-14).
pub const ANSWER_REPORT_KEEP_DAYS: i64 = 90;
/// The most characters of a note.
pub const MAX_REPORT_NOTE_CHARS: usize = 500;
/// The most bytes of the question text, and of the answer text.
pub const MAX_REPORT_TEXT_BYTES: usize = 64 * 1024;
/// The most characters of a model name, a run id or a billing id.
pub const MAX_REPORT_ID_CHARS: usize = 200;

/// Where the thread of the answer lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReportHome {
    /// A thread of the orchestrator: the report names it, and its owner is the reporter.
    Cloud,
    /// A thread on the person's own computer (a local agent): the cloud knows no thread, so the report
    /// carries none.
    Device,
}

impl ReportHome {
    /// Every home, in the order of the counter.
    pub const ALL: [ReportHome; 2] = [ReportHome::Cloud, ReportHome::Device];

    /// The label and column value.
    pub const fn as_str(self) -> &'static str {
        match self {
            ReportHome::Cloud => "cloud",
            ReportHome::Device => "device",
        }
    }

    /// The position in [`ALL`](Self::ALL).
    pub const fn index(self) -> usize {
        match self {
            ReportHome::Cloud => 0,
            ReportHome::Device => 1,
        }
    }

    /// The home a stored or sent word names.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|h| h.as_str() == word)
    }
}

/// The reason chip the person chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReportKind {
    /// The answer is wrong.
    Wrong,
    /// The answer is harmful or unsafe.
    Harmful,
    /// The answer does not help.
    Unhelpful,
    /// Anything else; the note says.
    Other,
}

impl ReportKind {
    /// Every kind, in the order of the counter.
    pub const ALL: [ReportKind; 4] = [
        ReportKind::Wrong,
        ReportKind::Harmful,
        ReportKind::Unhelpful,
        ReportKind::Other,
    ];

    /// The label and column value.
    pub const fn as_str(self) -> &'static str {
        match self {
            ReportKind::Wrong => "wrong",
            ReportKind::Harmful => "harmful",
            ReportKind::Unhelpful => "unhelpful",
            ReportKind::Other => "other",
        }
    }

    /// The position in [`ALL`](Self::ALL).
    pub const fn index(self) -> usize {
        match self {
            ReportKind::Wrong => 0,
            ReportKind::Harmful => 1,
            ReportKind::Unhelpful => 2,
            ReportKind::Other => 3,
        }
    }

    /// The kind a stored or sent word names.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == word)
    }
}

/// What a list of reports says about one: enough to see that it is there and how old it is, and **nothing a
/// person wrote**. It holds no question, answer or note, and it does not name the reporter or the thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerReportSummary {
    /// The id of the report.
    pub id: Uuid,
    /// Where the thread lives.
    pub home: ReportHome,
    /// The reason chip.
    pub kind: ReportKind,
    /// The model that wrote the answer, when known.
    pub model: Option<String>,
    /// Whether the person left a note. The note itself is not here.
    pub has_note: bool,
    /// When the report was made.
    pub created_at: Timestamp,
    /// When it is deleted.
    pub delete_after: Timestamp,
}

/// Where a page of the list ended: the time and the id of its last report. The next page starts after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerReportCursor {
    /// `created_at` of that report.
    pub created_at: Timestamp,
    /// Its id, which orders the reports of one instant.
    pub id: Uuid,
}

impl From<&AnswerReportSummary> for AnswerReportCursor {
    fn from(last: &AnswerReportSummary) -> Self {
        AnswerReportCursor {
            created_at: last.created_at,
            id: last.id,
        }
    }
}

/// `<created_at>_<id>`: what a caller sends back to read on.
impl fmt::Display for AnswerReportCursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}_{}", self.created_at, self.id)
    }
}

impl std::str::FromStr for AnswerReportCursor {
    type Err = NotACursor;

    fn from_str(text: &str) -> Result<Self, NotACursor> {
        let (created_at, id) = text.split_once('_').ok_or(NotACursor)?;
        Ok(AnswerReportCursor {
            created_at: created_at.parse().map_err(|_| NotACursor)?,
            id: Uuid::parse_str(id).map_err(|_| NotACursor)?,
        })
    }
}

/// The text is no [`AnswerReportCursor`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a cursor of the answer reports")]
pub struct NotACursor;

/// A report, to keep and as a read returns it.
#[derive(Clone, PartialEq, Eq)]
pub struct AnswerReport {
    /// The id of the report.
    pub id: Uuid,
    /// The person who made it.
    pub owner: UserId,
    /// Where the thread lives.
    pub home: ReportHome,
    /// The thread, for a [`Cloud`](ReportHome::Cloud) report; `None` for a device report.
    pub thread_id: Option<ThreadId>,
    /// The position of the answer in the thread's log, when the client knows it.
    pub seq: Option<i64>,
    /// The run that wrote the answer, when known.
    pub run_id: Option<String>,
    /// The model that wrote it, when known.
    pub model: Option<String>,
    /// The gateway's id of the model call, when known.
    pub billing_id: Option<String>,
    /// The reason chip.
    pub kind: ReportKind,
    /// The person's note, at most [`MAX_REPORT_NOTE_CHARS`] characters.
    pub note: Option<String>,
    /// The question, always.
    pub question_text: String,
    /// The answer, always.
    pub answer_text: String,
    /// When the report was made.
    pub created_at: Timestamp,
    /// When it is deleted: [`ANSWER_REPORT_KEEP_DAYS`] days after `created_at`.
    pub delete_after: Timestamp,
}

impl fmt::Debug for AnswerReport {
    // the text and the note are the person's: they appear in no log line
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnswerReport")
            .field("id", &self.id)
            .field("home", &self.home)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}
