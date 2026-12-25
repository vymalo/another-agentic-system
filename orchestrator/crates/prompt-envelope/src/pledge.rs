//! The pledge of a shared project's owner (ADR 0139): their signed word that the project's work counts for them, up to a
//! limit a month.
//!
//! It is the envelope of a prompt ([`crate::envelope`]) with another payload. The payload is the deterministic CBOR array
//! `["project-pledge/v1", project, owner, revision, monthly_limit, person_limit, currency]`: the first three and the
//! currency are text strings, the numbers unsigned integers. `project` is the project's id and `owner` the `personId` of
//! the owner in it, both UUIDs in their 36-character form. The limits are millionths of the currency's unit, and
//! `person_limit` is 0 when there is none.
//!
//! Neither envelope can stand for the other: a prompt's payload is 32 bytes, and a pledge's is always longer.
//!
//! As for a prompt, no signature is checked here. The model gateway checks it before it counts anything for the owner.

use crate::envelope::{Major, Reader, open};
use crate::presence::{MAX_AGE_SECS, MAX_AHEAD_SECS, MAX_ENVELOPE_LEN};

/// The first member of a pledge's payload.
pub const PLEDGE_TYPE: &str = "project-pledge/v1";

/// The length of a UUID's text.
const UUID_LEN: usize = 36;

/// The largest amount or revision: what a signed 64-bit column holds.
const MAX_NUMBER: u64 = i64::MAX as u64;

/// What a pledge says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pledge {
    /// The project's id.
    pub project: String,
    /// The owner's `personId` in the project.
    pub owner: String,
    /// Higher than every revision the owner signed for the project before.
    pub revision: u64,
    /// The most the project may use in a month, in millionths. Zero ends the pledge.
    pub monthly_limit: u64,
    /// The most one person may use of it in a month, in millionths.
    pub person_limit: Option<u64>,
    /// The currency's three capital letters.
    pub currency: String,
    /// When it was signed, whole seconds since the Unix epoch.
    pub iat: u64,
}

/// Why a statement is not a pledge that can be kept now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PledgeError {
    /// It is not an envelope of the profile, or its payload is not a pledge's.
    #[error("the statement is not a pledge")]
    Malformed,
    /// It was signed more than [`MAX_AGE_SECS`] ago.
    #[error("the pledge is too old")]
    Expired,
    /// It is dated more than [`MAX_AHEAD_SECS`] ahead.
    #[error("the pledge is dated in the future")]
    Ahead,
}

/// Reads `statement`, an envelope as base64url without padding, at `now` (whole seconds since the Unix epoch).
///
/// # Errors
/// [`PledgeError`].
pub fn read_pledge(statement: &str, now: u64) -> Result<Pledge, PledgeError> {
    if statement.len() > MAX_ENVELOPE_LEN {
        return Err(PledgeError::Malformed);
    }
    let (iat, payload) = open(statement).ok_or(PledgeError::Malformed)?;
    let pledge = payload_of(&payload, iat).ok_or(PledgeError::Malformed)?;
    if iat.saturating_add(MAX_AGE_SECS) < now {
        return Err(PledgeError::Expired);
    }
    if iat > now.saturating_add(MAX_AHEAD_SECS) {
        return Err(PledgeError::Ahead);
    }
    Ok(pledge)
}

