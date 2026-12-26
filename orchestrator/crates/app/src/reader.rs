//! The reader projection (ADR 0040, section 7): what a person who reads a shared thread through its
//! link is allowed to see of it.
//!
//! A set of pure functions turns the thread's log, event by event, into the log a reader may have,
//! and the thread's record into the view a reader is given. The HTTP and AG-UI layers only serve
//! what comes out. It is built per audience ([`ReaderAudience`]) and tested as a table:
//!
//! | | internal reader | public reader |
//! |---|---|---|
//! | messages, answers, cards, steps' labels and states, the job's ledger, title, description | yes | yes |
//! | token counts (`model_usage`, `model_usage_total`, ADR 0056: labels and numbers) | yes | yes |
//! | step input and output | yes | no, unless `sharing.public.stepIo` |
//! | what the agent's model thought (`agent_reasoning`, ADR 0044), which is working detail like a step's input | yes | no, unless `sharing.public.stepIo` |
//! | files | yes (the route asks `artifact.read`) | no, unless `sharing.public.files` |
//! | the owner's e-mail (the thread's owner, the actor of a message) | no: "the owner" | no: "the owner" |
//! | where the work was on the agent's disk (`/work/workspaces/<id>/` in an artifact's text, a check's or a rework's findings, a step's label) | as written | `…/` |
//! | fork markers, the parent's id, the UI catalog, the sharing events themselves, the child sessions (`child_session_*`, ADR 0072) | no | no |
//!
//! **An event a reader may not see is not dropped: it is replaced by an inert one with the same
//! `seq`** ([`inert`]), so the log's numbering and a client's resume cursor stay valid and a stream
//! that has read the whole log knows it has. The AG-UI projection says nothing for the inert event.
//!
//! What this cannot scrub is free text: a message in which the owner pasted an address or a secret
//! is shown as written, which is why the dialog warns and why step input and output, where tools
//! echo the most, are off for the public by default. ADR 0030's redaction (bounds, known secret
//! shapes, headers) applies before any projection and is not repeated here.

use std::borrow::Cow;

use orch_core::{
    Actor, ActorType, AgentTarget, Event, EventBody, JobView, ThreadId, ThreadRecord, ThreadState,
    ThreadUnsharedData, Timestamp, Visibility,
};
use serde::Serialize;

/// What a reader is told in place of the owner's e-mail.
pub const THE_OWNER: &str = "the owner";

/// Where a coding agent keeps a thread's repositories; a path below it names the workspace by id.
const WORKSPACES: &str = "/work/workspaces/";

/// `text` with every `/work/workspaces/<id>` shown as `…`, so `/work/workspaces/741e…/app/test`
/// reads `…/app/test`: the agent's disk is not a reader's business. A root with no id after it is
/// left as written.
fn scrub_workspace_paths(text: &str) -> Cow<'_, str> {
    if !text.contains(WORKSPACES) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(WORKSPACES) {
        out.push_str(&rest[..at]);
        let after = &rest[at + WORKSPACES.len()..];
        let id = after
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            .count();
        // a full stop that ends a sentence is not the id's
        let id = after[..id].trim_end_matches('.').len();
        if id == 0 {
            out.push_str(WORKSPACES);
        } else {
            out.push('…');
        }
        rest = &after[id..];
    }
    out.push_str(rest);
    Cow::Owned(out)
}

fn scrub(text: &mut String) {
    if let Cow::Owned(scrubbed) = scrub_workspace_paths(text) {
        *text = scrubbed;
    }
}

/// What a reader is told instead of a person's own model (`own.<provider>.<slug>`): the name says which provider the
/// person holds a key of and which model they chose (ADR 0137).
const OWN: &str = "own";

/// `text` with every own model name in it shown as `own`. A full stop that ends a sentence is not the name's.
fn scrub_own_names(text: &str) -> Cow<'_, str> {
    let part = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-');
    let mut out = String::new();
    let mut copied = 0;
    for (at, _) in text.match_indices("own.") {
        if at < copied || (at > 0 && part(text.as_bytes()[at - 1])) {
            continue;
        }
        let run = text[at..].bytes().take_while(|b| part(*b)).count();
        let name = text[at..at + run].trim_end_matches('.').len();
        if name > "own.".len() {
            out.push_str(&text[copied..at]);
            out.push_str(OWN);
            copied = at + name;
        }
    }
    if copied == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[copied..]);
    Cow::Owned(out)
}

/// What a reader is told in place of a sentence about the owner's key, which names their provider or their model.
const OWN_KEY_STOPPED: &str = "The run could not continue.";

/// The sentences the gateway and this orchestrator say about a person's own key.
const OWN_KEY_SENTENCES: [&str; 4] = [
    "daily cap on your",
    "did not accept your key",
    "your key is over its limit",
    "key of yours",
];

fn hide_own_sentence(text: &mut String) {
    if OWN_KEY_SENTENCES.iter().any(|s| text.contains(s)) {
        OWN_KEY_STOPPED.clone_into(text);
    }
}

fn hide_own_names(text: &mut String) {
    if let Cow::Owned(hidden) = scrub_own_names(text) {
        *text = hidden;
    }
}

/// A usage line of an own model says `own`, and not whose provider it was.
fn hide_own_usage(model: &mut String, provider: &mut Option<String>) {
    if orch_core::is_own_model(model) {
        *model = OWN.to_owned();
        *provider = None;
    }
}

