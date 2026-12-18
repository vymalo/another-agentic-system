//! A voice note as a WAV file: Ogg Opus or Ogg Vorbis in, 16 kHz mono 16-bit PCM out.
//!
//! The model gateway's transcription reads WAV only, and a voice note is Ogg (`audio/ogg`, read from
//! its first page by the file ingest). This module is the whole conversion, in pure Rust: the Ogg
//! pages are read by [`ogg`], Opus is decoded by `opus-decoder` (no `unsafe`, RFC 8251) straight to
//! 16 kHz, Vorbis by `lewton`, then mixed down to mono and brought to 16 kHz by [`resample`].
//!
//! The bytes are the person's, so they are untrusted: nothing here panics on them (the Vorbis
//! decoder runs under `catch_unwind` all the same), and the output is bounded by `max_seconds`
//! while it is made, so a small file cannot become a large one.

mod ogg;

use std::panic::{AssertUnwindSafe, catch_unwind};

/// The rate of the WAV: what a speech model wants, and enough for speech.
pub(crate) const SAMPLE_RATE: u32 = 16_000;

/// Why a voice note could not be made into a WAV.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum VoiceError {
    /// Not an Ogg stream, or a stream whose pages are broken.
    #[error("the voice note is not a readable Ogg stream")]
    NotOgg,
    /// An Ogg stream of a codec this does not decode, or an Opus layout it does not (surround).
    #[error("the voice note is not Opus or Vorbis, or has a layout that is not supported")]
    Unsupported,
    /// The codec stream is broken.
    #[error("the voice note could not be decoded")]
    Corrupt,
    /// It holds more than the longest note allowed.
    #[error("the voice note is longer than {0} seconds")]
    TooLong(u32),
    /// It holds no sound.
    #[error("the voice note holds no audio")]
    Empty,
}

/// A voice note decoded.
#[derive(Debug)]
pub(crate) struct Wav {
    /// The WAV file: a 44-byte header and 16-bit little-endian samples.
    pub(crate) bytes: Vec<u8>,
}

/// The WAV of the Ogg `data`, at most `max_seconds` long.
///
/// CPU work in proportion to the input: the caller runs it off the async threads.
pub(crate) fn ogg_to_wav(data: &[u8], max_seconds: u32) -> Result<Wav, VoiceError> {
    let packets = ogg::packets(data)?;
    let first = packets.first().ok_or(VoiceError::NotOgg)?;
    let mono = if first.starts_with(b"OpusHead") {
        decode_opus(&packets, max_seconds)?
    } else if first.starts_with(b"\x01vorbis") {
        // The decoder is not written for hostile bytes as the Opus one is: a panic in it is an
        // unreadable note, never a crashed worker.
        catch_unwind(AssertUnwindSafe(|| decode_vorbis(&packets, max_seconds)))
            .map_err(|_| VoiceError::Corrupt)??
    } else {
        return Err(VoiceError::Unsupported);
    };
    if mono.is_empty() {
        return Err(VoiceError::Empty);
    }
    Ok(Wav { bytes: wav(&mono) })
}

/// Most samples a note of `max_seconds` holds at `rate`.
fn cap(rate: u32, max_seconds: u32) -> usize {
    usize::try_from(u64::from(rate) * u64::from(max_seconds)).unwrap_or(usize::MAX)
}