fn payload_of(payload: &[u8], iat: u64) -> Option<Pledge> {
    let mut r = Reader::new(payload);
    r.expect(Major::Array, 7)?;
    if r.text()? != PLEDGE_TYPE {
        return None;
    }
    let id = |r: &mut Reader<'_>| r.text().filter(|t| t.len() == UUID_LEN).map(str::to_owned);
    let number = |r: &mut Reader<'_>| r.unsigned().filter(|n| *n <= MAX_NUMBER);
    let pledge = Pledge {
        project: id(&mut r)?,
        owner: id(&mut r)?,
        revision: number(&mut r)?,
        monthly_limit: number(&mut r)?,
        person_limit: Some(number(&mut r)?).filter(|limit| *limit > 0),
        currency: r
            .text()
            .filter(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()))?
            .to_owned(),
        iat,
    };
    r.done().then_some(pledge)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    use super::*;
    use crate::envelope::tests::{envelope, envelope_of, head};

    const PROJECT: &str = "0195f3a0-0000-7000-8000-000000000001";
    const OWNER: &str = "0195f3a0-0000-7000-8000-000000000002";
    const NOW: u64 = 1_800_000_000;

    fn text(value: &str) -> Vec<u8> {
        let mut v = head(3, value.len() as u64);
        v.extend(value.as_bytes());
        v
    }

    fn payload(kind: &str, project: &str, numbers: [u64; 3], currency: &str) -> Vec<u8> {
        let mut v = head(4, 7);
        v.extend(text(kind));
        v.extend(text(project));
        v.extend(text(OWNER));
        for n in numbers {
            v.extend(head(0, n));
        }
        v.extend(text(currency));
        v
    }

    fn signed(payload: &[u8]) -> String {
        URL_SAFE_NO_PAD.encode(envelope_of(NOW, payload))
    }

    #[test]
    fn a_pledge_reads_back() {
        let numbers = [3, 20_000_000, 2_000_000];
        let statement = signed(&payload(PLEDGE_TYPE, PROJECT, numbers, "EUR"));
        let pledge = read_pledge(&statement, NOW).unwrap();
        assert_eq!(
            pledge,
            Pledge {
                project: PROJECT.to_owned(),
                owner: OWNER.to_owned(),
                revision: 3,
                monthly_limit: 20_000_000,
                person_limit: Some(2_000_000),
                currency: "EUR".to_owned(),
                iat: NOW,
            }
        );
        let none = signed(&payload(PLEDGE_TYPE, PROJECT, [3, 0, 0], "EUR"));
        assert_eq!(read_pledge(&none, NOW).unwrap().person_limit, None);
    }

    #[test]
    fn it_is_held_to_the_window_of_a_prompt() {
        let statement = signed(&payload(PLEDGE_TYPE, PROJECT, [1, 1, 0], "EUR"));
        assert!(read_pledge(&statement, NOW + MAX_AGE_SECS).is_ok());
        assert!(read_pledge(&statement, NOW - MAX_AHEAD_SECS).is_ok());
        let late = read_pledge(&statement, NOW + MAX_AGE_SECS + 1);
        assert_eq!(late, Err(PledgeError::Expired));
        let early = read_pledge(&statement, NOW - MAX_AHEAD_SECS - 1);
        assert_eq!(early, Err(PledgeError::Ahead));
    }

    #[test]
    fn a_prompt_is_no_pledge_and_a_pledge_is_no_prompt() {
        let prompt = URL_SAFE_NO_PAD.encode(envelope(NOW));
        assert_eq!(read_pledge(&prompt, NOW), Err(PledgeError::Malformed));
        let pledge = signed(&payload(PLEDGE_TYPE, PROJECT, [1, 1, 0], "EUR"));
        assert_eq!(crate::envelope::parse(&pledge), None);
    }

    #[test]
    fn anything_else_is_malformed() {
        let mut trailing = payload(PLEDGE_TYPE, PROJECT, [1, 1, 0], "EUR");
        trailing.push(0);
        for bad in [
            payload("project-pledge/v2", PROJECT, [1, 1, 0], "EUR"),
            payload(PLEDGE_TYPE, "pr-1", [1, 1, 0], "EUR"),
            payload(PLEDGE_TYPE, PROJECT, [1, 1, 0], "eur"),
            payload(PLEDGE_TYPE, PROJECT, [1, 1, 0], "EURO"),
            trailing,
            Vec::new(),
        ] {
            assert_eq!(read_pledge(&signed(&bad), NOW), Err(PledgeError::Malformed));
        }
        for bad in ["", "abc", "not base64!", &"A".repeat(MAX_ENVELOPE_LEN + 1)] {
            assert_eq!(read_pledge(bad, NOW), Err(PledgeError::Malformed));
        }
    }
}
