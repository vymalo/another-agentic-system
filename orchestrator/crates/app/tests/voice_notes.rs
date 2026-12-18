//! A voice note, transcribed for the agent and kept attached (`tasks.transcription`): a message that
//! carries an Ogg Opus or Vorbis file is sent to the agent with the person's dictated words after
//! their own text, marked as such, and the file part as before. The model gateway is the scripted
//! model, which records the WAV it is asked to read.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;
use std::time::Duration;

use orch_app::{
    App, AppConfig, Creation, Dispatcher, Inbound, NewThread, PersonFile, TranscriptionSettings,
};
use orch_core::{AgentTarget, MessagePart, SignedPrompt, ThreadId, ThreadState, UserId};
use orch_ports::memory::{
    Call, MemoryPersonFiles, MemoryStore, MemoryWakeup, ModelStep, ScriptedAgent, ScriptedModel,
    SeqIds,
};
use orch_ports::{FixedRegistry, PortSet, Principal, Role, SendFile, SystemClock};
use support::*;
use tokio_util::sync::CancellationToken;

type Ports = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    SystemClock,
    SeqIds,
    ScriptedModel,
    FixedRegistry,
    orch_ports::RefuseAll,
    orch_ports::NoArtifacts,
    orch_ports::NoUserTools,
    MemoryPersonFiles,
>;

const OPUS: &[u8] = include_bytes!("fixtures/voice-opus.ogg");
const VORBIS: &[u8] = include_bytes!("fixtures/voice-vorbis.ogg");
const WORDS: &str = "buy two litres of milk";

fn app_with(w: &World, transcription: TranscriptionSettings) -> Arc<App<Ports>> {
    Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: w.store.clone(),
                wakeup: w.wakeup.clone(),
                agents: w.agent.clone(),
                clock: SystemClock,
                ids: w.ids.clone(),
                model: w.model.clone(),
                auth: orch_ports::RefuseAll,
                registry: directory().fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: MemoryPersonFiles::new(),
            },
            directory(),
            AppConfig {
                stream_poll: Duration::from_millis(100),
                transcription,
                ..AppConfig::default()
            },
        )
        .expect("a valid gate"),
    )
}

fn alice_p() -> Principal {
    Principal {
        subject: None,
        roles: [Role::new("user")].into(),
        ..Principal::of(UserId::new("alice@example.com"))
    }
}

fn thread_id(n: u128) -> ThreadId {
    ThreadId(uuid::Uuid::from_u128(0xb000_0000 + n))
}

fn part_of(kept: &PersonFile) -> MessagePart {
    MessagePart::File {
        sha256: kept.sha256.clone(),
        size: kept.size,
        media_type: kept.media_type.clone(),
        filename: kept.filename.clone(),
    }
}

/// Alice makes a thread whose first message is "look at this" and carries `bytes` as a file named
/// `name`, sends it and waits for the agent to have it. Returns the id the file got.
async fn send_note(
    w: &World,
    app: &Arc<App<Ports>>,
    n: u128,
    name: &str,
    bytes: &[u8],
    signed: Option<SignedPrompt>,
) -> (String, Vec<SendFile>) {
    let id = thread_id(n);
    let kept = app
        .store_person_file(&alice_p(), id, Some(name), None, bytes)
        .await
        .unwrap();
    let created = app
        .create_thread_as(
            &alice_p(),
            id,
            NewThread {
                title: None,
                target: AgentTarget {
                    agent_id: orch_core::AgentId::new("plain"),
                    release: None,
                },
                text: "look at this".to_owned(),
            },
            Inbound {
                parts: vec![part_of(&kept)],
                signed_prompt: signed,
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
    assert!(matches!(created, Creation::Created { .. }));
    let token = CancellationToken::new();
    let d = Dispatcher::new(Arc::clone(app), fast(), "d1");
    let running = tokio::spawn(d.run(token.clone()));
    eventually("the thread is done", || async {
        (app.get_thread(&alice(), id).await.unwrap().state == ThreadState::Done).then_some(())
    })
    .await;
    token.cancel();
    running.await.unwrap();
    let mut sends = w.agent.sends().into_iter().filter_map(|call| match call {
        Call::Send(call) => Some((call.text, call.files)),
        _ => None,
    });
    let first = sends.next().expect("one send");
    assert!(sends.next().is_none(), "one send");
    first
}

fn signed() -> Option<SignedPrompt> {
    Some(SignedPrompt::new(
        "oEBAWEAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA_-Zz09".to_owned(),
        "hmFhomFiYWNk_-Zz09".to_owned(),
    ))
}

#[tokio::test]
async fn an_opus_and_a_vorbis_note_reach_the_agent_as_words_beside_the_file() {
    for (n, bytes, name) in [(1, OPUS, "note-opus.ogg"), (2, VORBIS, "note-vorbis.ogg")] {
        let w = World::new();
        w.model.then_transcript(WORDS);
        let app = app_with(&w, TranscriptionSettings::default());
        let (text, files) = send_note(&w, &app, n, name, bytes, signed()).await;

        // the person's own words first, untouched, then the dictated ones, marked
        assert!(text.starts_with("look at this\n\n<voice-note "), "{text}");
        assert!(
            text.contains(&format!("file=\"{name}\" source=\"dictation\"")),
            "{text}"
        );
        assert!(
            text.contains("The person dictated this voice note"),
            "{text}"
        );
        assert!(
            text.contains(&format!("\n{WORDS}\n</voice-note>")),
            "{text}"
        );
        // and the audio stays attached
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].media_type, "audio/ogg");
        assert_eq!(files[0].filename.as_deref(), Some(name));

        // the gateway got one WAV: 16 kHz mono 16-bit PCM of half a second, and the person's prompt
        let asked = w.model.transcriptions();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].endpoint, "default");
        assert_eq!(asked[0].model, "whisper-1");
        assert!(asked[0].signed_prompt.is_some());
        let wav = &asked[0].wav;
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
        let seconds = (wav.len() - 44) as f64 / 32_000.0;
        assert!((0.4..0.6).contains(&seconds), "{seconds} seconds");
        assert!(
            wav[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .any(|s| i16::from_le_bytes(*s).abs() > 1_000),
            "the sound is in it"
        );
    }
}