/// Who is reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderAudience {
    /// A signed-in person, by the signed-in route.
    Internal,
    /// Anybody, by the public route.
    Public,
}

/// What an audience may see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReaderRules {
    /// Who is reading.
    pub audience: ReaderAudience,
    /// Whether steps carry their input, output and detail.
    pub step_io: bool,
    /// Whether the thread's files are named.
    pub files: bool,
}

impl ReaderRules {
    /// A signed-in reader sees everything a reader can: steps' input and output, and the files
    /// (opening one is the `artifact.read` of the route).
    pub const fn internal() -> Self {
        ReaderRules {
            audience: ReaderAudience::Internal,
            step_io: true,
            files: true,
        }
    }

    /// A public reader sees steps' labels and states, and what the deployment adds
    /// (`sharing.public`).
    pub const fn public(step_io: bool, files: bool) -> Self {
        ReaderRules {
            audience: ReaderAudience::Public,
            step_io,
            files,
        }
    }
}

/// The actor of an event as a reader sees it: a person is "the owner", never an e-mail. Agents and
/// the orchestrator are named as they are.
fn actor_for_reader(actor: &Actor) -> Actor {
    match actor.r#type {
        ActorType::User => Actor {
            r#type: ActorType::User,
            name: THE_OWNER.to_owned(),
            revision: None,
        },
        ActorType::Agent | ActorType::System => actor.clone(),
    }
}

/// The event that stands for one a reader may not see: the same `seq`, `at` and thread, from the
/// orchestrator, saying nothing (it is a revocation, which no projection of ours renders).
pub fn inert(event: &Event) -> Event {
    Event {
        seq: event.seq,
        thread_id: event.thread_id,
        at: event.at,
        actor: Actor::system(),
        body: EventBody::ThreadUnshared(ThreadUnsharedData {}),
    }
}

/// The event as `rules` lets a reader see it, with the same `seq`. See the module's table.
pub fn reader_event(event: &Event, rules: &ReaderRules) -> Event {
    let public = rules.audience == ReaderAudience::Public;
    let body = match &event.body {
        // What a person said: kept, by "the owner", with its words and not its parts. A file of
        // the owner's is the owner's alone (ADR 0128, decision 8), and so is the data they handed
        // over beside the words.
        EventBody::UserMessage(message) => {
            let mut message = message.clone();
            message.parts.clear();
            if let Some(pick) = &mut message.pick
                && pick.model.as_ref().is_some_and(|m| orch_core::is_own_model(m.as_str()))
            {
                pick.model = orch_core::ModelId::parse(OWN).ok();
            }
            // what the person's roles allow them is not the reader's
            message.pick = message.pick.take().and_then(orch_core::ModelPick::named);
            EventBody::UserMessage(message)
        }
        // What is said: kept. An imported conversation (`thread-import/v1`) is words the owner brought.
        EventBody::AgentMessage(_)
        | EventBody::ThreadImported(_)
        | EventBody::ThreadState(_)
        | EventBody::UiSurface(_)
        | EventBody::UiAction(_)
        | EventBody::CiResult(_)
        | EventBody::JobStarted(_)
        | EventBody::ThreadTitled(_)
        | EventBody::ThreadDescribed(_)
        | EventBody::ThreadSuggested(_)
        | EventBody::ToolsAttached(_)
        | EventBody::ToolsDetached(_)
        | EventBody::AskStarted(_)
        | EventBody::AskFinished(_) => event.body.clone(),
        // A failure may name the model that was refused.
        EventBody::Error(error) => {
            let mut error = error.clone();
            hide_own_names(&mut error.message);
            hide_own_sentence(&mut error.message);
            EventBody::Error(error)
        }
        EventBody::AgentStatus(status) => {
            let mut status = status.clone();
            status.detail.iter_mut().for_each(hide_own_names);
            status.detail.iter_mut().for_each(hide_own_sentence);
            EventBody::AgentStatus(status)
        }
        // Token counts: labels and numbers, no words (ADR 0056).
        EventBody::ModelUsage(usage) => {
            let mut usage = usage.clone();
            hide_own_usage(&mut usage.model, &mut usage.provider);
            EventBody::ModelUsage(usage)
        }
        EventBody::ModelUsageTotal(total) => {
            let mut total = total.clone();
            for line in &mut total.totals {
                hide_own_usage(&mut line.model, &mut line.provider);
            }
            EventBody::ModelUsageTotal(total)
        }
        // What the gate found, where the agent's disk may be named.
        EventBody::CheckResult(check) => {
            let mut check = check.clone();
            if public {
                check.summary.iter_mut().for_each(scrub);
                check.findings.iter_mut().for_each(scrub);
            }
            EventBody::CheckResult(check)
        }
        EventBody::Rework(rework) => {
            let mut rework = rework.clone();
            if public {
                for source in &mut rework.findings {
                    source.findings.iter_mut().for_each(scrub);
                }
            }
            EventBody::Rework(rework)
        }
        // A step: its label and state always; its detail, input and output only when the
        // audience may have them.
        EventBody::AgentStep(step) => {
            let mut step = step.clone();
            if public {
                scrub(&mut step.label);
            }
            // the words of the owner's notes are nobody else's, whatever the audience may see (ADR 0091)
            step = step.without_note_words();
            if !rules.step_io {
                step.input = None;
                step.output = None;
                step.detail = None;
            }
            EventBody::AgentStep(step)
        }
        // What the model thought before it answered (ADR 0044) is the agent's working, not its
        // words: it follows the step input and output, the other working details.
        EventBody::AgentReasoning(_) => {
            if rules.step_io {
                event.body.clone()
            } else {
                return inert(event);
            }
        }
        // A file: when the audience may not have files, the artifact is what it says besides the
        // file (a link, a text); one that is only a file is not there at all.
        EventBody::Artifact(artifact) => {
            if !rules.files && artifact.file.is_some() && artifact.uri.is_none()
                && artifact.text.is_none()
            {
                return inert(event);
            }
            let mut artifact = artifact.clone();
            if !rules.files {
                artifact.file = None;
            }
            if public {
                artifact.text.iter_mut().for_each(scrub);
            }
            EventBody::Artifact(artifact)
        }
        // The person's screen, the thread's branching and sharing, and the child threads it made
        // (the owner's alone, ADR 0072) are the owner's business. So is a trusted component an
        // agent asked the client to draw (ADR 0083): a reader of a shared thread is not the person
        // whose credential it would create.
        EventBody::UiCatalog(_)
        | EventBody::ChildSessionOpened(_)
        | EventBody::ChildSessionReported(_)
        | EventBody::ChildSessionClosed(_)
        | EventBody::ChildSessionStartAsked(_)
        | EventBody::ChildSessionStartEnded(_)
        | EventBody::ChildSessionCloseAsked(_)
        | EventBody::ChildSessionState(_)
        | EventBody::TrustedRequest(_)
        // the questions an agent asked the person, and their answers, are the owner's alone
        | EventBody::QuestionsAsked(_)
        | EventBody::QuestionsAnswered(_)
        // the approval of a tool call, its arguments and who answered, are the owner's alone
        | EventBody::ToolApprovalAsked(_)
        | EventBody::ToolApprovalAnswered(_)
        // so is a team's log: who handed off to whom, the person's edit of a note and the reasons
        // of a checkpoint (ADR 0074)
        | EventBody::TeamFormed(_)
        | EventBody::TeamMemberAdded(_)
        | EventBody::TeamMemberRemoved(_)
        | EventBody::TurnStarted(_)
        | EventBody::TurnFinished(_)
        | EventBody::HandoffProposed(_)
        | EventBody::HandoffDecided(_)
        | EventBody::FanIn(_)
        | EventBody::TeamCapped(_)
        | EventBody::TeamCheckpoint(_)
        | EventBody::TeamSummary(_)
        | EventBody::RunLimited(_)
        | EventBody::CommentChanged(_)
        // the owner's memory: the switch, and which notes an agent wrote (ADR 0091)
        | EventBody::MemorySwitched(_)
        | EventBody::MemoryNoted(_)
        | EventBody::MessageWaited(_)
        | EventBody::ProjectProposal(_)
        | EventBody::ThreadForked(_)
        | EventBody::ThreadShared(_)
        | EventBody::ThreadUnshared(_) => return inert(event),
    };
    Event {
        seq: event.seq,
        thread_id: event.thread_id,
        at: event.at,
        actor: actor_for_reader(&event.actor),
        body,
    }
}

