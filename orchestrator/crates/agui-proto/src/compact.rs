//! The compact answer stream of the AG-UI routes (ADR 0118): the items of `application/cbor-seq`
//! ([RFC 8742](https://www.rfc-editor.org/rfc/rfc8742.html)), an encoder and an incremental decoder.
//!
//! It is the same stream of AG-UI events the SSE answer carries, in the framing the other compact
//! streams of the platform use (an array whose first member is the kind, definite lengths, a decoder
//! that skips a kind it does not know). Pure: no I/O, no clock, no async runtime.
//!
//! | Item | Shape | What it is |
//! |---|---|---|
//! | frame | `[1, id, event]` | one AG-UI event as a map with text keys, the JSON value of the SSE `data:` line. `id` is the log's `seq` when the frame is a resume point (the SSE `id:`), else `null` |
//! | head | `[2, seq]` | the SSE message that is an `id:` and nothing else: where the log ends |
//! | keep-alive | `[6]` | the SSE `: keepalive` comment |
//!
//! A client that reconnects sends the last `id` it saw as `Last-Event-ID`, exactly as with SSE.
//!
//! Written from the RFC and the ADR, not from another crate's code.

use ciborium::Value;

use crate::Event;

/// The response media type. It takes no parameter (RFC 8742, section 6.1).
pub const MEDIA_TYPE: &str = "application/cbor-seq";
/// The response header that carries the layout version.
pub const VERSION_HEADER: &str = "another-stream";
/// The layout version this module writes and reads.
pub const VERSION: &str = "agui/1";

/// The kind of a frame item.
pub const KIND_FRAME: u64 = 1;
/// The kind of a head item.
pub const KIND_HEAD: u64 = 2;
/// The kind of a keep-alive item.
pub const KIND_KEEP_ALIVE: u64 = 6;

/// The largest item a decoder accepts: the largest request body of the run route is 8 MiB and an
/// event is far smaller, so an item beyond this is a broken or hostile stream.
pub const MAX_ITEM_BYTES: usize = 8 * 1024 * 1024;
/// How deeply an item may nest.
const MAX_DEPTH: usize = 64;

/// Why an item could not be written.
#[derive(Debug, thiserror::Error)]
pub enum EncodeError {
    /// The event is not plain data (it never is: the types serialise).
    #[error("the event could not be encoded: {0}")]
    Event(String),
    /// A resume id is negative.
    #[error("a resume id is never negative")]
    NegativeId,
}

/// Why a stream could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    /// An item the layout does not allow: not an array, an indefinite length, a reserved header,
    /// nesting past the limit, or a size past [`MAX_ITEM_BYTES`].
    #[error("the stream is not the agui/1 layout: {0}")]
    Malformed(&'static str),
    /// A known kind with the wrong members.
    #[error("a kind {0} item has the wrong members")]
    Shape(u64),
    /// The stream ended inside an item.
    #[error("the stream ended inside an item")]
    Cut,
}

/// One item of the stream, as a decoder returns it.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// An AG-UI event and, when it is a resume point, its id. The event is the JSON value so that a
    /// client skips an event type it does not know instead of failing the stream
    /// (see [`Item::event`]).
    Frame {
        /// The log `seq`, for a resume point.
        id: Option<i64>,
        /// The event, as the JSON the SSE answer carries.
        event: serde_json::Value,
    },
    /// Where the log ends: an id and nothing else.
    Head(i64),
    /// A keep-alive.
    KeepAlive,
    /// An array of a kind this version does not know. A client skips it. Never encoded.
    Unknown(u64),
}

impl Item {
    /// The typed event of a frame; `None` for any other item and for an event type this build does
    /// not know (a client skips it).
    #[must_use]
    pub fn event(&self) -> Option<Event> {
        match self {
            Item::Frame { event, .. } => serde_json::from_value(event.clone()).ok(),
            _ => None,
        }
    }
}

fn finish(items: Vec<Value>, out: &mut Vec<u8>) -> Result<(), EncodeError> {
    ciborium::ser::into_writer(&Value::Array(items), &mut *out)
        .map_err(|e| EncodeError::Event(e.to_string()))
}

