//! Whose turn it is in a chat of a shared project (ADR 0139): the agent answers one person's question at a time, and
//! what the others send meanwhile waits. Pure: the caller says what time it is and who is gone.

use jiff::Timestamp;

use super::{
    Command, Input, Said, TransitionError, answered_in, append, decide, deliver, job_started,
    note_pick, note_task, parts_of, user_message_event,
};
use crate::agent::{AgentTaskState, AgentUpdate};
use crate::event::{Actor, Delivery, EventBody};
use crate::gate::Job;
use crate::project_chat::{
    MessageWaitedData, ProjectStop, StopPhase, StoppedRun, WaitingMessage, WaitingOutcome,
};
use crate::run_limit::RunTerms;
use crate::thread::ThreadState;
use crate::{ProjectChat, ProjectPersonId};

type Decision = Result<(ThreadState, Vec<Command>), TransitionError>;

/// What `person` does in the chat ([`Input::FromPerson`]).
pub(super) fn from_person(
    state: ThreadState,
    job: &mut Job,
    person: ProjectPersonId,
    at: Timestamp,
    held: bool,
    manages: bool,
    input: &Input,
) -> Decision {
    let Some(chat) = &mut job.project else {
        return decide(state, job, input);
    };
    let asks = chat.asker == person;
    let (message, terms) = match input {
        Input::WithTerms { terms, input } => (input.as_ref(), Some(terms)),
        other => (other, None),
    };
    match message {
        Input::Cancel { .. } if !asks && !manages => Err(TransitionError::NotTheAsker),
        Input::UiAction { .. } | Input::Approval { .. } if !asks => {
            Err(TransitionError::NotTheAsker)
        }
        Input::UserMessage { parts, .. }
            if !asks && state == ThreadState::Blocked && answered_in(parts).is_some() =>
        {
            Err(TransitionError::NotTheAsker)
        }
        Input::UiAction { .. } | Input::Approval { .. } if held => {
            Err(TransitionError::ProjectPaused)
        }
        Input::UserMessage { .. } | Input::StopAndSend { .. } => {
            let free = state.is_terminal() && chat.waiting.is_empty();
            if !held && (free || (asks && !state.is_terminal())) {
                chat.asker = person;
                chat.asked_at = Some(at);
                chat.stopped = None;
                return decide(state, job, input);
            }
            // a paused project keeps the answer to what the agent asked, for the job that asked it
            let answers = asks && state == ThreadState::Blocked;
            // words are never the answer to a tool call that waits for a yes (ADR 0135), now or at their turn
            if answers && let Some(call_id) = &job.approval.open {
                return Err(TransitionError::ApprovalPending {
                    call_id: call_id.clone(),
                });
            }
            let mut cmds = wait(job, person, at, answers, message, terms)?;
            // somebody writes, so it is worth a try whether the project may go on. Not when only the asker's own share is
            // used: their run makes way
            let shared = job.project.as_ref().is_some_and(|chat| {
                let why = chat.stopped.as_ref().map(|run| run.why);
                why.is_some_and(|why| why != ProjectStop::PersonLimit)
            });
            if !held && shared {
                cmds.extend(go_on(state, job, at, false));
            }
            Ok((state, cmds))
        }
        _ => decide(state, job, input),
    }
}

