//! What a call cost, read from the endpoint's own answer as it passes: a tee that never changes a
//! byte (`docs/api/model-relay-v1/usage.md`).

use orch_core::TokenCounts;
use serde::Deserialize;

/// The longest line of a stream the meter reads. A longer one passes to the agent as it is, unread.
const MAX_LINE_BYTES: usize = 1 << 20;

/// `usage` of an OpenAI-compatible answer. Unverified against the provider's reference; a member of
/// another shape is no usage.
#[derive(Deserialize)]
struct Usage {
    prompt_tokens: u64,
    completion_tokens: u64,
    total_tokens: Option<u64>,
    prompt_tokens_details: Option<PromptDetails>,
    completion_tokens_details: Option<CompletionDetails>,
}

#[derive(Deserialize)]
struct PromptDetails {
    cached_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct CompletionDetails {
    reasoning_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    usage: Option<serde_json::Value>,
}

/// The counts an answer, or one chunk of a stream, says; `None` when it says none that hold.
pub(crate) fn usage_of(json: &[u8]) -> Option<TokenCounts> {
    let usage = serde_json::from_slice::<Answer>(json).ok()?.usage?;
    let usage: Usage = serde_json::from_value(usage).ok()?;
    let counts = TokenCounts {
        input_tokens: usage.prompt_tokens,
        output_tokens: usage.completion_tokens,
        total_tokens: usage
            .total_tokens
            .unwrap_or_else(|| usage.prompt_tokens.saturating_add(usage.completion_tokens)),
        reasoning_tokens: usage
            .completion_tokens_details
            .and_then(|d| d.reasoning_tokens),
        cached_input_tokens: usage.prompt_tokens_details.and_then(|d| d.cached_tokens),
        cache_write_input_tokens: None,
    };
    counts.check().ok().map(|()| counts)
}

/// Reads a stream of events as its chunks pass.
#[derive(Debug, Default)]
pub(crate) struct StreamMeter {
    line: Vec<u8>,
    /// The line is too long: it is skipped to its end.
    skipping: bool,
    /// The last usage the stream said.
    pub(crate) usage: Option<TokenCounts>,
    /// How many events carried data: about one token each, for a stream that says no usage.
    pub(crate) events: u64,
    /// `data: [DONE]` has passed: the endpoint has said all.
    pub(crate) done: bool,
}

impl StreamMeter {
    /// Reads the next chunk, which may end in the middle of a line.
    pub(crate) fn push(&mut self, chunk: &[u8]) {
        for piece in chunk.split_inclusive(|b| *b == b'\n') {
            let ends = piece.ends_with(b"\n");
            if !self.skipping {
                if self.line.len() + piece.len() > MAX_LINE_BYTES {
                    self.skipping = true;
                    self.line = Vec::new();
                } else {
                    self.line.extend_from_slice(piece);
                }
            }
            if ends {
                let line = std::mem::take(&mut self.line);
                if std::mem::take(&mut self.skipping) {
                    self.events += 1;
                } else {
                    self.read(&line);
                }
            }
        }
    }

    fn read(&mut self, line: &[u8]) {
        let Some(data) = line.strip_prefix(b"data:") else {
            return;
        };
        let data = data.trim_ascii();
        if data == b"[DONE]" {
            self.done = true;
            return;
        }
        self.events += 1;
        // most chunks say no usage: they are not parsed
        if data.windows(7).any(|w| w == b"\"usage\"")
            && let Some(usage) = usage_of(data)
        {
            self.usage = Some(usage);
        }
    }
}

/// An estimate of a call's cost for the endpoint that does not say it, or a call that was cut:
/// four bytes to a token of the request, and `output`. It is the thread's budget that needs a
/// number; the record says that this one is an estimate.
pub(crate) fn estimate(request_bytes: usize, output: u64) -> TokenCounts {
    let input = u64::try_from(request_bytes).unwrap_or(0) / 4;
    TokenCounts {
        input_tokens: input,
        output_tokens: output,
        total_tokens: input.saturating_add(output),
        ..TokenCounts::default()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const LAST: &str = r#"data: {"choices":[],"usage":{"prompt_tokens":10,"completion_tokens":4,"total_tokens":14,"completion_tokens_details":{"reasoning_tokens":2},"prompt_tokens_details":{"cached_tokens":8}}}"#;

    #[test]
    fn the_usage_is_read_however_the_stream_is_cut() {
        let stream = format!(
            "data: {{\"choices\":[],\"usage\":null}}\n\n: ping\n\ndata: {{\"x\":1}}\r\n\r\n{LAST}\n\ndata: [DONE]\n\n"
        );
        for size in [1, 7, 64, stream.len()] {
            let mut meter = StreamMeter::default();
            for chunk in stream.as_bytes().chunks(size) {
                meter.push(chunk);
            }
            let usage = meter.usage.unwrap();
            assert_eq!(
                (usage.input_tokens, usage.output_tokens, usage.total_tokens),
                (10, 4, 14)
            );
            assert_eq!(usage.reasoning_tokens, Some(2));
            assert_eq!(usage.cached_input_tokens, Some(8));
            assert!(meter.done);
            assert_eq!(meter.events, 3, "{size}");
        }
    }

    #[test]
    fn a_usage_that_does_not_add_up_is_none() {
        for bad in [
            r#"{"usage":{"prompt_tokens":10,"completion_tokens":4,"total_tokens":3}}"#,
            r#"{"usage":{"prompt_tokens":-1,"completion_tokens":4}}"#,
            r#"{"usage":{"prompt_tokens":9007199254740992,"completion_tokens":0}}"#,
            r#"{"usage":"a lot"}"#,
            r#"{}"#,
            "not json",
        ] {
            assert_eq!(usage_of(bad.as_bytes()), None, "{bad}");
        }
        assert!(usage_of(br#"{"usage":{"prompt_tokens":1,"completion_tokens":2}}"#).is_some());
    }

    #[test]
    fn a_line_without_an_end_is_not_kept() {
        let mut meter = StreamMeter::default();
        for _ in 0..40 {
            meter.push(&[b'x'; 64 * 1024]);
        }
        assert!(meter.line.is_empty());
        meter.push(format!("\n{LAST}\n").as_bytes());
        assert!(meter.usage.is_some(), "the line after it is read");
    }
}