/// Writes one frame item.
///
/// # Errors
///
/// [`EncodeError::NegativeId`] for a negative `id`; [`EncodeError::Event`] if the event cannot be
/// written (it is plain data, so it can).
pub fn encode_frame(id: Option<i64>, event: &Event, out: &mut Vec<u8>) -> Result<(), EncodeError> {
    let value = serde_json::to_value(event).map_err(|e| EncodeError::Event(e.to_string()))?;
    encode_value(id, &value, out)
}

/// [`encode_frame`] for an event already held as JSON (the goldens, a proxy).
///
/// # Errors
///
/// As [`encode_frame`].
pub fn encode_value(
    id: Option<i64>,
    event: &serde_json::Value,
    out: &mut Vec<u8>,
) -> Result<(), EncodeError> {
    let id = match id {
        Some(n) => Value::Integer(
            u64::try_from(n)
                .map_err(|_| EncodeError::NegativeId)?
                .into(),
        ),
        None => Value::Null,
    };
    let event = Value::serialized(event).map_err(|e| EncodeError::Event(e.to_string()))?;
    finish(vec![Value::Integer(KIND_FRAME.into()), id, event], out)
}

/// Writes a head item: the log has been read to `seq`.
///
/// # Errors
///
/// [`EncodeError::NegativeId`] for a negative `seq`.
pub fn encode_head(seq: i64, out: &mut Vec<u8>) -> Result<(), EncodeError> {
    let seq = u64::try_from(seq).map_err(|_| EncodeError::NegativeId)?;
    finish(
        vec![Value::Integer(KIND_HEAD.into()), Value::Integer(seq.into())],
        out,
    )
}

/// Writes a keep-alive item.
pub fn encode_keep_alive(out: &mut Vec<u8>) {
    // One byte array header and one byte kind: `[6]`.
    out.extend_from_slice(&[0x81, 0x06]);
}

/// The length of the first item of `input`, `Ok(None)` if the item is not all there yet.
fn item_len(input: &[u8], depth: usize) -> Result<Option<usize>, DecodeError> {
    if depth > MAX_DEPTH {
        return Err(DecodeError::Malformed("the item nests too deeply"));
    }
    let Some(&head) = input.first() else {
        return Ok(None);
    };
    let major = head >> 5;
    let info = head & 0x1f;
    let (argument, mut at) = match info {
        0..=23 => (u64::from(info), 1usize),
        24..=27 => {
            let width = 1usize << (info - 24);
            if input.len() < 1 + width {
                return Ok(None);
            }
            let n = input[1..=width]
                .iter()
                .fold(0u64, |acc, b| (acc << 8) | u64::from(*b));
            (n, 1 + width)
        }
        31 => {
            return Err(DecodeError::Malformed(
                "an indefinite length is not allowed",
            ));
        }
        _ => return Err(DecodeError::Malformed("a reserved header")),
    };
    match major {
        0 | 1 | 7 => Ok(Some(at)),
        2 | 3 => {
            let len = usize::try_from(argument)
                .ok()
                .filter(|n| *n <= MAX_ITEM_BYTES)
                .ok_or(DecodeError::Malformed("an item is too long"))?;
            let end = at + len;
            Ok((input.len() >= end).then_some(end))
        }
        4 | 5 => {
            let count = if major == 5 {
                argument.checked_mul(2)
            } else {
                Some(argument)
            };
            let count = count
                .and_then(|n| usize::try_from(n).ok())
                .filter(|n| *n <= MAX_ITEM_BYTES)
                .ok_or(DecodeError::Malformed("an item is too long"))?;
            for _ in 0..count {
                match item_len(&input[at..], depth + 1)? {
                    Some(n) => at += n,
                    None => return Ok(None),
                }
            }
            Ok(Some(at))
        }
        // A tag: the item it wraps.
        _ => Ok(item_len(&input[at..], depth + 1)?.map(|n| at + n)),
    }
}