/// Logs a message that waits, and keeps it whole for its turn.
fn wait(
    job: &mut Job,
    person: ProjectPersonId,
    at: Timestamp,
    answers: bool,
    message: &Input,
    terms: Option<&RunTerms>,
) -> Result<Vec<Command>, TransitionError> {
    let (Input::UserMessage {
        user,
        text,
        message_id,
        run_id,
        origin,
        catalog,
        mentions,
        tier,
        tier_cap,
        network,
        locale,
        pick,
        signed_prompt,
        client,
        subject,
        edge,
        ..
    }
    | Input::StopAndSend {
        user,
        text,
        message_id,
        run_id,
        origin,
        catalog,
        mentions,
        tier,
        tier_cap,
        network,
        locale,
        pick,
        signed_prompt,
        client,
        subject,
        edge,
    }) = message
    else {
        return Ok(Vec::new());
    };
    let mut cmds = drop_waiting(job, &[], at);
    let Some(chat) = &mut job.project else {
        return Ok(cmds);
    };
    let parts = parts_of(message).to_vec();
    // without an id of its own nobody could be told what became of it
    let id = message_id
        .clone()
        .or_else(|| run_id.clone())
        .unwrap_or_else(|| format!("waiting-{person}-{}", at.as_microsecond()));
    if !chat.has_room(text, &parts, mentions) {
        return Err(TransitionError::TooManyWaiting);
    }
    let none = RunTerms::default();
    let terms = terms.unwrap_or(&none);
    chat.waiting.push(WaitingMessage {
        person,
        message_id: id.clone(),
        at,
        answers,
        text: text.clone(),
        origin: *origin,
        parts: parts.clone(),
        mentions: mentions.clone(),
        tier: *tier,
        tier_cap: *tier_cap,
        network: *network,
        locale: locale.clone(),
        pick: pick.clone(),
        signed_prompt: signed_prompt.clone(),
        client: client.clone(),
        subject: subject.clone(),
        edge: edge.clone(),
        token_cap: terms.token_cap.clone(),
        sandbox_caps: terms.sandbox,
        unproven: terms.unproven.clone(),
    });
    // the screen's catalog is the chat's from now on; the message is sent with the one it finds at its turn
    let (record, _) = deliver(job, user, catalog.as_ref());
    cmds.extend(record);
    cmds.push(user_message_event(
        &Said {
            user,
            text,
            message_id: &Some(id),
            run_id,
            origin: *origin,
            catalog,
            mentions,
            parts: &parts,
            tier: *tier,
            tier_cap: *tier_cap,
            network: *network,
            locale: locale.clone(),
            pick: pick.clone(),
            signed_prompt: signed_prompt.as_ref(),
            client: client.as_ref(),
            subject: subject.as_ref(),
            edge: edge.as_ref(),
        },
        Some(Delivery::Wait),
    ));
    Ok(cmds)
}

fn waited(message: &WaitingMessage, outcome: WaitingOutcome) -> Command {
    append(
        Actor::system(),
        EventBody::MessageWaited(MessageWaitedData {
            message_id: message.message_id.clone(),
            person: message.person,
            outcome,
        }),
    )
}

/// Drops what the people in `gone` sent and what waited too long, and says so.
fn drop_waiting(job: &mut Job, gone: &[ProjectPersonId], now: Timestamp) -> Vec<Command> {
    let Some(chat) = &mut job.project else {
        return Vec::new();
    };
    let mut cmds = Vec::new();
    chat.waiting.retain(|message| {
        let outcome = if gone.contains(&message.person) {
            WaitingOutcome::Left
        } else if message.is_expired(now) {
            WaitingOutcome::Expired
        } else {
            return true;
        };
        cmds.push(waited(message, outcome));
        false
    });
    cmds
}

/// Asks the agent to go on with the run that a limit stopped ([`Input::GoOn`]). The thread stays as it is until the agent
/// says something new, so a try that meets the limit again shows nobody anything. One try is on its way at a time: two
/// answers could not be told apart.
pub(super) fn go_on(state: ThreadState, job: &mut Job, now: Timestamp, anew: bool) -> Vec<Command> {
    let stopped = job.project.as_mut().and_then(|chat| chat.stopped.as_mut());
    let Some(stopped) = stopped.filter(|_| state == ThreadState::Blocked) else {
        return Vec::new();
    };
    // one whose answer never came is not waited for longer than for the next
    if stopped.phase != StopPhase::Stands && !stopped.is_due(now) {
        stopped.again |= anew;
        return Vec::new();
    }
    if anew {
        stopped.tries = 0;
    }
    stopped.tried_at = Some(now);
    vec![try_again(stopped)]
}

fn try_again(stopped: &mut StoppedRun) -> Command {
    stopped.phase = StopPhase::Tries;
    stopped.tries = stopped.tries.saturating_add(1);
    stopped.again = false;
    Command::Resume
}

/// A try is over and the run stands still: the next one goes out when something changed meanwhile.
fn stands(stopped: &mut StoppedRun) -> Vec<Command> {
    stopped.phase = StopPhase::Stands;
    if !stopped.again {
        return Vec::new();
    }
    stopped.tries = 0;
    vec![try_again(stopped)]
}

/// The agent was not asked to go on after all ([`Input::NotTried`]).
pub(super) fn not_tried(state: ThreadState, job: &mut Job) -> Vec<Command> {
    let stopped = job.project.as_mut().and_then(|chat| chat.stopped.as_mut());
    stopped
        .filter(|run| state == ThreadState::Blocked && run.phase == StopPhase::Tries)
        .map(stands)
        .unwrap_or_default()
}