/// The thread as a reader is given it (`GET /api/shared/{token}`, `GET /api/public/shared/{token}`):
/// the contract's `SharedThread`. No owner, no parent, no tools, no way to act: the owner's e-mail
/// is nowhere in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedThreadView {
    /// The thread's id: not a capability, and the AG-UI `threadId` of the stream.
    pub id: ThreadId,
    /// Title.
    pub title: String,
    /// Description, when the thread has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The agent the thread talks to.
    pub target: AgentTarget,
    /// The agent's display name, as the deployment (or its registry) lists it: the label the
    /// owner's screen shows for `target`, which a reader has no agent list to look up. Nothing
    /// else of the agent is told (no card, description or address). Said to a **signed-in**
    /// reader only: an anonymous one gets the id and not the name until the owner decides
    /// otherwise (ADR 0040, status note of 2026-10-14). Absent too when the agent is no longer
    /// listed or the registry cannot say at once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_name: Option<String>,
    /// State.
    pub state: ThreadState,
    /// The job's ledger, under an active gate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job: Option<JobView>,
    /// The last event's sequence number.
    pub last_seq: i64,
    /// What the link is served at now: `min(visibility, cap)`, `internal` or `public`.
    pub visibility: Visibility,
    /// Whether the person reading is the thread's owner: the web sends the owner to the thread
    /// itself. Always `false` for a public read, which has no person.
    pub is_owner: bool,
    /// Creation time.
    pub created_at: Timestamp,
    /// Last change time.
    pub updated_at: Timestamp,
}

