//! A report on an answer: a person flags an answer they found bad (`reportAnswer`).
//!
//! The report always carries the question and the answer text, a reason and an optional note, so support can
//! judge it without asking the person for the text. It is kept 90 days ([`ANSWER_REPORT_KEEP_DAYS`]) and
//! then removed by the inbox sweep's pass, which already runs on a timer; nothing here adds one.
//!
//! | Home | The thread | Checked |
//! |---|---|---|
//! | `cloud` | named by `thread_id`; the caller must own it | a thread that is not the caller's is `NotFound`, as it is for every read |
//! | `device` | lives on the person's computer; `thread_id` must be absent | nothing in the cloud to check |
//!
//! The counter `answer_reports_total{home,kind}` counts reports and nothing else: no thread, person, model or
//! text is ever a label. The text and the note appear in no log line and no `Debug`.

use std::sync::atomic::{AtomicU64, Ordering};

use jiff::SignedDuration;
use orch_core::ThreadId;
use orch_ports::{
    ANSWER_REPORT_KEEP_DAYS, AnswerReport, AnswerReportCursor, AnswerReportSummary, Clock as _,
    IdGen as _, MAX_REPORT_ID_CHARS, MAX_REPORT_NOTE_CHARS, MAX_REPORT_TEXT_BYTES, Ports,
    ReportHome, ReportKind, ThreadStore as _,
};

use super::App;
use crate::{AppError, Requester};

/// What a person sends to report an answer. The caller of [`App::report_answer`] has parsed the closed words.
#[derive(Clone)]
pub struct AnswerReportRequest {
    /// Where the thread lives.
    pub home: ReportHome,
    /// The thread: required for [`ReportHome::Cloud`], absent for [`ReportHome::Device`].
    pub thread_id: Option<ThreadId>,
    /// The position of the answer in the thread's log, when the client knows it.
    pub seq: Option<i64>,
    /// The run that wrote the answer.
    pub run_id: Option<String>,
    /// The model that wrote it.
    pub model: Option<String>,
    /// The gateway's id of the model call.
    pub billing_id: Option<String>,
    /// The reason chip.
    pub kind: ReportKind,
    /// The person's note.
    pub note: Option<String>,
    /// The question, always.
    pub question_text: String,
    /// The answer, always.
    pub answer_text: String,
}

impl std::fmt::Debug for AnswerReportRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AnswerReportRequest")
            .field("home", &self.home)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Default)]
pub(crate) struct AnswerReportCounters {
    made: [[AtomicU64; ReportKind::ALL.len()]; ReportHome::ALL.len()],
}

/// `answer_reports_total{home,kind}` for this process: one entry per home and kind, in the order of
/// [`ReportHome::ALL`] then [`ReportKind::ALL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerReportStats {
    /// The count of each pair.
    pub made: [(ReportHome, ReportKind, u64); ReportHome::ALL.len() * ReportKind::ALL.len()],
}

fn invalid(sentence: String) -> AppError {
    AppError::Unprocessable(sentence)
}

/// An optional text: trimmed, absent when empty, at most `max` characters, else the member's name in the
/// refusal (never the value).
fn optional(value: Option<String>, member: &str, max: usize) -> Result<Option<String>, AppError> {
    let Some(value) = value else { return Ok(None) };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.chars().count() > max {
        return Err(invalid(format!("`{member}` is at most {max} characters")));
    }
    Ok(Some(value.to_owned()))
}

fn text(value: String, member: &str) -> Result<String, AppError> {
    if value.trim().is_empty() {
        return Err(invalid(format!("`{member}` is required")));
    }
    if value.len() > MAX_REPORT_TEXT_BYTES {
        return Err(invalid(format!(
            "`{member}` is at most {MAX_REPORT_TEXT_BYTES} bytes"
        )));
    }
    Ok(value)
}