fn decode_opus(packets: &[Vec<u8>], max_seconds: u32) -> Result<Vec<i16>, VoiceError> {
    let head = &packets[0];
    // RFC 7845 section 5.1: `OpusHead`, version, channels, pre-skip, input rate, gain, mapping family.
    if head.len() < 19 || head[8] >> 4 != 0 {
        return Err(VoiceError::Unsupported);
    }
    let channels = usize::from(head[9]);
    let mapping_family = head[18];
    if !(1..=2).contains(&channels) || mapping_family != 0 {
        return Err(VoiceError::Unsupported);
    }
    // in 48 kHz samples; the output is 16 kHz
    let pre_skip = usize::from(u16::from_le_bytes([head[10], head[11]])) / 3;
    let gain_q8 = i16::from_le_bytes([head[16], head[17]]);
    let gain = 10f32.powf(f32::from(gain_q8) / (20.0 * 256.0));
    let mut decoder = opus_decoder::OpusDecoder::new(SAMPLE_RATE, channels)
        .map_err(|_| VoiceError::Unsupported)?;
    // the longest frame is 120 ms
    let mut frame = vec![0i16; (SAMPLE_RATE as usize * 120 / 1000) * channels];
    let limit = cap(SAMPLE_RATE, max_seconds);
    let mut out: Vec<i16> = Vec::new();
    let mut to_skip = pre_skip;
    // the second packet is the tags
    for packet in packets.iter().skip(2) {
        let n = decoder
            .decode(packet, &mut frame, false)
            .map_err(|_| VoiceError::Corrupt)?;
        for sample in frame[..n * channels].chunks_exact(channels) {
            if to_skip > 0 {
                to_skip -= 1;
                continue;
            }
            let sum: i32 = sample.iter().map(|s| i32::from(*s)).sum();
            let mixed = sum as f32 / channels as f32 * gain;
            out.push(mixed.clamp(-32768.0, 32767.0) as i16);
        }
        if out.len() > limit {
            return Err(VoiceError::TooLong(max_seconds));
        }
    }
    Ok(out)
}

fn decode_vorbis(packets: &[Vec<u8>], max_seconds: u32) -> Result<Vec<i16>, VoiceError> {
    use lewton::audio::{PreviousWindowRight, read_audio_packet};
    use lewton::header::{read_header_ident, read_header_setup};
    let [ident, _comment, setup, audio @ ..] = packets else {
        return Err(VoiceError::Corrupt);
    };
    let ident = read_header_ident(ident).map_err(|_| VoiceError::Corrupt)?;
    let setup = read_header_setup(
        setup,
        ident.audio_channels,
        (ident.blocksize_0, ident.blocksize_1),
    )
    .map_err(|_| VoiceError::Corrupt)?;
    let channels = usize::from(ident.audio_channels);
    let rate = ident.audio_sample_rate;
    if channels == 0 || !(8_000..=192_000).contains(&rate) {
        return Err(VoiceError::Unsupported);
    }
    let limit = cap(rate, max_seconds);
    let mut previous = PreviousWindowRight::new();
    let mut native: Vec<i16> = Vec::new();
    for packet in audio {
        let decoded = read_audio_packet(&ident, &setup, packet, &mut previous)
            .map_err(|_| VoiceError::Corrupt)?;
        let len = decoded.first().map_or(0, Vec::len);
        for i in 0..len {
            let sum: i32 = decoded
                .iter()
                .map(|channel| i32::from(channel.get(i).copied().unwrap_or(0)))
                .sum();
            native.push(i16::try_from(sum / channels as i32).unwrap_or(0));
        }
        if native.len() > limit {
            return Err(VoiceError::TooLong(max_seconds));
        }
    }
    Ok(resample(&native, rate))
}

/// `samples` at `rate` brought to [`SAMPLE_RATE`]: the mean of each window of input samples when
/// the rate goes down (a box filter, enough for speech), linear interpolation when it goes up.
pub(crate) fn resample(samples: &[i16], rate: u32) -> Vec<i16> {
    if rate == SAMPLE_RATE || samples.is_empty() {
        return samples.to_vec();
    }
    let step = f64::from(rate) / f64::from(SAMPLE_RATE);
    let count = (samples.len() as f64 / step).floor() as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let at = i as f64 * step;
        let value = if step > 1.0 {
            let from = at.floor() as usize;
            let to = ((at + step).ceil() as usize)
                .min(samples.len())
                .max(from + 1);
            let window = &samples[from..to];
            window.iter().map(|s| f64::from(*s)).sum::<f64>() / window.len() as f64
        } else {
            let from = at.floor() as usize;
            let next = (from + 1).min(samples.len() - 1);
            let frac = at - from as f64;
            f64::from(samples[from]) * (1.0 - frac) + f64::from(samples[next]) * frac
        };
        out.push(value.round().clamp(-32768.0, 32767.0) as i16);
    }
    out
}

/// A WAV file of `mono` at [`SAMPLE_RATE`]: RIFF, `fmt ` (PCM, 1 channel, 16 bits), `data`.
fn wav(mono: &[i16]) -> Vec<u8> {
    let data_len = u32::try_from(mono.len() * 2).unwrap_or(u32::MAX - 36);
    let mut out = Vec::with_capacity(44 + mono.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in mono {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;
