//! The person's prompt signature through the core (ADR 0087, decision 2, and the owner's ruling of
//! 2026-11-27): a message carries it to its delegation or steer and to **no event**. The log is the
//! state, but the envelope is not state: it is a proof that travels with the request and is checked
//! at intake, so nothing of it may be replayed, exported or projected.
//!
//! A Stop & send that holds its text for the next job holds the envelope beside it
//! (`Job::after_stop_signed_prompt`, ANR-1376), and hands it on with that very text. A signature
//! covers one message, so nothing signed is ever joined: while a message is held, a second one is
//! refused when either is signed. A redelivery carries what its outbox row holds.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::*;

use ThreadState::{Queued, Working};

const ENVELOPE: &str = "eyJhbGciOiJFZERTQSJ9..c2lnbmF0dXJl";
const OTHER: &str = "eyJhbGciOiJFZERTQSJ9..b3RoZXI";

fn user() -> UserId {
    UserId::new("me@example.com")
}

fn said(text: &str, signed_prompt: Option<&str>) -> Input {
    Input::UserMessage {
        parts: Vec::new(),
        edge: None,
        user: user(),
        text: text.into(),
        message_id: Some("m-1".into()),
        run_id: Some("r-1".into()),
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: signed_prompt.map(signature),
        client: None,
        subject: None,
    }
}

fn signature(envelope: &str) -> SignedPrompt {
    SignedPrompt::new(envelope.to_owned(), "binding".to_owned())
}

/// A binding, a word no other part of a command could be mistaken for.
const BINDING: &str = "binding-as-sent";

fn signed_with_claims() -> SignedPrompt {
    SignedPrompt {
        binding: Some(BINDING.to_owned().into()),
        ..signature(ENVELOPE)
    }
}

