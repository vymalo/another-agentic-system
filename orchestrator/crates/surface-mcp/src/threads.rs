//! `get_thread`: a page of what was said in one of the caller's threads, from its end (ADR 0019, ADR 0059).
//!
//! The page is the history read's: whole settled chains, cut by the same fold the web opens a thread with
//! ([`orch_agui_projection::History`]), so its cursor (`before`) means the same on both surfaces. What is
//! given of it is the words, by the rules of the thread search ([`orch_core::search::searched_messages`]):
//! every message has the `seq` a search hit names, and working text, reasoning, steps and cards are not in it.
//! Nothing here logs a word of a thread.

use std::sync::Arc;
use std::time::Instant;

use futures::StreamExt;
use orch_agui_projection::{Flow, History, HistoryLimits, ThreadMeta, Window};
use orch_app::{App, AppError, Requester};
use orch_core::search::{SearchRole, searched_messages};
use orch_core::{Event, ThreadId};
use orch_ports::Ports;
use serde::Serialize;

/// The most bytes of frames the turns of a page come from: a tool result is read by a model, so a page is
/// smaller than the web's. The newest turn is always whole.
const MAX_PAGE_BYTES: usize = 512 * 1024;
/// The most characters of one message.
const MAX_MESSAGE_CHARS: usize = 32 * 1024;
/// The turns of a page when neither the caller nor the configuration says.
const DEFAULT_TURNS: usize = 20;
/// Events read from the store at a time.
const READ_PAGE: u32 = 500;

/// One message of a page. Its text is a person's or an agent's: untrusted.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ThreadMessage {
    /// Its place in the thread, as a search hit's `seq`.
    pub seq: i64,
    /// `person` or `agent`.
    pub role: SearchRole,
    /// When it was said.
    pub at: jiff::Timestamp,
    /// The words.
    pub text: String,
    /// Set when the text was too long and its end is missing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
}

/// The result of `get_thread`.
#[derive(Debug, Serialize)]
pub struct ThreadPage {
    /// The thread, as `list_threads` gives it.
    pub thread: serde_json::Value,
    /// What was said, oldest first.
    pub messages: Vec<ThreadMessage>,
    /// The cursor of the page before this one; absent at the thread's beginning.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<i64>,
    /// Whether the thread has newer events than this page: an answer being written, or a later page.
    pub newer: bool,
}

fn message(found: orch_core::search::SearchedMessage) -> ThreadMessage {
    let cut = found.text.char_indices().nth(MAX_MESSAGE_CHARS);
    let mut text = found.text;
    if let Some((at, _)) = cut {
        text.truncate(at);
    }
    ThreadMessage {
        seq: found.seq,
        role: found.role,
        at: found.at,
        text,
        truncated: cut.is_some(),
    }
}

/// The most turns `limit` may ask for in this deployment.
pub fn max_turns<P: Ports>(app: &App<P>) -> usize {
    app.history_settings().max_turns.max(1)
}

/// The page of `id` that ends before the turn that holds event `before` (the thread's end without one).
/// `turns` is within [`max_turns`]; `None` is the deployment's page.
///
/// # Errors
/// What [`App::history_log`] says: a thread that is not the caller's is [`AppError::NotFound`].
pub async fn read_page<P: Ports>(
    app: &Arc<App<P>>,
    who: &impl Requester,
    id: ThreadId,
    before: Option<i64>,
    turns: Option<usize>,
) -> Result<ThreadPage, AppError> {
    let settings = app.history_settings();
    let limits = HistoryLimits {
        max_turns: max_turns(app),
        max_page_bytes: settings.max_page_bytes.min(MAX_PAGE_BYTES),
    };
    let turns = turns.unwrap_or_else(|| {
        app.public_config()
            .ui
            .history
            .map_or(DEFAULT_TURNS, |h| h.page_turns as usize)
            .clamp(1, limits.max_turns)
    });
    let started = Instant::now();
    let (thread, mut log) = app.history_log(who, id).await?;
    let window = Window::Turns { before, turns };
    let mut history = History::new(ThreadMeta::of(&thread), window, limits, thread.last_seq);
    let mut folded = 0_u64;
    while let Some(event) = log.next().await {
        folded += 1;
        if history.feed(&event?) == Flow::Done {
            break;
        }
    }
    let page = history.finish();
    app.history_answered(folded, started.elapsed());

    // The fold keeps frames, not events: the page's own events are read again, and only those.
    let mut events: Vec<Event> = Vec::new();
    let mut after = page.start - 1;
    while after < page.end {
        let read = app.list_events(who, id, after, READ_PAGE).await?;
        let Some(last) = read.last() else {
            break;
        };
        after = last.seq;
        events.extend(read.into_iter().filter(|e| e.seq <= page.end));
    }
    Ok(ThreadPage {
        thread: orch_api::thread_view(app, &thread, false),
        messages: searched_messages(&events)
            .into_iter()
            .map(message)
            .collect(),
        before: page.earlier.then_some(page.start),
        newer: page.end < page.head,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_long_message_is_cut_between_characters_and_says_so() {
        let of = |text: String| {
            message(orch_core::search::SearchedMessage {
                seq: 1,
                role: SearchRole::Agent,
                at: jiff::Timestamp::UNIX_EPOCH,
                text,
            })
        };
        let whole = of("é".repeat(MAX_MESSAGE_CHARS));
        assert!(!whole.truncated);
        let cut = of("é".repeat(MAX_MESSAGE_CHARS + 1));
        assert!(cut.truncated);
        assert_eq!(cut.text, whole.text);
        assert!(
            serde_json::to_value(&whole)
                .unwrap()
                .get("truncated")
                .is_none()
        );
    }
}