#[tokio::test]
async fn a_gateway_that_fails_never_fails_the_run_and_the_agent_is_told() {
    for step in [
        ModelStep::Unreachable,
        ModelStep::Reject,
        ModelStep::Nonsense,
        ModelStep::PromptExpired,
    ] {
        let w = World::new();
        w.model.then_transcription(step);
        let app = app_with(&w, TranscriptionSettings::default());
        let (text, files) = send_note(&w, &app, 3, "note.ogg", OPUS, signed()).await;
        assert!(text.starts_with("look at this\n\n<voice-note "), "{text}");
        assert!(text.contains("could not be transcribed"), "{text}");
        assert!(!text.contains(WORDS));
        assert_eq!(files.len(), 1, "the file is still attached");
        assert_eq!(w.model.transcriptions().len(), 1, "one call, no retry");
    }
}

#[tokio::test]
async fn an_empty_transcript_is_a_failure_to_transcribe() {
    let w = World::new();
    w.model.then_transcript("   ");
    let app = app_with(&w, TranscriptionSettings::default());
    let (text, _) = send_note(&w, &app, 4, "note.ogg", OPUS, signed()).await;
    assert!(text.contains("could not be transcribed"), "{text}");
}

#[tokio::test]
async fn the_switch_off_sends_the_file_alone_and_asks_nobody() {
    let w = World::new();
    w.model.then_transcript(WORDS);
    let app = app_with(
        &w,
        TranscriptionSettings {
            enabled: false,
            ..TranscriptionSettings::default()
        },
    );
    let (text, files) = send_note(&w, &app, 5, "note.ogg", OPUS, signed()).await;
    assert_eq!(text, "look at this");
    assert_eq!(files.len(), 1);
    assert!(w.model.transcriptions().is_empty());
}

#[tokio::test]
async fn a_message_with_no_signed_prompt_cannot_be_billed_so_it_is_not_transcribed() {
    let w = World::new();
    w.model.then_transcript(WORDS);
    let app = app_with(&w, TranscriptionSettings::default());
    let (text, files) = send_note(&w, &app, 6, "note.ogg", OPUS, None).await;
    assert!(text.contains("could not be transcribed"), "{text}");
    assert_eq!(files.len(), 1);
    assert!(w.model.transcriptions().is_empty());
}

#[tokio::test]
async fn a_note_over_the_size_cap_or_the_duration_cap_is_not_sent_to_the_gateway() {
    // the size cap: nothing is read from the store, nothing is asked
    let w = World::new();
    w.model.then_transcript(WORDS);
    let small = TranscriptionSettings {
        max_bytes: (OPUS.len() - 1) as u64,
        ..TranscriptionSettings::default()
    };
    let (text, files) = send_note(&w, &app_with(&w, small), 7, "note.ogg", OPUS, signed()).await;
    assert!(text.contains("could not be transcribed"), "{text}");
    assert_eq!(files.len(), 1);
    assert!(w.model.transcriptions().is_empty());

    // the duration cap: it is found while the note is decoded, before any call
    let w = World::new();
    w.model.then_transcript(WORDS);
    let short = TranscriptionSettings {
        max_seconds: 0,
        ..TranscriptionSettings::default()
    };
    let (text, _) = send_note(&w, &app_with(&w, short), 8, "note.ogg", OPUS, signed()).await;
    assert!(text.contains("could not be transcribed"), "{text}");
    assert!(w.model.transcriptions().is_empty());
}

#[tokio::test]
async fn bytes_that_are_not_a_voice_note_and_other_files_are_never_transcribed() {
    // a file that is not audio: sent as it always was
    let w = World::new();
    w.model.then_transcript(WORDS);
    let app = app_with(&w, TranscriptionSettings::default());
    let (text, files) = send_note(&w, &app, 9, "n.txt", b"a plain note", signed()).await;
    assert_eq!(text, "look at this");
    assert_eq!(files[0].media_type, "text/plain");
    assert!(w.model.transcriptions().is_empty());
}

#[tokio::test]
async fn an_ogg_note_whose_codec_stream_is_broken_is_attached_with_a_note() {
    // an Ogg page that opens Opus (so it is a voice note) and holds nothing more
    let mut page = b"OggS\0\x02".to_vec();
    page.extend_from_slice(&[0; 8]);
    page.extend_from_slice(&[1, 0, 0, 0]);
    page.extend_from_slice(&[0; 8]);
    let head = b"OpusHead\x01\x01\x38\x01\x80\xbb\0\0\0\0\0";
    page.push(1);
    page.push(u8::try_from(head.len()).unwrap());
    page.extend_from_slice(head);
    let w = World::new();
    w.model.then_transcript(WORDS);
    let app = app_with(&w, TranscriptionSettings::default());
    let (text, files) = send_note(&w, &app, 10, "broken.ogg", &page, signed()).await;
    assert_eq!(files[0].media_type, "audio/ogg");
    assert!(text.contains("could not be transcribed"), "{text}");
    assert!(w.model.transcriptions().is_empty());
}
