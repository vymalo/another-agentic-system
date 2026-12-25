//! The words of a reply an agent has not stated yet (`text-stream/v1`), kept in memory while its
//! task runs so that a stop does not lose them.
//!
//! The pieces of a reply are never applied (ADR 0027): the log gets the whole text once, when the
//! agent states it. A task that is stopped never states it, so what the person read so far would be
//! gone with the screen. The dispatcher that reads the agent's stream therefore keeps the text from
//! its start, and logs it as a stopped message right before the `canceled` status
//! ([`AgentUpdate::Stopped`](orch_core::AgentUpdate::Stopped)).
//!
//! It serves one delegation, across a lost connection too. Reasoning is not kept, a reply that did
//! not start at offset 0 is not kept, and what comes after a lost piece is not: the words kept are
//! always the reply's beginning, with nothing missing inside. Best effort: a process that dies takes
//! them with it.

use orch_cell::Cell;
use orch_core::{LiveChunk, LiveEnd, LiveKind};

/// Most text kept of one reply, in bytes: what a viewer's screen can hold of it
/// (`MAX_LIVE_MESSAGE_BYTES` of the AG-UI projection). The rest is cut.
const MAX_KEPT_BYTES: usize = 256 * 1024;

/// Most replies kept at once; the oldest is dropped.
const MAX_KEPT_REPLIES: usize = 8;

/// The start of a reply that the log does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct KeptReply {
    /// The stream's id, which is the id of the message the log would hold.
    pub id: String,
    /// The words.
    pub text: String,
    /// Nothing more is added: a piece was lost, or the bound was reached.
    closed: bool,
    /// The agent gave the reply up: the next one replaces it.
    abandoned: bool,
}

/// The replies of one delegation that the log does not have. See the module documentation.
#[derive(Debug, Default)]
pub(super) struct KeptWords {
    inner: Cell<Kept>,
}

#[derive(Debug, Default)]
struct Kept {
    replies: Vec<KeptReply>,
    /// A safety check stopped the run: its words are never logged.
    withheld: bool,
}

impl KeptWords {
    /// One piece of a reply, from the agent.
    pub(super) fn chunk(&self, chunk: &LiveChunk) {
        if chunk.kind != LiveKind::Reply {
            return;
        }
        self.inner.with(|kept| {
            if kept.withheld {
                return;
            }
            let at = match kept.replies.iter().position(|r| r.id == chunk.message_id) {
                Some(at) => at,
                None if chunk.offset != 0 => return,
                None => {
                    // a reply the agent gave up is said again as this one
                    kept.replies.retain(|r| !r.abandoned);
                    if kept.replies.len() == MAX_KEPT_REPLIES {
                        kept.replies.remove(0);
                    }
                    kept.replies.push(KeptReply {
                        id: chunk.message_id.clone(),
                        text: String::new(),
                        closed: false,
                        abandoned: false,
                    });
                    kept.replies.len() - 1
                }
            };
            kept.replies[at].add(chunk);
        });
    }

    /// The whole text of a reply is in the log.
    pub(super) fn persisted(&self, id: &str) {
        self.inner.with(|kept| kept.replies.retain(|r| r.id != id));
    }

    /// A safety check stopped the run: what it said is forgotten, and nothing more is kept.
    pub(super) fn withhold(&self) {
        self.inner.with(|kept| {
            kept.withheld = true;
            kept.replies.clear();
        });
    }

    /// The replies with words in them, in the order they began.
    pub(super) fn unsaid(&self) -> Vec<KeptReply> {
        self.inner.with(|kept| {
            kept.replies
                .iter()
                .filter(|r| !r.text.trim().is_empty())
                .cloned()
                .collect()
        })
    }
}