/// The view of `thread` for a reader, served at `effective`. `agent_name` is the display name of the
/// thread's agent, which the thread does not hold: the caller reads it from the registry and gives
/// it to a reader who may be told (`None`: none is said).
pub fn reader_thread(
    thread: &ThreadRecord,
    effective: Visibility,
    is_owner: bool,
    agent_name: Option<String>,
) -> SharedThreadView {
    SharedThreadView {
        id: thread.id,
        title: thread.title.clone(),
        description: thread.description.clone(),
        target: thread.target.clone(),
        agent_name,
        state: thread.state,
        job: thread.job.view(),
        last_seq: thread.last_seq,
        visibility: effective,
        is_owner,
        created_at: thread.created_at,
        updated_at: thread.updated_at,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use orch_core::{
        AgentId, AgentMessageData, AgentStepData, ArtifactData, AskStartedData, FileRef, Job,
        ShareLevel, StepKind, StepOutput, StepPhase, StepState, ThreadForkedData, ThreadSharedData,
        ThreadStateData, UiCatalogData, UserId, UserMessageData,
    };
    use serde_json::json;
    use uuid::Uuid;

    use super::*;

    const EMAIL: &str = "owner@example.com";

    fn tid() -> ThreadId {
        ThreadId(Uuid::from_u128(0x0000_0000_0000_7000_8000_0000_0000_0001))
    }

    fn owner() -> Actor {
        Actor::user(&UserId::new(EMAIL))
    }

    fn coder() -> Actor {
        Actor::agent(&AgentId::new("coder"), Some("rev-1".into()))
    }

    fn ev(seq: i64, actor: Actor, body: EventBody) -> Event {
        Event {
            seq,
            thread_id: tid(),
            at: Timestamp::from_second(1_790_000_000 + seq).unwrap(),
            actor,
            body,
        }
    }

    /// The words of the owner's notes are the owner's: a reader who may have every step's input and output has none of
    /// a memory call's (ADR 0091).
    #[test]
    fn a_memory_call_is_said_to_no_reader_with_its_words() {
        let mut call = step();
        call.icon = Some(orch_core::MEMORY_STEP_ICON.to_owned());
        call.detail = Some("allergic to nuts".into());
        for rules in [ReaderRules::internal(), ReaderRules::public(true, true)] {
            let read = reader_event(&ev(1, coder(), EventBody::AgentStep(call.clone())), &rules);
            let EventBody::AgentStep(read) = read.body else {
                panic!("a step stays a step");
            };
            assert_eq!(read.label, call.label);
            assert_eq!((read.detail, read.input, read.output), (None, None, None));
        }
    }

    fn step() -> AgentStepData {
        let mut input = serde_json::Map::new();
        input.insert("command".into(), json!("cat /etc/hosts"));
        AgentStepData {
            id: "T/1".into(),
            path: vec![],
            kind: StepKind::Tool,
            label: "Run the tests".into(),
            state: StepState::Completed,
            phase: StepPhase::End,
            icon: Some("terminal".into()),
            detail: Some("1 failed".into()),
            input: Some(input),
            output: Some(StepOutput {
                text: "a secret-looking line".into(),
                truncated: false,
                bytes: None,
                error: false,
            }),
            io_dropped: false,
        }
    }

    fn file_only() -> ArtifactData {
        ArtifactData {
            name: "chart.png".into(),
            mime_type: Some("image/png".into()),
            uri: None,
            text: None,
            file: Some(FileRef {
                sha256: "a".repeat(64),
                size: 10,
                filename: Some("chart.png".into()),
            }),
        }
    }

    /// One of every kind of event the log has, by the owner or an agent.
    fn log() -> Vec<Event> {
        vec![
            ev(
                1,
                owner(),
                EventBody::UserMessage(UserMessageData::new("fix it")),
            ),
            ev(
                2,
                coder(),
                EventBody::AgentMessage(AgentMessageData {
                    text: "on it".into(),
                    message_id: "m1".into(),
                    is_final: true,
                    purpose: None,
                    via: None,
                    stopped: false,
                }),
            ),
            ev(3, coder(), EventBody::AgentStep(step())),
            ev(4, coder(), EventBody::Artifact(file_only())),
            ev(
                5,
                Actor::system(),
                EventBody::ThreadState(ThreadStateData {
                    state: ThreadState::Done,
                }),
            ),
            ev(
                6,
                owner(),
                EventBody::UiCatalog(UiCatalogData {
                    catalog_id: "https://example.com/catalog".into(),
                    version: 1,
                    digest: format!("sha256:{}", "0".repeat(64)),
                    catalog: json!({"catalogId": "https://example.com/catalog", "components": {}}),
                }),
            ),
            ev(
                7,
                owner(),
                EventBody::ThreadForked(ThreadForkedData {
                    from: orch_core::ForkSource {
                        thread_id: tid(),
                        seq: 3,
                    },
                    kind: orch_core::ForkKind::Fork,
                    title: "t".into(),
                    description: None,
                    target: AgentTarget {
                        agent_id: AgentId::new("coder"),
                        release: None,
                    },
                }),
            ),
            ev(
                8,
                owner(),
                EventBody::ThreadShared(ThreadSharedData {
                    visibility: ShareLevel::Public,
                    nonce_sha256: "00".into(),
                }),
            ),
            ev(9, owner(), EventBody::ThreadUnshared(ThreadUnsharedData {})),
            ev(
                10,
                owner(),
                EventBody::AskStarted(AskStartedData {
                    ask: 1,
                    agent: AgentId::new("researcher"),
                    by: orch_core::Caller::Main,
                    depth: 1,
                    text: "find it".into(),
                    step_id: "ask-1".into(),
                    parent_step_id: None,
                    can_write: true,
                }),
            ),
            ev(
                11,
                coder(),
                EventBody::ChildSessionOpened(orch_core::ChildSessionOpenedData {
                    session: "s1".into(),
                    thread: tid(),
                    agent: "planner".into(),
                    description: "plan".into(),
                    keep_open: true,
                    by: None,
                    round: Some(1),
                }),
            ),
            ev(
                12,
                coder(),
                EventBody::ChildSessionReported(orch_core::ChildSessionReportedData {
                    session: "s1".into(),
                    thread: tid(),
                    round: 1,
                    report: orch_core::SessionOutcome::Done,
                }),
            ),
            ev(
                13,
                coder(),
                EventBody::ChildSessionClosed(orch_core::ChildSessionClosedData {
                    session: "s1".into(),
                    thread: tid(),
                }),
            ),
            ev(
                14,
                Actor::system(),
                EventBody::ThreadSuggested(orch_core::ThreadSuggestedData {
                    job: 1,
                    suggestions: vec!["Run the tests".into()],
                }),
            ),
            ev(
                15,
                coder(),
                EventBody::ToolApprovalAsked(
                    orch_core::ToolApprovalAsked::new(
                        "call-1",
                        "write_file",
                        "Write notes.md?",
                        None,
                        true,
                    )
                    .unwrap(),
                ),
            ),
            ev(
                16,
                owner(),
                EventBody::ToolApprovalAnswered(
                    orch_core::ToolApprovalAnswered::new(
                        "call-1",
                        orch_core::ToolApprovalDecision::Allow,
                        orch_core::ToolApprovalBy::Person,
                    )
                    .unwrap(),
                ),
            ),
            ev(
                17,
                Actor::system(),
                orch_core::TeamEvent::Checkpoint {
                    member: orch_core::MemberName::new("lead").unwrap(),
                    reason: "paused".into(),
                }
                .into_body(),
            ),
        ]
    }

    fn is_inert(e: &Event) -> bool {
        e.actor == Actor::system() && matches!(e.body, EventBody::ThreadUnshared(_))
    }

    #[test]
    fn the_owners_address_is_nowhere_in_what_a_reader_gets() {
        for rules in [
            ReaderRules::internal(),
            ReaderRules::public(false, false),
            ReaderRules::public(true, true),
        ] {
            for event in log() {
                let out = reader_event(&event, &rules);
                assert_eq!(out.seq, event.seq, "numbering is kept");
                assert_eq!(out.thread_id, event.thread_id);
                let json = serde_json::to_string(&out).unwrap();
                assert!(
                    !json.contains(EMAIL),
                    "{:?} {rules:?}: {json}",
                    event.kind()
                );
                if event.actor.r#type == ActorType::User && !is_inert(&out) {
                    assert_eq!(out.actor.name, THE_OWNER);
                    assert_eq!(out.actor.r#type, ActorType::User);
                }
            }
        }
    }

    #[test]
    fn what_is_said_is_kept_and_what_is_the_owners_business_is_inert() {
        let rules = ReaderRules::internal();
        for event in log() {
            let out = reader_event(&event, &rules);
            let expect_inert = matches!(
                event.body,
                EventBody::UiCatalog(_)
                    | EventBody::ThreadForked(_)
                    | EventBody::ThreadShared(_)
                    | EventBody::ThreadUnshared(_)
                    | EventBody::ChildSessionOpened(_)
                    | EventBody::ChildSessionReported(_)
                    | EventBody::ChildSessionClosed(_)
                    | EventBody::ChildSessionStartAsked(_)
                    | EventBody::ChildSessionStartEnded(_)
                    | EventBody::ChildSessionCloseAsked(_)
                    | EventBody::ChildSessionState(_)
                    | EventBody::TrustedRequest(_)
                    | EventBody::QuestionsAsked(_)
                    | EventBody::QuestionsAnswered(_)
                    | EventBody::ToolApprovalAsked(_)
                    | EventBody::ToolApprovalAnswered(_)
                    | EventBody::TeamCheckpoint(_)
                    | EventBody::TeamSummary(_)
            );
            assert_eq!(is_inert(&out), expect_inert, "{:?}", event.kind());
            if !expect_inert {
                assert_eq!(out.body, event.body, "{:?}", event.kind());
            }
        }
        // an agent keeps its name and revision, the orchestrator its own
        let agent = reader_event(&log()[1], &rules);
        assert_eq!(agent.actor, coder());
        assert_eq!(reader_event(&log()[4], &rules).actor, Actor::system());
    }

    #[test]
    fn a_public_reader_sees_step_labels_and_not_their_input_output_or_detail() {
        let event = ev(3, coder(), EventBody::AgentStep(step()));
        for (rules, shown) in [
            (ReaderRules::internal(), true),
            (ReaderRules::public(true, false), true),
            (ReaderRules::public(false, false), false),
            (ReaderRules::public(false, true), false),
        ] {
            let EventBody::AgentStep(out) = reader_event(&event, &rules).body else {
                panic!("a step stays a step");
            };
            // labels and states are always there
            assert_eq!(out.label, "Run the tests");
            assert_eq!(out.state, StepState::Completed);
            assert_eq!(out.id, "T/1");
            assert_eq!(
                (
                    out.input.is_some(),
                    out.output.is_some(),
                    out.detail.is_some()
                ),
                (shown, shown, shown),
                "{rules:?}"
            );
        }
    }

    #[test]
    fn a_public_reader_has_the_files_only_when_the_deployment_says_so() {
        let only_a_file = ev(4, coder(), EventBody::Artifact(file_only()));
        let with_a_link = ev(
            5,
            coder(),
            EventBody::Artifact(ArtifactData {
                uri: Some("https://github.com/acme/demo/pull/1".into()),
                ..file_only()
            }),
        );
        let plain = ev(
            6,
            coder(),
            EventBody::Artifact(ArtifactData {
                name: "pr".into(),
                mime_type: None,
                uri: Some("https://github.com/acme/demo/pull/1".into()),
                text: None,
                file: None,
            }),
        );
        for (rules, files) in [
            (ReaderRules::internal(), true),
            (ReaderRules::public(false, true), true),
            (ReaderRules::public(true, false), false),
        ] {
            let kept = |e: &Event| match reader_event(e, &rules).body {
                EventBody::Artifact(a) => Some(a.file.is_some()),
                _ => None,
            };
            if files {
                assert_eq!(kept(&only_a_file), Some(true), "{rules:?}");
                assert_eq!(kept(&with_a_link), Some(true), "{rules:?}");
            } else {
                // a file that is only a file is not there; a link keeps its link and loses the file
                assert!(is_inert(&reader_event(&only_a_file, &rules)), "{rules:?}");
                assert_eq!(kept(&with_a_link), Some(false), "{rules:?}");
            }
            // an artifact that is no file is a link, whoever reads
            assert_eq!(kept(&plain), Some(false));
        }
    }

    #[test]
    fn a_reader_is_shown_the_words_of_a_message_and_none_of_its_parts() {
        let mut message = UserMessageData::new("look at this");
        message.parts = vec![
            orch_core::MessagePart::Data {
                media_type: "application/json".into(),
                data: json!({"pages": [1]}),
            },
            orch_core::MessagePart::File {
                sha256: "a".repeat(64),
                size: 3,
                media_type: "image/png".into(),
                filename: Some("private.png".into()),
            },
        ];
        let sent = ev(1, owner(), EventBody::UserMessage(message));
        for rules in [
            ReaderRules::internal(),
            ReaderRules::public(false, false),
            ReaderRules::public(true, true),
        ] {
            let EventBody::UserMessage(seen) = reader_event(&sent, &rules).body else {
                panic!("a message stays a message");
            };
            assert_eq!(seen.text, "look at this", "{rules:?}");
            assert!(seen.parts.is_empty(), "{rules:?}");
        }
    }

    const WORKSPACE: &str = "/work/workspaces/741efe3e-0b6c-4d52-9d3e-0a1b2c3d4e5f";

    #[test]
    fn a_public_reader_is_not_shown_where_on_the_agents_disk_the_work_was() {
        let checks = ev(
            4,
            coder(),
            EventBody::Artifact(ArtifactData {
                name: "checks".into(),
                mime_type: None,
                uri: None,
                text: Some(
                    json!({
                        "passed": false,
                        "commit": "a".repeat(40),
                        "summary": format!("1 failed in {WORKSPACE}/panda-tinder"),
                        "findings": [format!("{WORKSPACE}/panda-tinder/test: expected 200")],
                    })
                    .to_string(),
                ),
                file: None,
            }),
        );
        let text_of = |e: &Event| match &e.body {
            EventBody::Artifact(a) => a.text.clone().unwrap(),
            other => panic!("an artifact stays an artifact: {other:?}"),
        };
        // the owner and a signed-in reader have it as it was
        let internal = reader_event(&checks, &ReaderRules::internal());
        assert!(text_of(&internal).contains(WORKSPACE));
        // a public reader has the path from the repository on, and the text is still the report
        for rules in [
            ReaderRules::public(false, false),
            ReaderRules::public(true, true),
        ] {
            let seen = text_of(&reader_event(&checks, &rules));
            assert!(!seen.contains("/work/workspaces"), "{rules:?}: {seen}");
            assert!(!seen.contains("741efe3e"), "{rules:?}: {seen}");
            let report: serde_json::Value = serde_json::from_str(&seen).unwrap();
            assert_eq!(report["passed"], json!(false));
            assert_eq!(
                report["findings"][0],
                json!("…/panda-tinder/test: expected 200")
            );
            assert_eq!(report["summary"], json!("1 failed in …/panda-tinder"));
        }
    }

    #[test]
    fn the_gate_and_the_labels_say_the_same_to_a_public_reader() {
        let said = format!("{WORKSPACE}/panda-tinder/test failed");
        let check = ev(
            5,
            Actor::system(),
            EventBody::CheckResult(orch_core::CheckResult {
                source: orch_core::CheckSource::AgentChecks,
                name: None,
                attempt: 1,
                commit: None,
                status: orch_core::CheckStatus::Failed,
                summary: Some(said.clone()),
                stale: false,
                findings: vec![said.clone()],
            }),
        );
        let rework = ev(
            6,
            Actor::system(),
            EventBody::Rework(orch_core::ReworkData {
                attempt: 2,
                max_attempts: 3,
                findings: vec![orch_core::SourceFindings {
                    source: orch_core::CheckSource::AgentChecks,
                    findings: vec![said.clone()],
                }],
            }),
        );
        let labelled = ev(7, coder(), {
            let mut s = step();
            s.label = format!("cd {WORKSPACE} && cargo test");
            EventBody::AgentStep(s)
        });
        for event in [&check, &rework, &labelled] {
            let internal =
                serde_json::to_string(&reader_event(event, &ReaderRules::internal())).unwrap();
            assert!(internal.contains("741efe3e"), "{:?}", event.kind());
            let public =
                serde_json::to_string(&reader_event(event, &ReaderRules::public(false, false)))
                    .unwrap();
            assert!(!public.contains("/work/workspaces"), "{public}");
            assert!(!public.contains("741efe3e"), "{public}");
        }
        let EventBody::CheckResult(out) =
            reader_event(&check, &ReaderRules::public(false, false)).body
        else {
            panic!("a check stays a check");
        };
        assert_eq!(out.summary.as_deref(), Some("…/panda-tinder/test failed"));
        assert_eq!(out.findings, vec!["…/panda-tinder/test failed".to_owned()]);
    }

    #[test]
    fn a_workspace_path_is_shown_as_an_ellipsis_and_nothing_else_is_touched() {
        for (said, shown) in [
            (
                "/work/workspaces/741efe3e-0b6c/panda-tinder/test",
                "…/panda-tinder/test",
            ),
            (
                "in /work/workspaces/a1/x and /work/workspaces/b2/y.rs: 2 errors",
                "in …/x and …/y.rs: 2 errors",
            ),
            // the path as the last word, and with its id and nothing after
            ("cd /work/workspaces/a1.b_2-c", "cd …"),
            ("see /work/workspaces/a1.", "see …."),
            ("(/work/workspaces/a1/)", "(…/)"),
            // not a workspace: kept as written
            ("/work/other/a1/x", "/work/other/a1/x"),
            ("/work/workspaces/", "/work/workspaces/"),
            ("/work/workspaces//x", "/work/workspaces//x"),
            ("workspaces/a1/x", "workspaces/a1/x"),
            ("nothing to hide", "nothing to hide"),
            ("", ""),
        ] {
            assert_eq!(scrub_workspace_paths(said), shown, "{said}");
        }
    }

    #[test]
    fn the_view_has_no_owner_no_parent_and_no_tools() {
        let record = ThreadRecord {
            id: tid(),
            owner: UserId::new(EMAIL),
            title: "Fix the build".into(),
            description: Some("Moving to Rust.".into()),
            target: AgentTarget {
                agent_id: AgentId::new("coder"),
                release: Some("stable".into()),
            },
            state: ThreadState::Done,
            job: Job {
                tools: vec!["websearch".into()],
                ..Job::default()
            },
            version: 4,
            forked_from: Some(orch_core::ForkedFrom {
                thread_id: Some(ThreadId(Uuid::from_u128(9))),
                seq: 3,
                kind: orch_core::ForkKind::Fork,
            }),
            share: None,
            pinned_at: None,
            archived_at: None,
            rail_parent: None,
            child_of: None,
            rail_rank: "i".to_owned(),
            last_seq: 12,
            created_at: Timestamp::from_second(1_790_000_000).unwrap(),
            updated_at: Timestamp::from_second(1_790_000_100).unwrap(),
            temporary: false,
            main: false,
            hook: None,
        };
        let view =
            serde_json::to_value(reader_thread(&record, Visibility::Public, false, None)).unwrap();
        assert_eq!(
            view,
            json!({
                "id": tid().to_string(),
                "title": "Fix the build",
                "description": "Moving to Rust.",
                "target": {"agentId": "coder", "release": "stable"},
                "state": "done",
                "lastSeq": 12,
                "visibility": "public",
                "isOwner": false,
                "createdAt": "2026-09-21T14:13:20Z",
                "updatedAt": "2026-09-21T14:15:00Z",
            })
        );
        let text = view.to_string();
        assert!(!text.contains(EMAIL) && !text.contains("websearch") && !text.contains("forked"));
    }

    #[test]
    fn the_view_says_the_agents_name_when_it_is_given_one_and_otherwise_nothing() {
        let at = Timestamp::from_second(1_790_000_000).unwrap();
        let record = ThreadRecord {
            id: tid(),
            owner: UserId::new(EMAIL),
            title: "Fix the build".into(),
            description: None,
            target: AgentTarget {
                agent_id: AgentId::new("coder"),
                release: None,
            },
            state: ThreadState::Done,
            job: Job::default(),
            version: 4,
            forked_from: None,
            share: None,
            pinned_at: None,
            archived_at: None,
            rail_parent: None,
            child_of: None,
            rail_rank: "i".to_owned(),
            last_seq: 12,
            created_at: at,
            updated_at: at,
            temporary: false,
            main: false,
            hook: None,
        };
        let plain =
            serde_json::to_value(reader_thread(&record, Visibility::Public, false, None)).unwrap();
        assert!(plain.get("agentName").is_none(), "{plain}");
        let named = serde_json::to_value(reader_thread(
            &record,
            Visibility::Public,
            false,
            Some("Adam".to_owned()),
        ))
        .unwrap();
        assert_eq!(named["agentName"], "Adam");
        assert_eq!(named["target"], json!({"agentId": "coder"}));
        // the name changes nothing else
        let mut without = named.clone();
        without.as_object_mut().unwrap().remove("agentName");
        assert_eq!(without, plain);
    }

    /// The owner's organisation of their list is on the thread row and nowhere a reader looks
    /// (ADR 0042): the projection is an allow-list, so a pinned, archived, nested thread reads
    /// exactly as an unarranged one.
    #[test]
    fn the_view_has_nothing_of_the_owners_list() {
        let at = Timestamp::from_second(1_790_000_000).unwrap();
        let parent = ThreadId(Uuid::from_u128(9));
        let plain = ThreadRecord {
            id: tid(),
            owner: UserId::new(EMAIL),
            title: "Fix the build".into(),
            description: None,
            target: AgentTarget {
                agent_id: AgentId::new("coder"),
                release: None,
            },
            state: ThreadState::Done,
            job: Job::default(),
            version: 4,
            forked_from: None,
            share: None,
            pinned_at: None,
            archived_at: None,
            rail_parent: None,
            child_of: None,
            rail_rank: "i".to_owned(),
            last_seq: 12,
            created_at: at,
            updated_at: at,
            temporary: false,
            main: false,
            hook: None,
        };
        let arranged = ThreadRecord {
            pinned_at: Some(at),
            archived_at: Some(at),
            rail_parent: Some(parent),
            child_of: None,
            rail_rank: "0000000000zz".to_owned(),
            ..plain.clone()
        };
        // the owner's own wire has them (the test below proves the row can say them) ...
        let owners = serde_json::to_value(&arranged).unwrap();
        assert_eq!(owners["pinned"], json!(true));
        assert_eq!(owners["archived"], json!(true));
        assert_eq!(owners["nestedUnder"], json!(parent.to_string()));
        // ... and the reader's view has none of them, under any visibility, for the owner or not
        for visibility in [Visibility::Internal, Visibility::Public] {
            for is_owner in [false, true] {
                let seen =
                    serde_json::to_value(reader_thread(&arranged, visibility, is_owner, None))
                        .unwrap();
                assert_eq!(
                    seen,
                    serde_json::to_value(reader_thread(&plain, visibility, is_owner, None))
                        .unwrap()
                );
                let text = seen.to_string().to_lowercase();
                for word in ["pinned", "archived", "nested", "rail", "0000000000zz"] {
                    assert!(!text.contains(word), "{word} in {text}");
                }
            }
        }
    }

    /// A person's own model names their provider and their choice: a reader is told `own` and no more.
    #[test]
    fn a_reader_is_not_told_which_own_model_the_owner_used() {
        let name = "own.openai.gpt-5";
        let mut message = UserMessageData::new("try own.openai.gpt-5 please");
        message.pick = orch_core::ModelPick::model(name).ok();
        let usage: orch_core::ModelUsageData = serde_json::from_value(json!({
            "job": 1, "agent": "coder", "task": "t", "call": "c", "provider": "openai", "model": name,
            "inputTokens": 1, "outputTokens": 1, "totalTokens": 2
        }))
        .unwrap();
        let total: orch_core::ModelUsageTotalData = serde_json::from_value(json!({
            "job": 1, "agent": "coder", "task": "t",
            "totals": [{"provider": "openai", "model": name, "inputTokens": 1, "outputTokens": 1, "totalTokens": 2},
                       {"provider": "openai", "model": "gpt-5", "inputTokens": 1, "outputTokens": 1, "totalTokens": 2}]
        }))
        .unwrap();
        let error = orch_core::ErrorData {
            message: format!("this agent does not offer the model '{name}'."),
            retryable: false,
        };
        for body in [
            EventBody::UserMessage(message),
            EventBody::ModelUsage(Box::new(usage)),
            EventBody::ModelUsageTotal(total),
            EventBody::Error(error),
        ] {
            let seen = reader_event(&ev(1, owner(), body), &ReaderRules::internal()).body;
            let shown = match &seen {
                // the person's own words stay as written
                EventBody::UserMessage(m) => serde_json::to_string(&m.pick).unwrap(),
                other => format!("{other:?}"),
            };
            assert!(
                !shown.contains(name) && !shown.contains("gpt-5'"),
                "{shown}"
            );
            assert!(shown.contains("own"), "{shown}");
            if let EventBody::ModelUsageTotal(total) = &seen {
                assert_eq!(total.totals[1].model, "gpt-5");
                assert_eq!(total.totals[1].provider.as_deref(), Some("openai"));
                assert_eq!(total.totals[0].provider, None);
            }
        }
    }

    /// The gateway's sentences about the owner's key name their provider: a reader is told a neutral one.
    #[test]
    fn a_reader_is_not_told_whose_key_or_cap_stopped_the_run() {
        for said in [
            "model call failed: Your daily cap on your OpenAI key is reached. It resets at 00:00 UTC.",
            "model call failed: The provider did not accept your key. Add your key again.",
            "no working key of yours lists the model 'own.openai.gpt-5'; add the key or choose another model",
        ] {
            let error = orch_core::ErrorData {
                message: said.to_owned(),
                retryable: false,
            };
            let seen = reader_event(
                &ev(1, owner(), EventBody::Error(error)),
                &ReaderRules::internal(),
            );
            let EventBody::Error(seen) = seen.body else {
                panic!("an error")
            };
            assert_eq!(seen.message, "The run could not continue.", "{said}");
        }
        let plain = orch_core::ErrorData {
            message: "the agent could not be reached".to_owned(),
            retryable: true,
        };
        let seen = reader_event(
            &ev(1, owner(), EventBody::Error(plain.clone())),
            &ReaderRules::internal(),
        );
        assert_eq!(seen.body, EventBody::Error(plain));
    }
}
