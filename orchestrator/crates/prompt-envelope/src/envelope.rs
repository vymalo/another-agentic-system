//! The shape of a person's prompt envelope, a `COSE_Sign1` (RFC 9052; ADR 0120), the only form
//! there is. Shape and the two members the orchestrator reads, `iat` and `p`: no key is looked up
//! and no signature is checked.
//!
//! The form is the profile of the envelope: the untagged array
//! `[protected, {}, p, signature]` as base64url without padding, where
//!
//! - `protected` is a byte string holding the map `{4: kid, 15: {6: iat, 7: nonce}}`, `kid` and
//!   `nonce` of 8 bytes, `iat` an unsigned integer, the keys in that order;
//! - the unprotected header is the empty map;
//! - the payload `p` is attached, 32 bytes (the hash of what only the chat request holds);
//! - the signature is 64 bytes (`r || s` of P-256, or Ed25519).
//!
//! The encoding is deterministic CBOR: integers and lengths in the shortest form, definite
//! lengths, no tag. A value that differs in any of these is not the profile, and is refused here
//! as a verifier would refuse it. Written from that profile; no decoder of another project is
//! used.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// The length of `kid` and of the nonce.
const ID_LEN: usize = 8;
/// The length of the attached payload.
const PAYLOAD_LEN: usize = 32;
/// The length of the signature.
const SIGNATURE_LEN: usize = 64;

/// A reader of the few CBOR items the profile has, strict about their form.
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

/// A CBOR item's major type and argument.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Major {
    Unsigned,
    Bytes,
    Text,
    Array,
    Map,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Reader { bytes, at: 0 }
    }

    pub(crate) fn done(&self) -> bool {
        self.at == self.bytes.len()
    }

    /// The head of the next item: its major type and its argument, in the shortest form.
    fn head(&mut self) -> Option<(Major, u64)> {
        let first = *self.bytes.get(self.at)?;
        self.at += 1;
        let major = match first >> 5 {
            0 => Major::Unsigned,
            2 => Major::Bytes,
            3 => Major::Text,
            4 => Major::Array,
            5 => Major::Map,
            // negative, tag, simple, float: not in the profile
            _ => return None,
        };
        let info = first & 0x1f;
        let (argument, least): (u64, u64) = match info {
            0..=23 => (u64::from(info), 0),
            24..=27 => {
                let width = 1usize << (info - 24);
                let slice = self.bytes.get(self.at..self.at.checked_add(width)?)?;
                self.at += width;
                let value = slice.iter().fold(0u64, |acc, b| (acc << 8) | u64::from(*b));
                let least = match info {
                    24 => 24,
                    25 => 1 << 8,
                    26 => 1 << 16,
                    _ => 1 << 32,
                };
                (value, least)
            }
            // an indefinite length, or a reserved value
            _ => return None,
        };
        // the shortest form: a longer encoding of a smaller number is not deterministic
        (argument >= least).then_some((major, argument))
    }

    pub(crate) fn expect(&mut self, major: Major, argument: u64) -> Option<()> {
        (self.head()? == (major, argument)).then_some(())
    }

    pub(crate) fn unsigned(&mut self) -> Option<u64> {
        match self.head()? {
            (Major::Unsigned, n) => Some(n),
            _ => None,
        }
    }

    /// A byte string of exactly `len` bytes.
    fn bytes_of(&mut self, len: usize) -> Option<&'a [u8]> {
        self.expect(Major::Bytes, len as u64)?;
        let slice = self.bytes.get(self.at..self.at.checked_add(len)?)?;
        self.at += len;
        Some(slice)
    }

    /// A byte string of any length (the protected header's).
    fn any_bytes(&mut self) -> Option<&'a [u8]> {
        self.string(Major::Bytes)
    }

    /// A text string.
    pub(crate) fn text(&mut self) -> Option<&'a str> {
        std::str::from_utf8(self.string(Major::Text)?).ok()
    }

    /// A string of the major type `major`, of any length.
    fn string(&mut self, major: Major) -> Option<&'a [u8]> {
        let (found, len) = self.head()?;
        if found != major {
            return None;
        }
        let len = usize::try_from(len).ok()?;
        let slice = self.bytes.get(self.at..self.at.checked_add(len)?)?;
        self.at += len;
        Some(slice)
    }
}

/// `{4: kid, 15: {6: iat, 7: nonce}}`, and nothing after it. Returns `iat`.
fn protected_header(bytes: &[u8]) -> Option<u64> {
    let mut r = Reader::new(bytes);
    r.expect(Major::Map, 2)?;
    r.expect(Major::Unsigned, 4)?;
    r.bytes_of(ID_LEN)?;
    r.expect(Major::Unsigned, 15)?;
    r.expect(Major::Map, 2)?;
    r.expect(Major::Unsigned, 6)?;
    let iat = r.unsigned()?;
    r.expect(Major::Unsigned, 7)?;
    r.bytes_of(ID_LEN)?;
    r.done().then_some(iat)
}