impl<P: Ports> App<P> {
    /// Keeps a report on an answer for 90 days and counts it. Needs `thread.read`.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without `thread.read`; [`AppError::NotFound`] for a cloud report whose thread
    /// is not the caller's or does not exist; [`AppError::Unprocessable`] for a note over 500 characters, a
    /// text that is empty or over 64 KiB, an id over 200 characters, a cloud report with no thread, or a
    /// device report that names one; [`AppError::Store`] when the store fails.
    pub async fn report_answer(
        &self,
        who: &impl Requester,
        request: AnswerReportRequest,
    ) -> Result<uuid::Uuid, AppError> {
        self.require_thread_read(who)?;
        let note = optional(request.note, "note", MAX_REPORT_NOTE_CHARS)?;
        let question_text = text(request.question_text, "questionText")?;
        let answer_text = text(request.answer_text, "answerText")?;
        let run_id = optional(request.run_id, "runId", MAX_REPORT_ID_CHARS)?;
        let model = optional(request.model, "model", MAX_REPORT_ID_CHARS)?;
        let billing_id = optional(request.billing_id, "billingId", MAX_REPORT_ID_CHARS)?;
        if request.seq.is_some_and(|seq| seq < 0) {
            return Err(invalid("`seq` is not negative".to_owned()));
        }
        match (request.home, request.thread_id) {
            (ReportHome::Cloud, None) => {
                return Err(invalid("a cloud report names its thread".to_owned()));
            }
            (ReportHome::Device, Some(_)) => {
                return Err(invalid(
                    "a report from this computer names no thread".to_owned(),
                ));
            }
            (ReportHome::Cloud, Some(thread)) => {
                // the caller's own thread: another person's is the answer for one that does not exist
                let record = self.get_thread(who, thread).await?;
                if &record.owner != who.user() {
                    return Err(AppError::NotFound);
                }
            }
            (ReportHome::Device, None) => {}
        }
        let now = self.ports().clock().now();
        let delete_after = now
            .checked_add(SignedDuration::from_hours(24 * ANSWER_REPORT_KEEP_DAYS))
            .map_err(|_| AppError::Invalid("the clock is out of range".to_owned()))?;
        let id = self.ports().ids().new_id();
        let report = AnswerReport {
            id,
            owner: who.user().clone(),
            home: request.home,
            thread_id: request.thread_id,
            seq: request.seq,
            run_id,
            model,
            billing_id,
            kind: request.kind,
            note,
            question_text,
            answer_text,
            created_at: now,
            delete_after,
        };
        self.ports().store().add_answer_report(&report).await?;
        self.answer_report_counters.made[request.home.index()][request.kind.index()]
            .fetch_add(1, Ordering::Relaxed);
        Ok(id)
    }

    /// A page of everybody's reports, newest first, at most `limit`, starting after `after`. It holds no text of
    /// a person and names nobody. **It asks for no permission**: only the internal listener's report reader
    /// reaches it.
    ///
    /// # Errors
    /// [`AppError::Store`] when the store fails.
    pub async fn answer_reports_for_service(
        &self,
        after: Option<AnswerReportCursor>,
        limit: u32,
    ) -> Result<Vec<AnswerReportSummary>, AppError> {
        let now = self.ports().clock().now();
        Ok(self
            .ports()
            .store()
            .answer_report_summaries(now, after, limit)
            .await?)
    }

    /// One report with its text, whoever made it. **It asks for no permission**: only the internal listener's
    /// report reader reaches it, and that service records who on its staff reads.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an id nobody reported and for a report past its 90 days;
    /// [`AppError::Store`] when the store fails.
    pub async fn answer_report_for_service(
        &self,
        id: uuid::Uuid,
    ) -> Result<AnswerReport, AppError> {
        let now = self.ports().clock().now();
        self.ports()
            .store()
            .answer_report(now, id)
            .await?
            .ok_or(AppError::NotFound)
    }

    /// The reports this process kept, by home and kind (`answer_reports_total{home,kind}`).
    pub fn answer_report_stats(&self) -> AnswerReportStats {
        let mut made = [(ReportHome::Cloud, ReportKind::Wrong, 0); 8];
        let mut at = 0;
        for home in ReportHome::ALL {
            for kind in ReportKind::ALL {
                made[at] = (
                    home,
                    kind,
                    self.answer_report_counters.made[home.index()][kind.index()]
                        .load(Ordering::Relaxed),
                );
                at += 1;
            }
        }
        AnswerReportStats { made }
    }

    /// Deletes the reports `owner` made (the erasure of an account, ADR 0098); how many.
    pub(super) async fn erase_answer_reports_of(
        &self,
        owner: &orch_core::UserId,
    ) -> Result<u64, AppError> {
        Ok(self.ports().store().erase_answer_reports_of(owner).await?)
    }
}