fn read_item(bytes: &[u8]) -> Result<Item, DecodeError> {
    let value: Value = ciborium::de::from_reader_with_recursion_limit(bytes, MAX_DEPTH)
        .map_err(|_| DecodeError::Malformed("an item is not CBOR"))?;
    let Value::Array(mut members) = value else {
        return Err(DecodeError::Malformed("an item is not an array"));
    };
    let Some(Value::Integer(kind)) = members.first().cloned() else {
        return Err(DecodeError::Malformed("an item has no kind"));
    };
    let kind = u64::try_from(kind).map_err(|_| DecodeError::Malformed("an item has no kind"))?;
    let seq = |v: &Value| -> Option<i64> {
        match v {
            Value::Integer(i) => i64::try_from(*i).ok().filter(|n| *n >= 0),
            _ => None,
        }
    };
    match (kind, members.len()) {
        (KIND_FRAME, 3) => {
            let event = members.pop().ok_or(DecodeError::Shape(kind))?;
            let id = match members.pop() {
                Some(Value::Null) => None,
                Some(ref v) => Some(seq(v).ok_or(DecodeError::Shape(kind))?),
                None => return Err(DecodeError::Shape(kind)),
            };
            if !matches!(event, Value::Map(_)) {
                return Err(DecodeError::Shape(kind));
            }
            let event = event
                .deserialized::<serde_json::Value>()
                .map_err(|_| DecodeError::Shape(kind))?;
            Ok(Item::Frame { id, event })
        }
        (KIND_HEAD, 2) => seq(&members[1])
            .map(Item::Head)
            .ok_or(DecodeError::Shape(kind)),
        (KIND_KEEP_ALIVE, 1) => Ok(Item::KeepAlive),
        (KIND_FRAME | KIND_HEAD | KIND_KEEP_ALIVE, _) => Err(DecodeError::Shape(kind)),
        _ => Ok(Item::Unknown(kind)),
    }
}

/// An incremental decoder: push bytes as they arrive, get the whole items they complete.
#[derive(Debug, Default)]
pub struct Decoder {
    buffer: Vec<u8>,
}

