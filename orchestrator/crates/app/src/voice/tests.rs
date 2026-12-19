use super::*;

const OPUS: &[u8] = include_bytes!("../../tests/fixtures/voice-opus.ogg");
const VORBIS: &[u8] = include_bytes!("../../tests/fixtures/voice-vorbis.ogg");

/// The samples of a WAV this module wrote.
fn samples(wav: &Wav) -> Vec<i16> {
    assert_eq!(&wav.bytes[..4], b"RIFF");
    assert_eq!(&wav.bytes[8..16], b"WAVEfmt ");
    assert_eq!(u16::from_le_bytes([wav.bytes[20], wav.bytes[21]]), 1, "PCM");
    assert_eq!(
        u16::from_le_bytes([wav.bytes[22], wav.bytes[23]]),
        1,
        "mono"
    );
    assert_eq!(
        u32::from_le_bytes(wav.bytes[24..28].try_into().unwrap()),
        SAMPLE_RATE
    );
    assert_eq!(u16::from_le_bytes([wav.bytes[34], wav.bytes[35]]), 16);
    assert_eq!(&wav.bytes[36..40], b"data");
    let len = u32::from_le_bytes(wav.bytes[40..44].try_into().unwrap()) as usize;
    assert_eq!(len, wav.bytes.len() - 44);
    assert_eq!(
        u32::from_le_bytes(wav.bytes[4..8].try_into().unwrap()) as usize,
        wav.bytes.len() - 8
    );
    wav.bytes[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b))
        .collect()
}

/// The power of `samples` at `hz` (the Goertzel filter), per sample.
fn power(samples: &[i16], hz: f64) -> f64 {
    let w = 2.0 * std::f64::consts::PI * hz / f64::from(SAMPLE_RATE);
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    for x in samples {
        let s = f64::from(*x) + 2.0 * w.cos() * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    (s1 * s1 + s2 * s2 - 2.0 * w.cos() * s1 * s2) / (samples.len() as f64).powi(2)
}

/// A tone of 440 Hz for half a second, at 16 kHz.
fn is_the_tone(samples: &[i16]) {
    let seconds = samples.len() as f64 / f64::from(SAMPLE_RATE);
    assert!((0.4..0.6).contains(&seconds), "{seconds} seconds");
    // the middle, past the codec's start-up
    let middle = &samples[2000..6000];
    let tone = power(middle, 440.0);
    assert!(tone > 1_000.0, "the tone is there: {tone}");
    for other in [200.0, 1_000.0, 2_500.0] {
        assert!(
            power(middle, other) * 50.0 < tone,
            "{other} Hz is not the tone"
        );
    }
}

#[test]
fn an_ogg_opus_note_is_a_16_khz_mono_wav_of_the_same_sound() {
    let wav = ogg_to_wav(OPUS, 120).unwrap();
    is_the_tone(&samples(&wav));
}

#[test]
fn an_ogg_vorbis_note_is_a_16_khz_mono_wav_of_the_same_sound() {
    let wav = ogg_to_wav(VORBIS, 120).unwrap();
    is_the_tone(&samples(&wav));
}

#[test]
fn a_note_over_the_duration_cap_is_refused_while_it_is_decoded() {
    assert_eq!(ogg_to_wav(OPUS, 0).unwrap_err(), VoiceError::TooLong(0));
    assert_eq!(ogg_to_wav(VORBIS, 0).unwrap_err(), VoiceError::TooLong(0));
    // a cap under the length of the note
    assert!(ogg_to_wav(OPUS, 1).is_ok());
}

#[test]
fn bytes_that_are_not_a_voice_note_are_an_error_and_never_a_panic() {
    assert_eq!(ogg_to_wav(b"", 120).unwrap_err(), VoiceError::NotOgg);
    assert_eq!(
        ogg_to_wav(b"hello, not ogg at all", 120).unwrap_err(),
        VoiceError::NotOgg
    );
    // cut anywhere, and with a byte changed anywhere, it never panics
    for cut in (0..OPUS.len()).step_by(37) {
        let _ = ogg_to_wav(&OPUS[..cut], 120);
    }
    for at in (0..VORBIS.len()).step_by(53) {
        let mut damaged = VORBIS.to_vec();
        damaged[at] ^= 0xa5;
        let _ = ogg_to_wav(&damaged, 120);
    }
    for at in (0..OPUS.len()).step_by(41) {
        let mut damaged = OPUS.to_vec();
        damaged[at] ^= 0x5a;
        let _ = ogg_to_wav(&damaged, 120);
    }
}

#[test]
fn an_ogg_stream_of_another_codec_is_unsupported() {
    // one page with a FLAC identification header
    let mut page = b"OggS\0\x02".to_vec();
    page.extend_from_slice(&[0; 8]); // granule
    page.extend_from_slice(&[1, 0, 0, 0]); // serial
    page.extend_from_slice(&[0; 4]); // sequence
    page.extend_from_slice(&[0; 4]); // checksum
    let packet = b"\x7fFLAC".to_vec();
    page.push(1);
    page.push(u8::try_from(packet.len()).unwrap());
    page.extend_from_slice(&packet);
    assert_eq!(ogg_to_wav(&page, 120).unwrap_err(), VoiceError::Unsupported);
}

#[test]
fn resampling_keeps_the_tone_and_changes_the_length() {
    let rate = 44_100u32;
    let tone: Vec<i16> = (0..rate / 2)
        .map(|i| {
            (8_000.0 * (2.0 * std::f64::consts::PI * 440.0 * f64::from(i) / f64::from(rate)).sin())
                as i16
        })
        .collect();
    let down = resample(&tone, rate);
    assert_eq!(down.len(), 8_000);
    assert!(power(&down[1000..5000], 440.0) > power(&down[1000..5000], 1_500.0) * 100.0);
    // the other way: 8 kHz to 16 kHz doubles it
    let up = resample(&[0, 100, 200, 300], 8_000);
    assert_eq!(up, vec![0, 50, 100, 150, 200, 250, 300, 300]);
    assert_eq!(resample(&down, SAMPLE_RATE), down);
}