/// What the orchestrator reads of a person's envelope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Envelope {
    /// The envelope's `iat`, whole seconds since the Unix epoch.
    pub iat: u64,
    /// The attached payload `p`: `SHA-256` of the CBOR preimage ([`crate::Binding`]).
    pub p: [u8; 32],
}

/// Reads `value`, an envelope as base64url without padding. `None` for anything that is not the
/// profile, a compact JWS included (it holds a dot, which base64url has not).
pub(crate) fn parse(value: &str) -> Option<Envelope> {
    let (iat, payload) = open(value)?;
    let p: [u8; PAYLOAD_LEN] = payload.try_into().ok()?;
    Some(Envelope { iat, p })
}

/// Reads `value`, an envelope whose attached payload has any length: its `iat` and the payload.
pub(crate) fn open(value: &str) -> Option<(u64, Vec<u8>)> {
    let bytes = URL_SAFE_NO_PAD.decode(value).ok()?;
    let mut r = Reader::new(&bytes);
    r.expect(Major::Array, 4)?;
    let iat = protected_header(r.any_bytes()?)?;
    r.expect(Major::Map, 0)?;
    let payload = r.any_bytes()?.to_vec();
    r.bytes_of(SIGNATURE_LEN)?;
    r.done().then_some((iat, payload))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) mod tests {
    use super::*;

    fn is_cose_envelope(value: &str) -> bool {
        parse(value).is_some()
    }

    /// A head in the shortest form.
    pub(crate) fn head(major: u8, argument: u64) -> Vec<u8> {
        let major = major << 5;
        match argument {
            0..=23 => vec![major | u8::try_from(argument).unwrap()],
            24..=0xff => vec![major | 24, u8::try_from(argument).unwrap()],
            0x100..=0xffff => {
                let mut v = vec![major | 25];
                v.extend_from_slice(&u16::try_from(argument).unwrap().to_be_bytes());
                v
            }
            _ => {
                let mut v = vec![major | 26];
                v.extend_from_slice(&u32::try_from(argument).unwrap().to_be_bytes());
                v
            }
        }
    }

    fn bstr(content: &[u8]) -> Vec<u8> {
        let mut v = head(2, content.len() as u64);
        v.extend_from_slice(content);
        v
    }

    fn protected(iat: u64) -> Vec<u8> {
        let mut v = head(5, 2);
        v.extend(head(0, 4));
        v.extend(bstr(&[7; 8]));
        v.extend(head(0, 15));
        v.extend(head(5, 2));
        v.extend(head(0, 6));
        v.extend(head(0, iat));
        v.extend(head(0, 7));
        v.extend(bstr(&[9; 8]));
        v
    }

    /// An envelope of the profile, built here and not by any decoder.
    pub(crate) fn envelope(iat: u64) -> Vec<u8> {
        envelope_of(iat, &[1; 32])
    }

    /// An envelope with the attached payload `payload`.
    pub(crate) fn envelope_of(iat: u64, payload: &[u8]) -> Vec<u8> {
        let mut v = head(4, 4);
        v.extend(bstr(&protected(iat)));
        v.extend(head(5, 0));
        v.extend(bstr(payload));
        v.extend(bstr(&[2; 64]));
        v
    }

    fn b64(bytes: &[u8]) -> String {
        URL_SAFE_NO_PAD.encode(bytes)
    }

    #[test]
    fn an_envelope_of_the_profile_is_one() {
        for iat in [0, 23, 24, 255, 256, 65_535, 65_536, 1_800_000_000] {
            assert!(is_cose_envelope(&b64(&envelope(iat))), "{iat}");
        }
    }

    #[test]
    fn anything_that_is_not_the_profile_is_not() {
        let good = envelope(1_800_000_000);
        // padding, another alphabet, a dot, text that is not base64url, nothing
        let text = b64(&good);
        for bad in [
            format!("{text}="),
            text.replace('-', "+").replace('_', "/") + "+",
            format!("{text}.x"),
            "not base64!".to_owned(),
            String::new(),
        ] {
            assert!(!is_cose_envelope(&bad), "{bad:?}");
        }
        // a tag in front, a trailing byte, a cut
        let mut tagged = vec![0xd2];
        tagged.extend(&good);
        let mut trailing = good.clone();
        trailing.push(0);
        for bad in [
            tagged,
            trailing,
            good[..good.len() - 1].to_vec(),
            Vec::new(),
        ] {
            assert!(!is_cose_envelope(&b64(&bad)));
        }
    }

    #[test]
    fn every_member_of_the_profile_is_held_to_its_form() {
        let swap = |at: usize, with: u8| {
            let mut v = envelope(1_800_000_000);
            v[at] = with;
            b64(&v)
        };
        // array of 3, an unprotected header that is not empty, a wrong payload or signature length
        assert!(!is_cose_envelope(&swap(0, 0x83)));
        let mut not_empty = head(4, 4);
        not_empty.extend(bstr(&protected(1)));
        not_empty.extend([0xa1, 0x01, 0x01]);
        not_empty.extend(bstr(&[1; 32]));
        not_empty.extend(bstr(&[2; 64]));
        assert!(!is_cose_envelope(&b64(&not_empty)));
        for (payload, signature) in [(31, 64), (33, 64), (32, 63), (32, 65), (0, 64)] {
            let mut v = head(4, 4);
            v.extend(bstr(&protected(1)));
            v.extend(head(5, 0));
            v.extend(bstr(&vec![1; payload]));
            v.extend(bstr(&vec![2; signature]));
            assert!(!is_cose_envelope(&b64(&v)), "{payload} {signature}");
        }
        // a null payload is a detached message, not an envelope
        let mut detached = head(4, 4);
        detached.extend(bstr(&protected(1)));
        detached.extend(head(5, 0));
        detached.push(0xf6);
        detached.extend(bstr(&[2; 64]));
        assert!(!is_cose_envelope(&b64(&detached)));
    }

    #[test]
    fn the_protected_header_is_exactly_kid_and_the_cwt_claims() {
        let build = |inner: Vec<u8>| {
            let mut v = head(4, 4);
            v.extend(bstr(&inner));
            v.extend(head(5, 0));
            v.extend(bstr(&[1; 32]));
            v.extend(bstr(&[2; 64]));
            b64(&v)
        };
        assert!(is_cose_envelope(&build(protected(5))));
        // an explicit alg (label 1) first
        let mut with_alg = head(5, 3);
        with_alg.extend(head(0, 1));
        with_alg.extend(head(1, 18)); // -19
        with_alg.extend(&protected(5)[1..]);
        assert!(!is_cose_envelope(&build(with_alg)));
        // a kid or nonce of the wrong length, a missing label, a trailing byte, keys out of order
        let mut short_kid = head(5, 2);
        short_kid.extend(head(0, 4));
        short_kid.extend(bstr(&[7; 7]));
        short_kid.extend(&protected(5)[12..]);
        assert!(!is_cose_envelope(&build(short_kid)));
        let mut one = head(5, 1);
        one.extend(head(0, 4));
        one.extend(bstr(&[7; 8]));
        assert!(!is_cose_envelope(&build(one)));
        let mut trailing = protected(5);
        trailing.push(0);
        assert!(!is_cose_envelope(&build(trailing)));
        let mut unordered = head(5, 2);
        unordered.extend(head(0, 15));
        unordered.extend(head(5, 2));
        unordered.extend(head(0, 6));
        unordered.extend(head(0, 5));
        unordered.extend(head(0, 7));
        unordered.extend(bstr(&[9; 8]));
        unordered.extend(head(0, 4));
        unordered.extend(bstr(&[7; 8]));
        assert!(!is_cose_envelope(&build(unordered)));
    }

    #[test]
    fn a_number_that_is_not_in_its_shortest_form_is_refused() {
        // iat 5 written in one byte after 24 instead of in the head
        let mut long_iat = head(5, 2);
        long_iat.extend(head(0, 4));
        long_iat.extend(bstr(&[7; 8]));
        long_iat.extend(head(0, 15));
        long_iat.extend(head(5, 2));
        long_iat.extend(head(0, 6));
        long_iat.extend([0x18, 0x05]);
        long_iat.extend(head(0, 7));
        long_iat.extend(bstr(&[9; 8]));
        let mut v = head(4, 4);
        v.extend(bstr(&long_iat));
        v.extend(head(5, 0));
        v.extend(bstr(&[1; 32]));
        v.extend(bstr(&[2; 64]));
        assert!(!is_cose_envelope(&b64(&v)));
        // a length of the payload in two bytes
        let mut w = head(4, 4);
        w.extend(bstr(&protected(5)));
        w.extend(head(5, 0));
        w.extend([0x59, 0x00, 0x20]);
        w.extend([1u8; 32]);
        w.extend(bstr(&[2; 64]));
        assert!(!is_cose_envelope(&b64(&w)));
        // indefinite array
        let mut x = vec![0x9f];
        x.extend(bstr(&protected(5)));
        x.extend(head(5, 0));
        x.extend(bstr(&[1; 32]));
        x.extend(bstr(&[2; 64]));
        x.push(0xff);
        assert!(!is_cose_envelope(&b64(&x)));
    }

    #[test]
    fn it_is_what_the_other_form_is_not() {
        // a compact JWS has dots, a COSE envelope never does
        assert!(!b64(&envelope(1)).contains('.'));
        assert!(!is_cose_envelope("eyJhbGciOiJFUzI1NiJ9..c2ln-_x"));
    }
}