impl Decoder {
    /// A decoder with nothing buffered.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `bytes` and returns every item they complete, in order. An unknown kind comes back as
    /// [`Item::Unknown`] so the caller can count or ignore it.
    ///
    /// # Errors
    ///
    /// A [`DecodeError`] for bytes that are not this layout. The decoder is then unusable: the
    /// stream is broken and the client reconnects with its last id.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Item>, DecodeError> {
        self.buffer.extend_from_slice(bytes);
        let mut items = Vec::new();
        let mut at = 0usize;
        while at < self.buffer.len() {
            match item_len(&self.buffer[at..], 0)? {
                Some(n) if n <= MAX_ITEM_BYTES => {
                    items.push(read_item(&self.buffer[at..at + n])?);
                    at += n;
                }
                Some(_) => return Err(DecodeError::Malformed("an item is too long")),
                None => {
                    if self.buffer.len() - at > MAX_ITEM_BYTES {
                        return Err(DecodeError::Malformed("an item is too long"));
                    }
                    break;
                }
            }
        }
        self.buffer.drain(..at);
        Ok(items)
    }

    /// Whether an item is half read.
    #[must_use]
    pub fn is_mid_item(&self) -> bool {
        !self.buffer.is_empty()
    }

    /// The end of the stream: it fails if an item is half read.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Cut`].
    pub fn finish(&self) -> Result<(), DecodeError> {
        if self.buffer.is_empty() {
            Ok(())
        } else {
            Err(DecodeError::Cut)
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::{RunFinishedEvent, RunFinishedOutcome, RunStartedEvent, TextMessageContentEvent};

    fn encoded(id: Option<i64>, event: &Event) -> Vec<u8> {
        let mut out = Vec::new();
        encode_frame(id, event, &mut out).unwrap();
        out
    }

    #[test]
    fn the_items_have_the_bytes_the_layout_says() {
        let mut keep = Vec::new();
        encode_keep_alive(&mut keep);
        assert_eq!(keep, [0x81, 0x06]);
        let mut head = Vec::new();
        encode_head(7, &mut head).unwrap();
        assert_eq!(head, [0x82, 0x02, 0x07]);
        let mut big = Vec::new();
        encode_head(1_800_000_000_123, &mut big).unwrap();
        assert_eq!(&big[..3], [0x82, 0x02, 0x1b]);
        // a frame is `[1, id|null, {..}]`, every length definite
        let frame = encoded(None, &RunStartedEvent::new("thread-1", "run-1").into());
        assert_eq!(&frame[..3], [0x83, 0x01, 0xf6]);
        let frame = encoded(Some(5), &TextMessageContentEvent::new("m", "hi").into());
        assert_eq!(&frame[..3], [0x83, 0x01, 0x05]);
    }

    #[test]
    fn a_stream_reads_back_whole_a_byte_at_a_time_and_in_odd_pieces() {
        let events: Vec<Event> = vec![
            RunStartedEvent::new("t", "r").into(),
            TextMessageContentEvent::new("m", "héllo").into(),
            RunFinishedEvent::new("t", "r", RunFinishedOutcome::success()).into(),
        ];
        let mut wire = Vec::new();
        encode_frame(None, &events[0], &mut wire).unwrap();
        encode_keep_alive(&mut wire);
        encode_frame(Some(2), &events[1], &mut wire).unwrap();
        encode_head(3, &mut wire).unwrap();
        encode_frame(Some(4), &events[2], &mut wire).unwrap();

        let expect = |items: &[Item]| {
            assert_eq!(items.len(), 5);
            assert_eq!(items[0].event().unwrap(), events[0]);
            assert_eq!(items[1], Item::KeepAlive);
            assert!(matches!(&items[2], Item::Frame { id: Some(2), .. }));
            assert_eq!(items[2].event().unwrap(), events[1]);
            assert_eq!(items[3], Item::Head(3));
            assert_eq!(items[4].event().unwrap(), events[2]);
        };
        let mut whole = Decoder::new();
        expect(&whole.push(&wire).unwrap());
        whole.finish().unwrap();
        for step in [1usize, 2, 3, 7, 13] {
            let mut decoder = Decoder::new();
            let mut items = Vec::new();
            for piece in wire.chunks(step) {
                items.extend(decoder.push(piece).unwrap());
            }
            decoder.finish().unwrap();
            expect(&items);
        }
    }

    #[test]
    fn an_unknown_kind_is_skipped_and_an_unknown_event_is_not_an_error() {
        // [9, {0: "x"}] then a frame whose event type this build does not know
        let mut wire = vec![0x82, 0x09, 0xa1, 0x00, 0x61, b'x'];
        encode_value(
            Some(1),
            &serde_json::json!({"type": "FROM_THE_FUTURE", "n": 1}),
            &mut wire,
        )
        .unwrap();
        let mut decoder = Decoder::new();
        let items = decoder.push(&wire).unwrap();
        assert_eq!(items[0], Item::Unknown(9));
        assert!(matches!(&items[1], Item::Frame { id: Some(1), .. }));
        assert!(items[1].event().is_none());
    }

    #[test]
    fn what_the_layout_refuses_is_refused() {
        for (bytes, why) in [
            (&[0x9f, 0x01, 0xff][..], "indefinite array"),
            (&[0x7f, 0x61, b'a', 0xff][..], "indefinite text"),
            (&[0x01][..], "a bare integer is not an item"),
            (&[0x80][..], "an empty array has no kind"),
            (&[0xfc][..], "reserved header"),
            (&[0x82, 0x02, 0x20][..], "a negative head"),
            (&[0x82, 0x01, 0x01][..], "a frame of two members"),
            (&[0x83, 0x01, 0xf6, 0x01][..], "an event that is not a map"),
        ] {
            assert!(Decoder::new().push(bytes).is_err(), "{why}");
        }
        assert!(
            encode_head(-1, &mut Vec::new()).is_err(),
            "a negative id is never written"
        );
        // half an item is not an error until the stream ends
        let mut decoder = Decoder::new();
        assert!(decoder.push(&[0x83, 0x01]).unwrap().is_empty());
        assert!(decoder.is_mid_item());
        assert_eq!(decoder.finish(), Err(DecodeError::Cut));
        // nesting past the limit
        let mut deep = vec![0x81; 70];
        deep.push(0x00);
        assert!(Decoder::new().push(&deep).is_err());
    }
}