impl KeptReply {
    fn add(&mut self, chunk: &LiveChunk) {
        self.abandoned |= chunk.end == LiveEnd::Abandoned;
        if self.closed {
            return;
        }
        let known = self.text.len() as u64;
        if chunk.offset > known {
            self.closed = true;
            return;
        }
        // an overlap is trimmed to what is new
        let skip = usize::try_from(known - chunk.offset).unwrap_or(usize::MAX);
        let Some(new) = chunk.text.get(skip..) else {
            return;
        };
        let mut room = MAX_KEPT_BYTES
            .saturating_sub(self.text.len())
            .min(new.len());
        self.closed = room < new.len();
        while !new.is_char_boundary(room) {
            room -= 1;
        }
        self.text.push_str(&new[..room]);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn piece(id: &str, offset: usize, text: &str, end: LiveEnd) -> LiveChunk {
        LiveChunk {
            message_id: id.to_owned(),
            offset: offset as u64,
            text: text.to_owned(),
            end,
            kind: LiveKind::Reply,
        }
    }

    fn texts(kept: &KeptWords) -> Vec<(String, String)> {
        kept.unsaid().into_iter().map(|r| (r.id, r.text)).collect()
    }

    fn said(id: &str, text: &str) -> (String, String) {
        (id.to_owned(), text.to_owned())
    }

    #[test]
    fn the_pieces_of_a_reply_are_joined_and_an_overlap_is_said_once() {
        let kept = KeptWords::default();
        kept.chunk(&piece("a", 0, "Fib", LiveEnd::Open));
        kept.chunk(&piece("a", 2, "bonacci", LiveEnd::Open));
        kept.chunk(&piece("a", 0, "Fib", LiveEnd::Open));
        assert_eq!(texts(&kept), [said("a", "Fibonacci")]);
    }

    #[test]
    fn nothing_after_a_lost_piece_is_kept_and_a_reply_joined_midway_is_not() {
        let kept = KeptWords::default();
        kept.chunk(&piece("a", 0, "one ", LiveEnd::Open));
        kept.chunk(&piece("a", 9, "three", LiveEnd::Open));
        kept.chunk(&piece("a", 4, "two", LiveEnd::Open));
        kept.chunk(&piece("b", 5, "later", LiveEnd::Open));
        assert_eq!(texts(&kept), [said("a", "one ")]);
    }

    #[test]
    fn a_reply_in_the_log_is_forgotten() {
        let kept = KeptWords::default();
        kept.chunk(&piece("a", 0, "whole", LiveEnd::Last));
        kept.chunk(&piece("b", 0, "next", LiveEnd::Open));
        assert_eq!(texts(&kept), [said("a", "whole"), said("b", "next")]);
        kept.persisted("a");
        assert_eq!(texts(&kept), [said("b", "next")]);
    }

    #[test]
    fn a_reply_given_up_stays_until_another_begins() {
        let kept = KeptWords::default();
        kept.chunk(&piece("a", 0, "first try", LiveEnd::Open));
        kept.chunk(&piece("a", 9, "", LiveEnd::Abandoned));
        assert_eq!(texts(&kept), [said("a", "first try")]);
        kept.chunk(&piece("b", 0, "second", LiveEnd::Open));
        assert_eq!(texts(&kept), [said("b", "second")]);
    }

    #[test]
    fn reasoning_blank_words_and_a_run_a_check_stopped_are_not_kept() {
        let kept = KeptWords::default();
        kept.chunk(&LiveChunk {
            kind: LiveKind::Reasoning,
            ..piece("r", 0, "thinking", LiveEnd::Open)
        });
        kept.chunk(&piece("blank", 0, " \n", LiveEnd::Open));
        assert!(kept.unsaid().is_empty());
        kept.chunk(&piece("a", 0, "words", LiveEnd::Open));
        kept.withhold();
        kept.chunk(&piece("b", 0, "more", LiveEnd::Open));
        assert!(kept.unsaid().is_empty());
    }

    #[test]
    fn a_long_reply_is_cut_at_a_character() {
        let kept = KeptWords::default();
        let long = format!("a{}", "é".repeat(MAX_KEPT_BYTES));
        kept.chunk(&piece("a", 0, &long, LiveEnd::Open));
        kept.chunk(&piece("a", long.len(), "more", LiveEnd::Open));
        let text = &kept.unsaid()[0].text;
        assert_eq!(text.len(), MAX_KEPT_BYTES - 1);
        assert!(long.starts_with(text.as_str()));
    }
}
