//! The packets of the first logical stream of an Ogg file (RFC 3533).

use super::VoiceError;

/// The capture pattern, version, header type, granule, serial, sequence and checksum, then the
/// segment count: 27 bytes.
const PAGE_HEADER: usize = 27;
/// A packet longer than this is not a voice note's (Opus packets are at most about 1.3 KB, a Vorbis
/// setup header a few KB): it ends the read as corrupt, so a hostile stream cannot grow one packet
/// without bound.
const MAX_PACKET: usize = 1 << 20;

/// The packets of the stream that opens the file, in order. Pages of any other stream (a chained or
/// multiplexed file) are skipped; the read ends at the end-of-stream page. The checksum of a page
/// is not verified: a damaged page makes the codec fail, which is as good as a refusal.
pub(super) fn packets(data: &[u8]) -> Result<Vec<Vec<u8>>, VoiceError> {
    let mut packets: Vec<Vec<u8>> = Vec::new();
    let mut partial: Vec<u8> = Vec::new();
    let mut serial: Option<[u8; 4]> = None;
    let mut at = 0;
    while at < data.len() {
        let header = data
            .get(at..at + PAGE_HEADER)
            .filter(|h| h.starts_with(b"OggS") && h[4] == 0)
            .ok_or(VoiceError::NotOgg)?;
        let kind = header[5];
        let page_serial: [u8; 4] = [header[14], header[15], header[16], header[17]];
        let segments = usize::from(header[26]);
        let table = data
            .get(at + PAGE_HEADER..at + PAGE_HEADER + segments)
            .ok_or(VoiceError::NotOgg)?;
        let body_len: usize = table.iter().map(|b| usize::from(*b)).sum();
        let body_at = at + PAGE_HEADER + segments;
        let body = data
            .get(body_at..body_at + body_len)
            .ok_or(VoiceError::NotOgg)?;
        at = body_at + body_len;
        match serial {
            None if kind & 0x02 != 0 => serial = Some(page_serial),
            None => return Err(VoiceError::NotOgg),
            Some(s) if s != page_serial => continue,
            Some(_) => {}
        }
        let mut offset = 0;
        for lace in table {
            let lace = usize::from(*lace);
            partial.extend_from_slice(&body[offset..offset + lace]);
            offset += lace;
            if partial.len() > MAX_PACKET {
                return Err(VoiceError::Corrupt);
            }
            // a lace of 255 means the packet goes on, in this page or the next
            if lace < 255 {
                packets.push(std::mem::take(&mut partial));
            }
        }
        if kind & 0x04 != 0 {
            break;
        }
    }
    if packets.is_empty() {
        return Err(VoiceError::NotOgg);
    }
    Ok(packets)
}
