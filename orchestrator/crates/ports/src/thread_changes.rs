//! What [`ThreadStore::thread_changes`](crate::ThreadStore::thread_changes) takes and answers: which of a
//! person's threads changed or went since they last asked.

use jiff::{SignedDuration, Timestamp};
use orch_core::{ThreadId, ThreadRecord};
use uuid::Uuid;

/// How long a [`ThreadChangeCursor`] is good for. A store keeps the mark of a removed thread one day longer,
/// so a cursor it still reads never misses one.
pub const THREAD_CHANGES_KEPT_DAYS: i64 = 90;

/// The version of the text of a [`ThreadChangeCursor`]. Another one is not read, and the client starts again.
const FORM: &str = "1";

/// Where a person's client stands among the changes of their threads. Opaque to the client: it keeps the text
/// ([`Display`](std::fmt::Display)) and sends it back.
///
/// It holds no secret and names no person. A store reads it together with the owner who asks, so a cursor
/// that somebody else was given shows only the asker's own threads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadChangeCursor {
    /// Which history of writes `floor` and `at` count in: ASCII letters, digits and `-`. A store that was
    /// restored from a backup or replaced has another.
    pub log: String,
    /// Every change below this mark was told, or was in the list the client read.
    pub floor: i64,
    /// The last row given, in the middle of a walk: its mark and its thread. The next page starts after it, and
    /// `floor` is then where the walk after this one starts.
    pub at: Option<(i64, ThreadId)>,
    /// When the walk began.
    pub issued: Timestamp,
}

impl ThreadChangeCursor {
    /// Reads the text of a cursor. `None` for a text that is not one: the client is then answered as one with
    /// no cursor, so a new form of the text refuses nobody.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        if parts.next()? != FORM {
            return None;
        }
        let log = parts.next().filter(|log| is_log(log))?.to_owned();
        let floor = mark(parts.next()?)?;
        let issued = Timestamp::from_second(parts.next()?.parse().ok()?).ok()?;
        let at = match parts.next() {
            None => None,
            Some(position) => Some((
                mark(position)?,
                ThreadId(Uuid::try_parse(parts.next()?).ok()?),
            )),
        };
        parts.next().is_none().then_some(Self {
            log,
            floor,
            at,
            issued,
        })
    }

    /// Whether a store whose history is `log`, and whose next walk would start at `floor`, can go on from this
    /// cursor at `now`.
    pub fn is_usable(&self, log: &str, floor: i64, now: Timestamp) -> bool {
        self.log == log
            && self.floor <= floor
            && now.duration_since(self.issued)
                <= SignedDuration::from_hours(THREAD_CHANGES_KEPT_DAYS * 24)
    }

    /// The position the next rows come after: a mark and a thread, compared in that order.
    pub fn after(&self) -> (i64, ThreadId) {
        self.at.unwrap_or((self.floor, ThreadId(Uuid::nil())))
    }
}

impl std::fmt::Display for ThreadChangeCursor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{FORM}.{}.{}.{}",
            self.log,
            self.floor,
            self.issued.as_second()
        )?;
        match self.at {
            Some((mark, thread)) => write!(f, ".{mark}.{}", thread.0.simple()),
            None => Ok(()),
        }
    }
}

fn is_log(text: &str) -> bool {
    (1..=64).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn mark(text: &str) -> Option<i64> {
    text.parse().ok().filter(|mark| *mark >= 0)
}

/// One page of [`ThreadStore::thread_changes`](crate::ThreadStore::thread_changes).
#[derive(Debug, Clone, PartialEq)]
pub struct ThreadChanges {
    /// The threads that were made or changed, as they are now, the earliest change first.
    pub changed: Vec<ThreadRecord>,
    /// The threads that were erased. One the client never held may be among them.
    pub removed: Vec<ThreadId>,
    /// What to ask with next.
    pub cursor: ThreadChangeCursor,
    /// There is more to read now, with `cursor`.
    pub more: bool,
    /// The cursor given (or none) cannot be continued: nothing is told, and the client reads its list again
    /// and goes on from `cursor`.
    pub reset: bool,
}

/// One row a store found after the cursor: its mark, its thread, and whether the thread was erased.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadChangeMark {
    /// The mark of the change.
    pub mark: i64,
    /// The thread.
    pub thread: ThreadId,
    /// Whether the thread was erased.
    pub removed: bool,
}