fn stop(text: &str, signed_prompt: Option<&str>) -> Input {
    Input::StopAndSend {
        edge: None,
        user: user(),
        text: text.into(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: signed_prompt.map(signature),
        client: None,
        subject: None,
    }
}

/// A Stop & send that names the client the token was issued to (ANR-1425).
fn stop_from_client(text: &str, client: &str) -> Input {
    Input::StopAndSend {
        edge: None,
        user: user(),
        text: text.into(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: Some(client.to_owned()),
        // a token that names its client names its subject too
        subject: Some(client.to_owned()),
    }
}

/// A job that runs, stopped by one message.
fn stopping(text: &str, signed_prompt: Option<&str>) -> (Snapshot, Vec<Command>) {
    let mut snapshot = Snapshot::queued(GatePolicy::default());
    snapshot.state = Working;
    step(&snapshot, &stop(text, signed_prompt))
}

fn held(snap: &Snapshot) -> Option<&str> {
    snap.job
        .after_stop_signed_prompt
        .as_ref()
        .map(|signed| signed.envelope.as_str())
}

fn task_canceled() -> Input {
    Input::Agent {
        agent: AgentId::new("coder"),
        revision: None,
        update: AgentUpdate::Status {
            network_tier: None,
            state: AgentTaskState::Canceled,
            detail: None,
            tier: None,
        },
    }
}

fn cancel_rejected(retryable: bool) -> Input {
    Input::CancelRejected {
        agent: AgentId::new("coder"),
        reason: "no".into(),
        retryable,
    }
}

/// The three ways a stop ends that start the next job, with a delegation.
fn next_job_endings() -> [(&'static str, Input); 3] {
    [
        ("the task ends", task_canceled()),
        ("cancelled before start", Input::CancelledBeforeStart),
        (
            "delivery failed",
            Input::DeliveryFailed {
                reason: "gave up".into(),
                retryable: false,
            },
        ),
    ]
}

/// The text and the envelope of the one delegation or steer in `cmds`, and which it is.
fn order(cmds: &[Command]) -> (&'static str, String, Option<String>) {
    let mut orders = cmds.iter().filter_map(|c| {
        let (kind, text, envelope) = match c {
            Command::Delegate {
                text,
                signed_prompt,
                ..
            } => ("delegate", text, signed_prompt),
            Command::Steer {
                text,
                signed_prompt,
                ..
            } => ("steer", text, signed_prompt),
            _ => return None,
        };
        let envelope = envelope.as_ref().map(|e| e.envelope.as_str().to_owned());
        Some((kind, text.clone(), envelope))
    });
    let one = orders.next().expect("a delegation or a steer");
    assert!(orders.next().is_none(), "{cmds:?}");
    one
}

fn step(snap: &Snapshot, input: &Input) -> (Snapshot, Vec<Command>) {
    transition(snap, input).unwrap()
}

/// The envelope of the first delegation or steer in `cmds`, if there is one.
fn sent(cmds: &[Command]) -> Option<String> {
    cmds.iter().find_map(|c| match c {
        Command::Delegate { signed_prompt, .. } | Command::Steer { signed_prompt, .. } => Some(
            signed_prompt
                .as_ref()
                .map(|e| e.envelope.as_str().to_owned()),
        ),
        _ => None,
    })?
}

/// What the transition wrote of the message, serialised: the `user_message` an event, a frame and an
/// export are made of (the one event that could hold the envelope).
fn written(cmds: &[Command]) -> String {
    cmds.iter()
        .filter_map(|c| match c {
            Command::Append(draft) => match &draft.body {
                EventBody::UserMessage(message) => Some(serde_json::to_string(message).unwrap()),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<String>>()
        .join("")
}

#[test]
fn a_first_message_carries_its_envelope_to_the_delegation_and_to_no_event() {
    let (_, cmds) = start_thread(GatePolicy::default(), &said("hi", Some(ENVELOPE))).unwrap();
    assert_eq!(sent(&cmds), Some(ENVELOPE.to_owned()));
    let log = written(&cmds);
    assert!(!log.contains(ENVELOPE), "the envelope is in the log: {log}");
    assert!(
        !log.contains("signedPrompt") && !log.contains("signed_prompt"),
        "the log names the envelope: {log}"
    );
}

#[test]
fn a_message_to_a_running_job_is_steered_with_its_envelope() {
    let snapshot = Snapshot::queued(GatePolicy::default());
    let (_, cmds) = step(&snapshot, &said("hi", Some(ENVELOPE)));
    assert_eq!(sent(&cmds), Some(ENVELOPE.to_owned()));
    assert!(!written(&cmds).contains(ENVELOPE));
}

#[test]
fn a_message_that_carries_none_writes_what_it_always_did() {
    let (_, cmds) = start_thread(GatePolicy::default(), &said("hi", None)).unwrap();
    assert_eq!(sent(&cmds), None);
}

#[test]
fn a_stop_and_send_holds_its_envelope_and_sends_nothing_yet() {
    let (after, cmds) = stopping("do X", Some(ENVELOPE));
    assert_eq!(held(&after), Some(ENVELOPE));
    assert!(
        cmds.iter()
            .all(|c| !matches!(c, Command::Delegate { .. } | Command::Steer { .. }))
    );
    assert!(!written(&cmds).contains(ENVELOPE));
}

#[test]
fn the_held_envelope_goes_with_its_text_to_the_next_job_however_the_stop_ends() {
    for (why, ending) in next_job_endings() {
        let (stopped, _) = stopping("do X", Some(ENVELOPE));
        let (after, cmds) = step(&stopped, &ending);
        assert_eq!(
            order(&cmds),
            ("delegate", "do X".to_owned(), Some(ENVELOPE.to_owned())),
            "{why}"
        );
        assert_eq!(after.job.number, 2, "{why}");
        assert_eq!(held(&after), None, "{why}: it is not kept");
        assert!(!written(&cmds).contains(ENVELOPE), "{why}");
    }
}

#[test]
fn a_stop_the_agent_refuses_for_good_steers_the_held_message_with_its_envelope() {
    let (stopped, _) = stopping("do X", Some(ENVELOPE));
    // a refusal that may pass changes nothing: the stop still waits, with its envelope
    let (waiting, _) = step(&stopped, &cancel_rejected(true));
    assert_eq!(held(&waiting), Some(ENVELOPE));
    let (after, cmds) = step(&waiting, &cancel_rejected(false));
    assert_eq!(
        order(&cmds),
        ("steer", "do X".to_owned(), Some(ENVELOPE.to_owned()))
    );
    assert_eq!(after.job.after_stop, None);
    assert_eq!(held(&after), None);
    assert!(!written(&cmds).contains(ENVELOPE));
}

#[test]
fn pressing_stop_drops_the_held_envelope_with_the_text() {
    let (stopped, _) = stopping("do X", Some(ENVELOPE));
    let (after, cmds) = step(&stopped, &Input::Cancel { user: user() });
    assert_eq!(after.job.after_stop, None);
    assert_eq!(held(&after), None);
    assert!(!format!("{cmds:?}").contains("Delegate"));
    // and an unsigned stop after it holds, and sends, no envelope
    let (again, _) = step(&after, &stop("do Y", None));
    assert_eq!(held(&again), None);
    let (_, cmds) = step(&again, &task_canceled());
    assert_eq!(order(&cmds), ("delegate", "do Y".to_owned(), None));
}

#[test]
fn pressing_stop_drops_the_held_client_with_the_text() {
    // The client of the held message rides with the text (ANR-1425); Stop clears it with the
    // text, so no later job is sent naming the client of a message nobody sends.
    let mut snapshot = Snapshot::queued(GatePolicy::default());
    snapshot.state = Working;
    let (stopped, _) = step(&snapshot, &stop_from_client("do X", "another-direct"));
    assert_eq!(
        stopped.job.after_stop_client.as_deref(),
        Some("another-direct")
    );
    let (after, _) = step(&stopped, &Input::Cancel { user: user() });
    assert_eq!(after.job.after_stop, None);
    assert_eq!(after.job.after_stop_client, None);
    assert_eq!(after.job.after_stop_subject, None);
    assert!(!format!("{:?}", after.job).contains("another-direct"));
}

#[test]
fn nothing_signed_is_ever_joined_to_a_held_message() {
    for (why, first, second) in [
        ("signed then signed", Some(ENVELOPE), Some(OTHER)),
        ("signed then unsigned", Some(ENVELOPE), None),
        ("unsigned then signed", None, Some(OTHER)),
    ] {
        // a Stop & send, and a plain Send while the stop lands: both would join
        for again in [stop("and Y", second), said("and Y", second)] {
            let (stopped, _) = stopping("do X", first);
            let before = stopped.clone();
            // an error is no snapshot and no command
            assert_eq!(
                transition(&stopped, &again),
                Err(TransitionError::StopPending),
                "{why}"
            );
            assert_eq!(stopped, before, "{why}");
            // what was held goes on as it was
            let (_, cmds) = step(&stopped, &task_canceled());
            assert_eq!(
                order(&cmds),
                ("delegate", "do X".to_owned(), first.map(str::to_owned)),
                "{why}"
            );
        }
    }
}

#[test]
fn unsigned_messages_are_still_joined() {
    let (stopped, _) = stopping("do X", None);
    for again in [stop("and Y", None), said("and Y", None)] {
        let (joined, _) = step(&stopped, &again);
        assert_eq!(joined.job.after_stop.as_deref(), Some("do X\n\nand Y"));
        assert_eq!(held(&joined), None);
        let (_, cmds) = step(&joined, &task_canceled());
        assert_eq!(order(&cmds), ("delegate", "do X\n\nand Y".to_owned(), None));
    }
}

#[test]
fn no_later_job_carries_an_envelope_that_was_spent() {
    let (stopped, _) = stopping("do X", Some(ENVELOPE));
    let (next, _) = step(&stopped, &task_canceled());
    assert_eq!(next.state, Queued);
    // the next job is stopped by an unsigned message
    let (again, _) = step(&next, &stop("do Y", None));
    assert_eq!(held(&again), None);
    let (_, cmds) = step(&again, &task_canceled());
    assert_eq!(order(&cmds), ("delegate", "do Y".to_owned(), None));
    // and a job made from one that still held it starts without
    assert_eq!(stopped.job.next().after_stop_signed_prompt, None);
}

#[test]
fn the_ledger_keeps_the_envelope_under_its_own_name_and_an_old_one_has_none() {
    let (stopped, _) = stopping("do X", Some(ENVELOPE));
    let stored = serde_json::to_value(&stopped.job).unwrap();
    assert_eq!(
        stored["afterStopSignedPrompt"],
        serde_json::json!({"envelope": ENVELOPE, "binding": "binding"}),
        "{stored}"
    );
    let back: Job = serde_json::from_value(stored).unwrap();
    assert_eq!(back, stopped.job);
    let (unsigned, _) = stopping("do X", None);
    let stored = serde_json::to_value(&unsigned.job).unwrap();
    assert!(stored.get("afterStopSignedPrompt").is_none(), "{stored}");
    let old: Job = serde_json::from_value(serde_json::json!({"afterStop": "do X"})).unwrap();
    assert_eq!(old.after_stop_signed_prompt, None);
}

#[test]
fn a_ledger_that_holds_the_old_member_reads_as_unsigned() {
    // A rolling upgrade (ADR 0087): the bare envelope an older build held is ignored, not read into
    // the new member and not an error. The message is still held, and goes out unsigned.
    let old: Job = serde_json::from_value(serde_json::json!({
        "afterStop": "do X",
        "afterStopPromptSignature": ENVELOPE,
    }))
    .unwrap();
    assert_eq!(old.after_stop.as_deref(), Some("do X"));
    assert_eq!(old.after_stop_signed_prompt, None);
    let stored = Snapshot {
        state: Working,
        job: old,
    };
    let (_, cmds) = step(&stored, &task_canceled());
    assert_eq!(order(&cmds), ("delegate", "do X".to_owned(), None));
}

#[test]
fn debug_shows_the_length_of_an_envelope_and_never_its_value() {
    let input = stop("do X", Some(ENVELOPE));
    let (stopped, _) = stopping("do X", Some(ENVELOPE));
    let (_, delegated) = step(&stopped, &task_canceled());
    let (_, steered) = step(&stopped, &cancel_rejected(false));
    let length = format!("<{} bytes>", ENVELOPE.len());
    for (what, shown) in [
        ("an input", format!("{input:?}")),
        ("a job", format!("{:?}", stopped.job)),
        ("a delegation", format!("{delegated:?}")),
        ("a steer", format!("{steered:?}")),
    ] {
        assert!(!shown.contains(ENVELOPE), "{what}: {shown}");
        assert!(shown.contains(&length), "{what}: {shown}");
    }
}

#[test]
fn a_redelivery_carries_what_its_row_holds() {
    let snapshot = Snapshot::queued(GatePolicy::default());
    let (_, cmds) = step(
        &snapshot,
        &Input::Redeliver {
            parts: Vec::new(),
            text: "hi".into(),
            sent: false,
            mentions: Vec::new(),
            tier: None,
            tier_cap: None,
            network: orch_core::NetworkPin::default(),
            locale: None,
            pick: None,
            signed_prompt: Some(signature(ENVELOPE)),
            client: None,
            subject: None,
        },
    );
    assert_eq!(sent(&cmds), Some(ENVELOPE.to_owned()));
    assert!(!written(&cmds).contains(ENVELOPE));
}

#[test]
fn the_whole_value_reaches_the_delegation_the_ledger_and_the_steer_unchanged() {
    // ADR 0087: one value on the whole path, so no member can be dropped on the way.
    let value = signed_with_claims();
    let with = |mut input: Input| {
        if let Input::UserMessage { signed_prompt, .. } | Input::StopAndSend { signed_prompt, .. } =
            &mut input
        {
            *signed_prompt = Some(signed_with_claims());
        }
        input
    };
    let carried = |cmds: &[Command]| {
        cmds.iter()
            .find_map(|c| match c {
                Command::Delegate { signed_prompt, .. } | Command::Steer { signed_prompt, .. } => {
                    Some(signed_prompt.clone())
                }
                _ => None,
            })
            .expect("a delegation or a steer")
    };

    let (_, cmds) = start_thread(GatePolicy::default(), &with(said("hi", None))).unwrap();
    assert_eq!(carried(&cmds), Some(value.clone()));

    let mut working = Snapshot::queued(GatePolicy::default());
    working.state = Working;
    let (stopped, _) = step(&working, &with(stop("do X", None)));
    assert_eq!(stopped.job.after_stop_signed_prompt, Some(value.clone()));
    // and survives the ledger's own serialisation
    let stored = serde_json::to_value(&stopped.job).unwrap();
    let back: Job = serde_json::from_value(stored).unwrap();
    assert_eq!(back.after_stop_signed_prompt, Some(value.clone()));
    for ending in [task_canceled(), cancel_rejected(false)] {
        let (_, cmds) = step(&stopped, &ending);
        assert_eq!(carried(&cmds), Some(value.clone()));
        assert!(!written(&cmds).contains("binding-as-sent"));
    }
}

#[test]
fn debug_shows_the_length_of_the_envelope_and_the_binding_and_never_a_value() {
    let shown = format!("{:?}", signed_with_claims());
    for (member, value) in [("envelope", ENVELOPE), ("binding", BINDING)] {
        assert!(!shown.contains(value), "{member}: {shown}");
        assert!(
            shown.contains(&format!("{member}: <{} bytes>", value.len()))
                || shown.contains(&format!("<{} bytes>", value.len())),
            "{member}: {shown}"
        );
    }
}

fn plain_message(text: &str, signed_prompt: Option<&str>) -> Input {
    Input::UserMessage {
        parts: Vec::new(),
        user: user(),
        text: text.into(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: signed_prompt.map(signature),
        client: None,
        subject: None,
        edge: None,
    }
}

fn latest(snap: &Snapshot) -> Option<&str> {
    snap.job
        .signed_prompt
        .as_ref()
        .map(|signed| signed.envelope.as_str())
}

/// What an ask or a verification forwards is the thread's latest message's own: each message
/// replaces it, an unsigned one with nothing, so that an old envelope never stands for a newer
/// message.
#[test]
fn the_job_keeps_the_latest_messages_prompt_and_an_unsigned_message_clears_it() {
    let snapshot = Snapshot::queued(GatePolicy::default());
    let (first, _) = step(&snapshot, &plain_message("one", Some("env-1")));
    assert_eq!(latest(&first), Some("env-1"));
    let mut working = first;
    working.state = Working;
    let (second, _) = step(&working, &plain_message("two", Some("env-2")));
    assert_eq!(
        latest(&second),
        Some("env-2"),
        "a steered message replaces it"
    );
    let (third, _) = step(&second, &plain_message("three", None));
    assert_eq!(latest(&third), None, "an unsigned message clears it");
}

/// The message an envelope covers rides with it (ADR 0126): stored and read back as it came, left out of a row
/// that has none, and never shown by `Debug`.
#[test]
fn the_message_an_envelope_covers_is_kept_verbatim_and_never_shown() {
    let content = serde_json::json!([{"type": "text", "text": "a very private sentence"}]);
    let props = serde_json::json!({"mode": "plan"});
    let signed = SignedPrompt::new(ENVELOPE.to_owned(), "binding".to_owned())
        .with_message(content.clone(), Some(props.clone()));
    let stored = serde_json::to_value(&signed).unwrap();
    assert_eq!(stored["content"], content);
    assert_eq!(stored["forwardedProps"], props);
    let back: SignedPrompt = serde_json::from_value(stored).unwrap();
    assert_eq!(back, signed);
    let shown = format!("{signed:?}");
    assert!(
        !shown.contains("private sentence") && !shown.contains("plan") && !shown.contains(ENVELOPE),
        "{shown}"
    );
    // a `null` forwardedProps is none; a row from before the orchestrator kept the message still reads
    let nulled = SignedPrompt::new(ENVELOPE.to_owned(), "b".to_owned())
        .with_message(content, Some(serde_json::Value::Null));
    assert_eq!(nulled.forwarded_props, None);
    let old: SignedPrompt =
        serde_json::from_value(serde_json::json!({"envelope": ENVELOPE, "binding": "b"})).unwrap();
    assert_eq!((old.content, old.forwarded_props), (None, None));
}
