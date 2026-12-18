//! A voice note, transcribed for the agent (`tasks.transcription`).
//!
//! The owner's decision: a voice note is uploaded as `audio/ogg`, the orchestrator transcribes it,
//! the agent reads the text, and the audio stays attached. This is the second step. When a person's
//! message is sent to the agent, each of its files that is `audio/ogg` is decoded to a WAV
//! ([`crate::voice`]) and sent to the model gateway's transcription through the model port; the
//! words are put after the person's own text, marked as their dictated words. The file part is not
//! touched: the agent gets it as before.
//!
//! * **A cause, never a clock.** It runs only while a message that carries a voice note is being
//!   sent. Nothing polls and no timer is armed.
//! * **A switch, on by default**, and every call is billed: one call for each note, no retry of a
//!   failed call. A retried send of the same message asks again, as it asks the agent again.
//! * **Bounded.** A note over `maxBytes` is not read from the store, one over `maxSeconds` stops the
//!   decoding while it is made, and at most [`MAX_NOTES`] notes of a message are transcribed.
//! * **Never a failed send.** Whatever goes wrong (no signed prompt, a file that is not Ogg Opus or
//!   Vorbis, a gateway that is down or refuses) the agent gets the file alone and a short note that
//!   it could not be transcribed. The log of the process says why, never the words or the bytes.

use orch_core::UserId;
use orch_ports::{
    ChatModel, ModelError, OutboxItem, Ports, RunBindings, SendFile, TranscribeRequest,
};

use super::Dispatcher;
use crate::voice::{VoiceError, ogg_to_wav};

/// The media type of a voice note: what the file ingest gives an Ogg stream of Opus or Vorbis.
const VOICE_MEDIA_TYPE: &str = "audio/ogg";
/// Most voice notes of one message that are transcribed; a larger number is more than a person
/// dictates, and each is billed.
const MAX_NOTES: usize = 4;

/// Why a note was not transcribed: for the log of the process, never the agent's note.
enum Failure {
    NoSignedPrompt,
    NotThere,
    TooLarge,
    Voice(VoiceError),
    Model(ModelError),
    Timeout,
    Empty,
}

impl<P: Ports, B: RunBindings> Dispatcher<P, B> {
    /// `text`, the person's words, with the transcript of each voice note among `files` after
    /// them; or `text` as it is when the task is off or no file is a voice note.
    pub(super) async fn with_dictation(
        &self,
        row: &OutboxItem,
        owner: &UserId,
        files: &[SendFile],
        signed_prompt: Option<&orch_core::SignedPrompt>,
        text: String,
    ) -> String {
        let settings = self.app.transcription();
        if !settings.enabled {
            return text;
        }
        let mut text = text;
        let notes = files.iter().filter(|f| f.media_type == VOICE_MEDIA_TYPE);
        for (n, file) in notes.enumerate() {
            let name = file.filename.as_deref().unwrap_or("voice note");
            let outcome = if n >= MAX_NOTES {
                Err(Failure::TooLarge)
            } else {
                self.transcribe_note(owner, file, signed_prompt).await
            };
            match outcome {
                Ok(words) => text.push_str(&dictation(name, &words)),
                Err(failure) => {
                    tracing::warn!(
                        id = %row.id,
                        thread = %row.thread_id,
                        reason = failure.describe(),
                        "a voice note was sent to the agent without its transcript"
                    );
                    text.push_str(&not_transcribed(name));
                }
            }
        }
        text
    }

    /// The words of one voice note.
    async fn transcribe_note(
        &self,
        owner: &UserId,
        file: &SendFile,
        signed_prompt: Option<&orch_core::SignedPrompt>,
    ) -> Result<String, Failure> {
        let settings = self.app.transcription();
        let Some(signed) = signed_prompt else {
            return Err(Failure::NoSignedPrompt);
        };
        if file.size > settings.max_bytes {
            return Err(Failure::TooLarge);
        }
        let bytes = self
            .app
            .read_own_file(owner, &file.file_id, settings.max_bytes)
            .await
            .ok()
            .flatten()
            .ok_or(Failure::NotThere)?;
        let seconds = settings.max_seconds;
        // CPU work in proportion to the file: not on the async threads
        let wav = tokio::task::spawn_blocking(move || ogg_to_wav(&bytes, seconds))
            .await
            .map_err(|_| Failure::Voice(VoiceError::Corrupt))?
            .map_err(Failure::Voice)?;
        let request = TranscribeRequest {
            endpoint: settings.endpoint.clone(),
            model: settings.model.clone(),
            wav: wav.bytes,
            signed_prompt: Some(signed.clone()),
            timeout: Some(settings.timeout),
        };
        let words = tokio::time::timeout(
            settings.timeout,
            self.app.ports().model().transcribe(&request),
        )
        .await
        .map_err(|_| Failure::Timeout)?
        .map_err(Failure::Model)?;
        let words = words.trim();
        if words.is_empty() {
            return Err(Failure::Empty);
        }
        Ok(words.to_owned())
    }
}

impl Failure {
    /// What went wrong, for the log.
    fn describe(&self) -> String {
        match self {
            Failure::NoSignedPrompt => "the message has no signed prompt".to_owned(),
            Failure::NotThere => "the file is not in the store".to_owned(),
            Failure::TooLarge => "the voice note is over the size cap or the count cap".to_owned(),
            Failure::Voice(e) => e.to_string(),
            Failure::Model(e) => orch_core::report(e).to_string(),
            Failure::Timeout => "the transcription did not answer in time".to_owned(),
            Failure::Empty => "the transcription was empty".to_owned(),
        }
    }
}

/// The marked block that follows the person's text: the words they dictated. The words are data,
/// so the closing tag cannot be written inside them.
fn dictation(name: &str, words: &str) -> String {
    let words = words.replace("</voice-note", "< /voice-note");
    format!(
        "\n\n<voice-note file=\"{}\" source=\"dictation\">\nThe person dictated this voice note; these are its words, transcribed:\n{words}\n</voice-note>",
        attribute(name)
    )
}

/// The note that stands where the words would be.
fn not_transcribed(name: &str) -> String {
    format!(
        "\n\n<voice-note file=\"{}\" source=\"dictation\">\nA voice note is attached, but it could not be transcribed.\n</voice-note>",
        attribute(name)
    )
}

/// A file name as an attribute value: no quote, angle bracket or line break.
fn attribute(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '"' | '<' | '>' | '\n' | '\r' => '_',
            c => c,
        })
        .collect()
}