/// What an update means for a run that was asked to go on.
pub(super) enum Tried {
    /// Nothing of its own: the update is taken as any other.
    Said,
    /// The run is on its way, or met a limit again: nobody is told.
    Nothing(Vec<Command>),
    /// The run goes on.
    Works,
}

/// Reads `update` for a run that was asked to go on. See [`go_on`].
pub(super) fn tried_again(state: ThreadState, job: &mut Job, update: &AgentUpdate) -> Tried {
    let Some(chat) = job
        .project
        .as_mut()
        .filter(|_| state == ThreadState::Blocked)
    else {
        return Tried::Said;
    };
    let Some(stopped) = chat.stopped.as_mut() else {
        return Tried::Said;
    };
    match update {
        // these two also when no try is known: an answer that came late is no news either
        AgentUpdate::ProjectStopped { why } => {
            stopped.why = *why;
            stopped.phase = StopPhase::MetAgain;
            Tried::Nothing(Vec::new())
        }
        AgentUpdate::Status {
            state: AgentTaskState::Submitted | AgentTaskState::Working,
            ..
        } => {
            stopped.phase = StopPhase::Tries;
            Tried::Nothing(Vec::new())
        }
        AgentUpdate::Status {
            state: AgentTaskState::InputRequired,
            ..
        } if stopped.phase == StopPhase::MetAgain => Tried::Nothing(stands(stopped)),
        // what a task used so far says nothing of a new answer
        AgentUpdate::Usage(_) | AgentUpdate::UsageRejected(_) => Tried::Said,
        _ if stopped.phase == StopPhase::Stands => Tried::Said,
        _ => {
            chat.stopped = None;
            Tried::Works
        }
    }
}

/// The message whose turn it is in `state`: the oldest once the agent is free, or the answer the agent waits for.
fn turn(state: ThreadState, chat: &ProjectChat) -> Option<usize> {
    if state.is_terminal() {
        return (!chat.waiting.is_empty()).then_some(0);
    }
    if state != ThreadState::Blocked {
        return None;
    }
    chat.waiting
        .iter()
        .position(|m| m.answers && m.person == chat.asker)
}

/// Whether [`Input::NextWaiting`] could start something: what the application asks before it reads the project.
pub(super) fn may_start(state: ThreadState, job: &Job) -> bool {
    job.project
        .as_ref()
        .is_some_and(|chat| turn(state, chat).is_some())
}

/// The turn of the next waiting message ([`Input::NextWaiting`]).
pub(super) fn next_waiting(
    state: ThreadState,
    job: &mut Job,
    gone: &[ProjectPersonId],
    now: Timestamp,
    held: bool,
) -> (ThreadState, Vec<Command>) {
    let mut cmds = drop_waiting(job, gone, now);
    if state.is_terminal()
        && job
            .project
            .as_ref()
            .is_some_and(|c| gone.contains(&c.asker))
    {
        // nothing goes on with what they asked: neither their words nor their signature is needed again
        job.task = None;
        job.signed_prompt = None;
    }
    let next = job
        .project
        .as_mut()
        .filter(|_| !held)
        .and_then(|chat| turn(state, chat).map(|index| (chat.waiting.remove(index), chat)));
    let Some((message, chat)) = next else {
        return (state, cmds);
    };
    chat.asker = message.person;
    chat.asked_at = Some(message.at);
    chat.stopped = None;
    if state.is_terminal() {
        // the job that asked is over: what answered it is a message like the others from now on
        for message in &mut chat.waiting {
            message.answers = false;
        }
    }
    cmds.push(waited(&message, WaitingOutcome::Started));
    if state.is_terminal() {
        *job = job.next();
        cmds.push(job_started(job));
    } else if job.hold.take().is_some() {
        job.pick = None;
    }
    if message.answers
        && let Some(answered) = answered_in(&message.parts)
    {
        let who = crate::UserId::new(&message.person.to_string());
        cmds.push(append(
            Actor::user(&who),
            EventBody::QuestionsAnswered(answered),
        ));
    }
    job.answer.reset();
    job.edge_client = message.edge;
    job.tier = message.tier;
    job.tier_cap = message.tier_cap;
    job.network = message.network;
    note_pick(job, message.pick.as_ref());
    job.signed_prompt.clone_from(&message.signed_prompt);
    job.token_cap = message.token_cap;
    job.sandbox_caps = message.sandbox_caps;
    job.unproven = message.unproven;
    note_task(job, &message.text);
    job.note_mentions(&message.mentions);
    cmds.push(Command::Delegate {
        text: message.text,
        catalog: job.catalog.redelivery(),
        mentions: message.mentions,
        parts: message.parts,
        tier: message.tier,
        tier_cap: message.tier_cap,
        network: message.network,
        locale: message.locale,
        pick: message.pick,
        signed_prompt: message.signed_prompt,
        client: message.client,
        subject: message.subject,
    });
    (ThreadState::Queued, cmds)
}