/// A page before its threads are read: what every store does the same with the marks it found.
#[derive(Debug, Clone, PartialEq)]
pub struct ThreadChangePage {
    /// The threads to read, in order.
    pub changed: Vec<ThreadId>,
    /// The threads that were erased, in order.
    pub removed: Vec<ThreadId>,
    /// What to ask with next.
    pub cursor: ThreadChangeCursor,
    /// Whether there is more.
    pub more: bool,
}

impl ThreadChangePage {
    /// The page of at most `limit` of `found`, which is what follows `from` in order, one more than `limit`
    /// when there is more. `floor` is the store's floor, **read before** `found`.
    pub fn new(
        from: &ThreadChangeCursor,
        floor: i64,
        now: Timestamp,
        mut found: Vec<ThreadChangeMark>,
        limit: u32,
    ) -> Self {
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        let more = found.len() > limit;
        found.truncate(limit);
        // The first page of a walk fixes where the next walk starts, and the later pages keep it: what
        // happens during the walk is told by the next one at the latest.
        let (floor, issued) = match from.at {
            Some(_) => (from.floor, from.issued),
            None => (floor, now),
        };
        let at = found.last().filter(|_| more).map(|m| (m.mark, m.thread));
        let of = |removed: bool| {
            found
                .iter()
                .filter(|m| m.removed == removed)
                .map(|m| m.thread)
                .collect()
        };
        Self {
            changed: of(false),
            removed: of(true),
            cursor: ThreadChangeCursor {
                log: from.log.clone(),
                floor,
                at,
                issued,
            },
            more,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn cursor(at: Option<(i64, ThreadId)>) -> ThreadChangeCursor {
        ThreadChangeCursor {
            log: "7723297767286738771-1".to_owned(),
            floor: 733,
            at,
            issued: Timestamp::from_second(1_798_000_000).unwrap(),
        }
    }

    fn id(n: u128) -> ThreadId {
        ThreadId(Uuid::from_u128(n))
    }

    #[test]
    fn a_cursor_reads_back_as_it_was_written() {
        for c in [cursor(None), cursor(Some((740, id(9))))] {
            assert_eq!(ThreadChangeCursor::parse(&c.to_string()), Some(c));
        }
    }

    #[test]
    fn a_text_that_is_no_cursor_is_none() {
        let good = cursor(Some((740, id(9)))).to_string();
        for bad in [
            "",
            "x",
            "1.a",
            "2.a.1.1",
            "1..1.1",
            "1.a b.1.1",
            "1.a.-1.1",
            "1.a.1.x",
            "1.a.1.1.5",
            "1.a.1.1.5.zz",
            &format!("{good}.1"),
            &format!("1.{}.1.1", "a".repeat(65)),
        ] {
            assert_eq!(ThreadChangeCursor::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_walk_keeps_the_floor_of_its_first_page() {
        let now = Timestamp::from_second(1_798_000_100).unwrap();
        let found = |marks: std::ops::Range<i64>| {
            marks
                .map(|mark| ThreadChangeMark {
                    mark,
                    thread: id(u128::try_from(mark).unwrap()),
                    removed: mark % 2 == 0,
                })
                .collect::<Vec<_>>()
        };
        let first = ThreadChangePage::new(&cursor(None), 800, now, found(733..736), 2);
        assert!(first.more);
        assert_eq!(
            (first.changed, first.removed),
            (vec![id(733)], vec![id(734)])
        );
        assert_eq!(
            (first.cursor.floor, first.cursor.at),
            (800, Some((734, id(734))))
        );
        let last = ThreadChangePage::new(&first.cursor, 900, now, found(735..736), 2);
        assert!(!last.more);
        assert_eq!((last.cursor.floor, last.cursor.at), (800, None));
    }
}