/// Forgets what the job kept of the last question of `person`, whose words are out of the log now
/// ([`Input::WordsErased`]). The count says to whoever kept a reading of the log that it changed.
pub(super) fn words_erased(state: ThreadState, job: &mut Job, person: ProjectPersonId) {
    let Some(chat) = &mut job.project else {
        return;
    };
    chat.erased = chat.erased.saturating_add(1);
    chat.waiting.retain(|message| message.person != person);
    if chat.asker == person && state.is_terminal() {
        job.task = None;
        job.signed_prompt = None;
        job.edge_client = None;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::{Origin, Snapshot, UserId, transition};

    const ANN: ProjectPersonId = ProjectPersonId(Uuid::from_u128(2));
    const BEN: ProjectPersonId = ProjectPersonId(Uuid::from_u128(3));
    const CLEO: ProjectPersonId = ProjectPersonId(Uuid::from_u128(4));

    fn at(hours: i64) -> Timestamp {
        Timestamp::from_second(1_800_000_000 + hours * 3600).unwrap()
    }

    fn chat(state: ThreadState) -> Snapshot {
        Snapshot {
            state,
            job: Job {
                project: Some(Box::new(ProjectChat::new(ANN))),
                ..Job::default()
            },
        }
    }

    fn message(person: ProjectPersonId, id: &str) -> Input {
        Input::UserMessage {
            user: UserId::new(&person.to_string()),
            text: format!("words of {id}"),
            message_id: Some(id.to_owned()),
            run_id: None,
            origin: Origin::Agui,
            catalog: None,
            mentions: Vec::new(),
            parts: Vec::new(),
            tier: None,
            tier_cap: None,
            network: crate::NetworkPin::default(),
            locale: None,
            pick: None,
            signed_prompt: Some(crate::SignedPrompt::new(
                format!("signature-{id}"),
                "a".repeat(43),
            )),
            client: None,
            subject: Some(format!("subject-{id}")),
            edge: None,
        }
    }

    fn from(person: ProjectPersonId, hours: i64, held: bool, input: Input) -> Input {
        Input::FromPerson {
            person,
            at: at(hours),
            held,
            manages: false,
            input: Box::new(input),
        }
    }

    fn next(hours: i64) -> Input {
        Input::NextWaiting {
            gone: Vec::new(),
            now: at(hours),
            held: false,
        }
    }

    fn sent(cmds: &[Command]) -> Vec<(String, Option<String>)> {
        cmds.iter()
            .filter_map(|c| match c {
                Command::Delegate { text, subject, .. } | Command::Steer { text, subject, .. } => {
                    Some((text.clone(), subject.clone()))
                }
                _ => None,
            })
            .collect()
    }

    fn outcomes(cmds: &[Command]) -> Vec<(String, WaitingOutcome)> {
        cmds.iter()
            .filter_map(|c| match c {
                Command::Append(d) => match &d.body {
                    EventBody::MessageWaited(w) => Some((w.message_id.clone(), w.outcome)),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_message_of_another_person_waits_and_starts_with_its_own_signature() {
        let (s, cmds) = transition(
            &chat(ThreadState::Working),
            &from(BEN, 0, false, message(BEN, "b1")),
        )
        .unwrap();
        assert_eq!(s.state, ThreadState::Working);
        assert!(sent(&cmds).is_empty(), "nothing reaches the agent");
        assert!(
            cmds.iter().any(|c| matches!(c, Command::Append(d)
            if matches!(&d.body, EventBody::UserMessage(m) if m.delivery == Some(Delivery::Wait))))
        );
        // it is not Ben's turn while Ann's run is on
        let (s, cmds) = transition(&s, &next(1)).unwrap();
        assert!(cmds.is_empty());
        let done = Snapshot {
            state: ThreadState::Done,
            ..s
        };
        assert!(may_start(done.state, &done.job));
        let (s, cmds) = transition(&done, &next(1)).unwrap();
        assert_eq!(s.state, ThreadState::Queued);
        assert_eq!(s.job.number, 2);
        assert_eq!(
            sent(&cmds),
            [("words of b1".to_owned(), Some("subject-b1".to_owned()))]
        );
        assert_eq!(
            outcomes(&cmds),
            [("b1".to_owned(), WaitingOutcome::Started)]
        );
        let project = s.job.project.unwrap();
        assert_eq!((project.asker, project.started_by), (BEN, ANN));
        assert!(project.waiting.is_empty());
    }

    #[test]
    fn the_asker_steers_and_stop_and_send_of_another_person_stops_nothing() {
        let working = chat(ThreadState::Working);
        let (s, cmds) = transition(&working, &from(ANN, 0, false, message(ANN, "a2"))).unwrap();
        assert_eq!(sent(&cmds).len(), 1);
        let Input::UserMessage {
            user,
            text,
            message_id,
            ..
        } = message(BEN, "b1")
        else {
            unreachable!()
        };
        let stop = Input::StopAndSend {
            user,
            text,
            message_id,
            run_id: None,
            origin: Origin::Agui,
            catalog: None,
            mentions: Vec::new(),
            tier: None,
            tier_cap: None,
            network: crate::NetworkPin::default(),
            locale: None,
            pick: None,
            signed_prompt: None,
            client: None,
            subject: None,
            edge: None,
        };
        let (s, cmds) = transition(&s, &from(BEN, 0, false, stop)).unwrap();
        assert!(
            !cmds
                .iter()
                .any(|c| matches!(c, Command::RequestCancel { .. }))
        );
        assert_eq!(s.job.project.unwrap().waiting.len(), 1);
    }

    #[test]
    fn only_the_asker_or_a_manager_stops_the_run() {
        let cancel = || Input::Cancel {
            user: UserId::new("x"),
        };
        let working = chat(ThreadState::Working);
        assert_eq!(
            transition(&working, &from(BEN, 0, false, cancel())).unwrap_err(),
            TransitionError::NotTheAsker
        );
        for (person, manages) in [(ANN, false), (BEN, true)] {
            let input = Input::FromPerson {
                person,
                at: at(0),
                held: false,
                manages,
                input: Box::new(cancel()),
            };
            let (_, cmds) = transition(&working, &input).unwrap();
            assert!(matches!(cmds[..], [Command::RequestCancel { .. }]));
        }
    }

    #[test]
    fn a_question_stays_open_for_the_person_it_was_asked() {
        let blocked = chat(ThreadState::Blocked);
        let (s, cmds) = transition(&blocked, &from(BEN, 0, false, message(BEN, "b1"))).unwrap();
        assert_eq!(s.state, ThreadState::Blocked);
        assert!(sent(&cmds).is_empty());
        assert!(!may_start(s.state, &s.job), "Ben's words are no answer");
        let (s, cmds) = transition(&s, &from(ANN, 0, false, message(ANN, "a2"))).unwrap();
        assert_eq!(s.state, ThreadState::Queued);
        assert_eq!(sent(&cmds).len(), 1);
        assert_eq!(s.job.number, 1);
    }

    #[test]
    fn a_paused_project_keeps_every_message_until_it_goes_on() {
        let done = chat(ThreadState::Done);
        let (s, cmds) = transition(&done, &from(ANN, 0, true, message(ANN, "a1"))).unwrap();
        assert_eq!(s.state, ThreadState::Done);
        assert!(sent(&cmds).is_empty());
        let held = Input::NextWaiting {
            gone: Vec::new(),
            now: at(1),
            held: true,
        };
        assert!(transition(&s, &held).unwrap().1.is_empty());
        let (s, _) = transition(&s, &from(BEN, 1, false, message(BEN, "b1"))).unwrap();
        let (s, cmds) = transition(&s, &next(1)).unwrap();
        assert_eq!(
            outcomes(&cmds),
            [("a1".to_owned(), WaitingOutcome::Started)]
        );
        assert_eq!(s.job.project.unwrap().waiting.len(), 1);
    }

    #[test]
    fn the_answer_given_while_paused_goes_on_with_the_same_job() {
        let blocked = chat(ThreadState::Blocked);
        let (s, _) = transition(&blocked, &from(BEN, 0, false, message(BEN, "b1"))).unwrap();
        let (s, _) = transition(&s, &from(ANN, 0, true, message(ANN, "a2"))).unwrap();
        let (s, cmds) = transition(&s, &next(1)).unwrap();
        assert_eq!(
            outcomes(&cmds),
            [("a2".to_owned(), WaitingOutcome::Started)]
        );
        assert_eq!((s.state, s.job.number), (ThreadState::Queued, 1));
    }

    #[test]
    fn what_waited_a_day_and_what_a_removed_person_sent_is_dropped() {
        let mut s = chat(ThreadState::Working);
        for (person, hours, id) in [(BEN, 0, "old"), (CLEO, 20, "gone"), (BEN, 21, "new")] {
            s = transition(&s, &from(person, hours, false, message(person, id)))
                .unwrap()
                .0;
        }
        s.state = ThreadState::Cancelled;
        let input = Input::NextWaiting {
            gone: vec![CLEO],
            now: at(24),
            held: false,
        };
        let (s, cmds) = transition(&s, &input).unwrap();
        assert_eq!(
            outcomes(&cmds),
            [
                ("old".to_owned(), WaitingOutcome::Expired),
                ("gone".to_owned(), WaitingOutcome::Left),
                ("new".to_owned(), WaitingOutcome::Started),
            ]
        );
        assert!(s.job.project.unwrap().waiting.is_empty());
    }

    #[test]
    fn a_paused_project_answers_no_tool_call_and_words_never_do() {
        let mut held = chat(ThreadState::Blocked);
        held.job.approval.open = Some("call-1".to_owned());
        let yes = Input::Approval {
            user: UserId::new("x"),
            call_id: "call-1".to_owned(),
            decision: crate::ToolApprovalDecision::Allow,
            tier: None,
            tier_cap: None,
            network: crate::NetworkPin::default(),
        };
        assert_eq!(
            transition(&held, &from(ANN, 0, true, yes.clone())).unwrap_err(),
            TransitionError::ProjectPaused
        );
        for paused in [true, false] {
            assert_eq!(
                transition(&held, &from(ANN, 0, paused, message(ANN, "a2"))).unwrap_err(),
                TransitionError::ApprovalPending {
                    call_id: "call-1".to_owned()
                },
            );
        }
        // what somebody else says waits all the same, and the call stays open
        let (s, _) = transition(&held, &from(BEN, 0, true, message(BEN, "b1"))).unwrap();
        assert_eq!(s.job.approval.open.as_deref(), Some("call-1"));
        assert!(transition(&s, &from(ANN, 0, false, yes)).is_ok());
    }

    #[test]
    fn an_answer_whose_job_was_stopped_is_a_message_like_the_others() {
        let blocked = chat(ThreadState::Blocked);
        let (s, _) = transition(&blocked, &from(BEN, 0, false, message(BEN, "b1"))).unwrap();
        let (s, _) = transition(&s, &from(ANN, 0, true, message(ANN, "a2"))).unwrap();
        let stopped = Snapshot {
            state: ThreadState::Cancelled,
            ..s
        };
        let (s, _) = transition(&stopped, &next(1)).unwrap();
        let project = s.job.project.as_ref().unwrap();
        assert_eq!(project.asker, BEN);
        assert!(!project.waiting[0].answers);
        assert!(!may_start(ThreadState::Blocked, &s.job));
    }

    #[test]
    fn erased_words_leave_nothing_in_the_job() {
        let done = chat(ThreadState::Working);
        let (mut s, _) = transition(&done, &from(BEN, 0, false, message(BEN, "b1"))).unwrap();
        s.state = ThreadState::Done;
        s.job.task = Some("words".to_owned());
        s.job.signed_prompt = Some(crate::SignedPrompt::new("s".to_owned(), "a".repeat(43)));
        let (kept, _) = transition(
            &s,
            &Input::WordsErased {
                person: BEN,
                title: false,
            },
        )
        .unwrap();
        assert_eq!(kept.job.task.as_deref(), Some("words"), "Ann asked that");
        let project = kept.job.project.as_ref().unwrap();
        assert_eq!((project.erased, project.waiting.len()), (1, 0));
        let (s, cmds) = transition(
            &kept,
            &Input::WordsErased {
                person: ANN,
                title: false,
            },
        )
        .unwrap();
        assert!(cmds.is_empty() && s.job.task.is_none() && s.job.signed_prompt.is_none());
        assert_eq!(s.job.project.unwrap().erased, 2);
    }

    #[test]
    fn data_and_mentions_take_room_too() {
        let mut big = message(BEN, "b1");
        if let Input::UserMessage { parts, .. } = &mut big {
            *parts = vec![crate::MessagePart::Data {
                media_type: "application/json".to_owned(),
                data: serde_json::json!({"x": "y".repeat(crate::MAX_WAITING_BYTES)}),
            }];
        }
        assert_eq!(
            transition(&chat(ThreadState::Working), &from(BEN, 0, false, big)).unwrap_err(),
            TransitionError::TooManyWaiting
        );
    }

    #[test]
    fn a_full_queue_refuses_the_next_one() {
        let mut s = chat(ThreadState::Working);
        for n in 0..crate::MAX_WAITING_MESSAGES {
            s = transition(&s, &from(BEN, 0, false, message(BEN, &n.to_string())))
                .unwrap()
                .0;
        }
        assert_eq!(
            transition(&s, &from(BEN, 0, false, message(BEN, "more"))).unwrap_err(),
            TransitionError::TooManyWaiting
        );
    }

    fn says(update: AgentUpdate) -> Input {
        Input::Agent {
            agent: crate::AgentId::new("a"),
            revision: None,
            update,
        }
    }

    fn status(state: AgentTaskState) -> Input {
        says(AgentUpdate::Status {
            state,
            detail: Some("The limit is reached.".to_owned()),
            tier: None,
            network_tier: None,
        })
    }

    fn step(snapshot: &mut Snapshot, input: &Input) -> Vec<Command> {
        let (after, cmds) = transition(snapshot, input).unwrap();
        *snapshot = after;
        cmds
    }

    /// Ann's run, sent at hour 0 and stopped by `why`.
    fn stopped(why: ProjectStop) -> Snapshot {
        let mut now = chat(ThreadState::Idle);
        step(&mut now, &from(ANN, 0, false, message(ANN, "a1")));
        step(&mut now, &says(AgentUpdate::ProjectStopped { why }));
        step(&mut now, &status(AgentTaskState::InputRequired));
        assert_eq!(now.state, ThreadState::Blocked);
        now
    }

    fn run(snapshot: &Snapshot) -> Option<&crate::StoppedRun> {
        snapshot.job.project.as_ref().unwrap().stopped.as_ref()
    }

    fn go(hours: i64, anew: bool) -> Input {
        Input::GoOn {
            now: at(hours),
            anew,
        }
    }

    #[test]
    fn a_try_that_meets_the_limit_again_is_seen_by_nobody() {
        let mut now = stopped(ProjectStop::Limit);
        for tries in 1..=2 {
            assert_eq!(step(&mut now, &go(tries, false)), [Command::Resume]);
            for input in [
                status(AgentTaskState::Working),
                says(AgentUpdate::ProjectStopped {
                    why: ProjectStop::OwnerSpent,
                }),
                status(AgentTaskState::InputRequired),
            ] {
                assert_eq!(step(&mut now, &input), [], "{input:?}");
                assert_eq!(now.state, ThreadState::Blocked);
            }
            let run = run(&now).unwrap();
            assert_eq!(
                (run.why, run.phase, i64::from(run.tries)),
                (ProjectStop::OwnerSpent, StopPhase::Stands, tries)
            );
        }
    }

    #[test]
    fn a_change_during_a_try_is_tried_after_it_and_nobody_is_told_twice() {
        let stop = || {
            says(AgentUpdate::ProjectStopped {
                why: ProjectStop::Limit,
            })
        };
        // the owner signs before the first try has met the limit, or between its stop and its status
        for signs_at in 0..3 {
            let mut now = stopped(ProjectStop::Limit);
            step(&mut now, &from(BEN, 1, false, message(BEN, "b1")));
            let mut asked = 0;
            for (at, input) in [
                status(AgentTaskState::Working),
                stop(),
                status(AgentTaskState::InputRequired),
            ]
            .iter()
            .enumerate()
            {
                if at == signs_at {
                    assert_eq!(step(&mut now, &go(1, true)), [], "one is on its way");
                }
                let cmds = step(&mut now, input);
                assert!(cmds.iter().all(|c| *c == Command::Resume), "{cmds:?}");
                asked += cmds.len();
            }
            assert_eq!(asked, 1, "signed before step {signs_at}");
            for input in [stop(), status(AgentTaskState::InputRequired)] {
                assert_eq!(step(&mut now, &input), []);
            }
            assert_eq!(run(&now).unwrap().phase, StopPhase::Stands);
        }
    }

    #[test]
    fn a_run_that_goes_on_works_again_before_it_says_so() {
        for (update, ends) in [
            (
                AgentUpdate::Message {
                    message_id: "m".to_owned(),
                    text: "here it is".to_owned(),
                    is_final: false,
                    purpose: None,
                },
                ThreadState::Working,
            ),
            (
                AgentUpdate::Status {
                    state: AgentTaskState::Completed,
                    detail: None,
                    tier: None,
                    network_tier: None,
                },
                ThreadState::Done,
            ),
            // a question of its own, not the limit
            (
                AgentUpdate::Status {
                    state: AgentTaskState::InputRequired,
                    detail: Some("Which file?".to_owned()),
                    tier: None,
                    network_tier: None,
                },
                ThreadState::Blocked,
            ),
        ] {
            let mut now = stopped(ProjectStop::Limit);
            step(&mut now, &go(1, false));
            step(&mut now, &status(AgentTaskState::Working));
            assert!(!step(&mut now, &says(update.clone())).is_empty());
            assert_eq!(now.state, ends, "{update:?}");
            assert_eq!(run(&now), None, "{update:?}");
        }
    }

    #[test]
    fn tries_wait_longer_each_time_until_something_changes() {
        let mut run = crate::StoppedRun::new(ProjectStop::Limit);
        assert!(run.is_due(at(0)), "the first is made at once");
        run.tried_at = Some(at(0));
        let mut waits = Vec::new();
        for tries in 1..=6 {
            run.tries = tries;
            waits.push(run.wait().as_mins());
        }
        assert_eq!(waits, [10, 20, 40, 60, 60, 60]);
        assert!(!run.is_due(at(0)) && run.is_due(at(1)));

        let mut now = stopped(ProjectStop::Limit);
        step(&mut now, &go(1, false));
        assert_eq!(step(&mut now, &go(1, false)), [], "one is on its way");
        // one that was not sent is over, and what changed meanwhile is tried
        assert_eq!(step(&mut now, &go(1, true)), []);
        assert_eq!(step(&mut now, &Input::NotTried), [Command::Resume]);
        assert_eq!(self::run(&now).unwrap().tries, 1);
        assert_eq!(step(&mut now, &Input::NotTried), []);
        assert_eq!(self::run(&now).unwrap().phase, StopPhase::Stands);
        assert_eq!(step(&mut now, &go(1, false)), [Command::Resume]);
        // one that never came back does not end the tries
        assert_eq!(step(&mut now, &go(2, false)), [Command::Resume]);
    }

    #[test]
    fn whoever_writes_has_it_tried_and_the_asker_goes_on_themselves() {
        let mut now = stopped(ProjectStop::Limit);
        let held = step(&mut now.clone(), &from(BEN, 1, true, message(BEN, "b0")));
        assert!(!held.contains(&Command::Resume), "a paused project");
        let cmds = step(&mut now, &from(BEN, 1, false, message(BEN, "b1")));
        assert!(cmds.contains(&Command::Resume) && sent(&cmds).is_empty());
        let cmds = step(&mut now, &from(ANN, 2, false, message(ANN, "a2")));
        assert_eq!(sent(&cmds).len(), 1);
        assert_eq!((now.state, run(&now)), (ThreadState::Queued, None));
    }

    #[test]
    fn a_stopped_run_makes_way_for_others_and_ends_with_its_signature() {
        let way = |now: &Snapshot, hours| now.job.project.as_ref().unwrap().makes_way(at(hours));
        let mut limit = stopped(ProjectStop::Limit);
        let mut share = stopped(ProjectStop::PersonLimit);
        assert!(!way(&limit, 23) && !way(&share, 23));
        assert!(way(&limit, 24) && way(&share, 24));
        for now in [&mut limit, &mut share] {
            step(now, &from(BEN, 1, false, message(BEN, "b1")));
        }
        assert!(!way(&limit, 2), "nobody could go on");
        assert!(way(&share, 2), "only her share is used");
        assert!(!way(&chat(ThreadState::Working), 99), "nothing stopped it");
    }

    #[test]
    fn nothing_goes_on_that_does_not_stand_still() {
        for state in [
            ThreadState::Idle,
            ThreadState::Working,
            ThreadState::Blocked,
        ] {
            let mut now = chat(state);
            assert_eq!(step(&mut now, &go(1, true)), []);
            assert_eq!(now.state, state);
        }
        // the row of a chat written before this existed
        let old: ProjectChat =
            serde_json::from_value(serde_json::json!({"asker": ANN, "startedBy": ANN})).unwrap();
        assert_eq!((old.asked_at, old.stopped), (None, None));
    }
}
