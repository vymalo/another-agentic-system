//! A run's events, as the engine streams them, mapped to the port's envelopes.
//!
//! The keys are the ones `orch-a2a-mapping` gives the same news from an A2A agent, so a thread's log
//! reads the same whichever way its agent was reached:
//!
//! | The engine says | Envelope | Key |
//! |---|---|---|
//! | the run was started by this send | `task_state: submitted`, no update, then `working` | `Turn("<run>:status:submitted")`, `Turn("<run>:status:working")` |
//! | a status (read from the store), a snapshot, the end | `Status` | `Turn("<run>:status:<state>")` |
//! | a worker took the run (`claimed`), or the first piece or step, while the store still says `submitted` | `Status`, working | `Turn("<run>:status:working")` |
//! | a piece of the reply `S` at byte `o` | `live: Reply`, no update | `Turn("<run>:live:S:o")` |
//! | the reply `S` whole, once its last piece came and none was lost | `Message`, working text, or the answer when it is the run's output or question | `Task("a2a:msg:S")` |
//! | a piece of the reasoning `R` at byte `o` | `live: Reasoning`, no update | `Turn("<run>:live:R:o")` |
//! | the reasoning `R` whole, when its stream ends | `Reasoning`, bounded by `MAX_REASONING_BYTES` | `Task("a2a:<run>:reasoning:R")` |
//! | a step | `Step`, its id `<run>/<step id>` | `Turn("<run>:step:<step id>:<state>")` |
//! | the run waits on a `questions/v1` set | `QuestionsAsked`, **before** the `input_required` status, once per `ask_id` | `Task("a2a:<run>:questions:<ask id>")` |
//! | the run waits on a hook's approval of a tool call (`approvals/v1`): the call's id, tool, question and arguments | `ToolApprovalAsked`, **before** the `input_required` status, once per call id; `run` is the run's id, and `arguments_cut` says the arguments are not what runs | `Task("a2a:<run>:approval:<call id>")` |
//! | a model call's usage report (`usage/v1`): its model, tokens and window | `Usage(Call)`, its step `<run>/<step id>`; a report that fails the door is `UsageRejected` | `Task("a2a:<run>:usage:<call>")`, `Turn("<run>:usage-rejected")` |
//!
//! A run that waits (a question, or a hook's approval) is `input_required` with the question as its
//! words; a set of questions is read as `orch-a2a-mapping` reads an A2A agent's (`QuestionsAskedData::from_value`, which
//! fails closed: a set that breaks a rule is dropped and the words stay the one text question); a finished run is `completed` with its output. The stream ends with the status that leaves
//! the run finished or waiting. A failure's words (the engine's `error`) are never passed on.

use std::collections::VecDeque;

use adam_engine::adam_runtime::{
    RunEvent, StepEvent, StepKind as EngineStepKind, StepState as EngineStepState, UsageEvent,
};
use adam_engine::{EngineEvent, RunEvents, RunInfo, RunState};
use futures::StreamExt as _;
use orch_core::{
    AgentTaskState, AgentUpdate, LiveChunk, LiveEnd, LiveKind, MessagePurpose, QuestionsAskedData,
    StepKind, StepOutput, StepReport, StepState, TokenCounts, ToolApprovalAsked, UsageCall,
    UsageUpdate, bound_reasoning,
};
use orch_ports::{AgentEnvelope, AgentError, AgentStream, IdemKey};

use super::{Inner, engine_error};

/// The detail of the status a worker emits when it takes a run for the first time
/// (`adam_runtime::RunEvent::Status`).
const CLAIMED: &str = "claimed";

/// How many reasoning streams are collected at once; the oldest is dropped past it.
const MAX_OPEN_REASONING: usize = 4;

/// A stream's text as its pieces built it. A piece that leaves a gap marks it lost: the whole is then
/// not known.
#[derive(Debug)]
pub(crate) struct Collected {
    id: String,
    text: String,
    next: u64,
    lost: bool,
}

impl Collected {
    fn new(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            text: String::new(),
            next: 0,
            lost: false,
        }
    }

    /// Adds the piece at `offset`: what extends the text is kept, an overlap is trimmed, a gap
    /// marks the text lost.
    pub(crate) fn add(&mut self, offset: u64, piece: &str) {
        let len = piece.len() as u64;
        if offset > self.next {
            self.lost = true;
            return;
        }
        let skip = usize::try_from(self.next - offset).unwrap_or(usize::MAX);
        if skip >= piece.len() {
            return;
        }
        match piece.get(skip..) {
            Some(rest) => {
                self.text.push_str(rest);
                self.next = offset + len;
            }
            None => self.lost = true,
        }
    }
}

/// The state of one stream of envelopes.
struct Follow {
    inner: std::sync::Arc<Inner>,
    events: RunEvents,
    run: String,
    conversation: String,
    queue: VecDeque<Result<AgentEnvelope, AgentError>>,
    ended: bool,
    /// The reply stream that is being written.
    reply: Option<Collected>,
    /// The last reply whose stream ended whole and that no envelope said yet: working text, or the
    /// answer when the run ends with it.
    words: Option<Collected>,
    /// Whether any piece of a reply came on this stream. A stream opened after the run went on (the
    /// engine's events are "from now on") may see none of it.
    seen_reply: bool,
    reasoning: Vec<Collected>,
    /// Whether this stream said the run works: the engine's run stays `submitted` in the store until
    /// its first commit, while the model already writes.
    working: bool,
    /// The `ask_id` of the set this stream said, so that a set is said once.
    asked: Option<String>,
    /// The call whose approval this stream said, so that it is said once.
    approval_asked: Option<String>,
    /// Held while the stream lives (the host's [`RunFollower`](super::RunFollower)).
    _guard: Option<Box<dyn Send>>,
}

fn envelope(run: &str, conversation: &str, key: IdemKey) -> AgentEnvelope {
    AgentEnvelope {
        task_id: run.to_owned(),
        context_id: conversation.to_owned(),
        task_state: None,
        revision: None,
        key,
        update: None,
        live: None,
    }
}

const fn task_state(state: RunState) -> AgentTaskState {
    match state {
        RunState::Submitted => AgentTaskState::Submitted,
        RunState::Waiting | RunState::AwaitingApproval => AgentTaskState::InputRequired,
        RunState::Done => AgentTaskState::Completed,
        RunState::Failed => AgentTaskState::Failed,
        RunState::Cancelled => AgentTaskState::Canceled,
        // `Working`, and a state a later engine adds: it is not an end.
        _ => AgentTaskState::Working,
    }
}

const fn slug(state: AgentTaskState) -> &'static str {
    match state {
        AgentTaskState::Submitted => "submitted",
        AgentTaskState::Working => "working",
        AgentTaskState::InputRequired => "input_required",
        AgentTaskState::AuthRequired => "auth_required",
        AgentTaskState::Completed => "completed",
        AgentTaskState::Failed => "failed",
        AgentTaskState::Canceled => "canceled",
        AgentTaskState::Rejected => "rejected",
    }
}

/// The run's words for its state: the answer of a finished run, the question of a waiting one. A
/// failure says none.
fn words_of(info: &RunInfo) -> Option<String> {
    match info.state {
        RunState::Done => info.output.clone(),
        RunState::Waiting | RunState::AwaitingApproval => info.question.clone(),
        _ => None,
    }
}

/// The run's state as one envelope.
pub(crate) fn status(info: &RunInfo) -> AgentEnvelope {
    let run = info.run.0.to_string();
    let state = task_state(info.state);
    let mut env = envelope(
        &run,
        info.conversation.as_str(),
        IdemKey::Turn(format!("{run}:status:{}", slug(state))),
    );
    env.task_state = Some(state);
    if state != AgentTaskState::Submitted {
        env.update = Some(AgentUpdate::Status {
            network_tier: None,
            state,
            detail: words_of(info),
            tier: None,
        });
    }
    env
}

/// The set the run waits on, as the update an A2A agent's is (`QuestionsAskedData::from_value`: checked
/// again with the crate, an `explore` dropped, fail closed). `None` for a run that waits on no set and
/// for one whose set breaks a rule.
fn questions_envelope(info: &RunInfo) -> Option<AgentEnvelope> {
    let set = info.questions.as_ref()?;
    let value = serde_json::to_value(set).ok()?;
    let asked = QuestionsAskedData::from_value(&value).ok()?;
    let run = info.run.0.to_string();
    let mut env = envelope(
        &run,
        info.conversation.as_str(),
        IdemKey::Task(format!("a2a:{run}:questions:{}", asked.ask_id)),
    );
    env.update = Some(AgentUpdate::QuestionsAsked(asked));
    Some(env)
}

/// The longest string the engine keeps in a step's input (`STEP_INPUT_STRING_MAX_CHARS`): a string
/// of exactly this many characters that ends in an ellipsis is one the engine cut.
const ENGINE_CUT_STRING_CHARS: usize = 512;

/// Whether the engine cut `arguments`, or has none to show (`approvals/v1`, guard 6: the arguments
/// shown are what will run, else the ask says they are not).
///
/// The engine marks a cut in two ways: a string past 512 characters is cut to 512 ending in `…`,
/// and an input past its byte bound is replaced by `{"_cut": true, "bytes": n}`. **Missing
/// arguments are reported as cut**: the engine sends none both for a call with no arguments and for
/// a call whose steps carry no input (`StepIo::off`), and nothing in the run's state tells the two
/// apart. Fail closed: a client that sees `argumentsCut` offers no blind Allow, and the person may
/// still refuse.
fn arguments_cut(arguments: Option<&serde_json::Map<String, serde_json::Value>>) -> bool {
    fn cut_value(value: &serde_json::Value) -> bool {
        match value {
            serde_json::Value::String(text) => {
                text.chars().count() == ENGINE_CUT_STRING_CHARS && text.ends_with('…')
            }
            serde_json::Value::Array(items) => items.iter().any(cut_value),
            serde_json::Value::Object(map) => map.values().any(cut_value),
            _ => false,
        }
    }
    let Some(map) = arguments else {
        return true;
    };
    map.get("_cut") == Some(&serde_json::Value::Bool(true)) || map.values().any(cut_value)
}

/// The call the run waits to have approved, as the update the core logs (`approvals/v1`). `None`
/// for a run that waits on no approval and for an ask that breaks a bound of the contract (fail
/// closed: the status's words stay the ask).
fn approval_envelope(info: &RunInfo) -> Option<AgentEnvelope> {
    let request = info.approval.as_ref()?;
    let run = info.run.0.to_string();
    let cut = arguments_cut(request.arguments.as_ref());
    let asked = ToolApprovalAsked::new(
        request.call_id.clone(),
        request.tool.clone(),
        request.question.clone(),
        request.arguments.clone(),
        cut,
    )
    .and_then(|asked| asked.with_run(run.clone()))
    .ok()?;
    let mut env = envelope(
        &run,
        info.conversation.as_str(),
        IdemKey::Task(format!("a2a:{run}:approval:{}", asked.call_id)),
    );
    env.update = Some(AgentUpdate::ToolApprovalAsked(asked));
    Some(env)
}

/// The run's state as the envelopes of a snapshot: the set or the call it waits on, if any, then
/// its status.
pub(crate) fn snapshot_envelopes(info: &RunInfo) -> Vec<AgentEnvelope> {
    questions_envelope(info)
        .into_iter()
        .chain(approval_envelope(info))
        .chain(std::iter::once(status(info)))
        .collect()
}

/// The envelope that names a run this send started.
pub(crate) fn submitted(run: &str, conversation: &str) -> AgentEnvelope {
    let mut env = envelope(
        run,
        conversation,
        IdemKey::Turn(format!("{run}:status:submitted")),
    );
    env.task_state = Some(AgentTaskState::Submitted);
    env
}

fn step_kind(kind: EngineStepKind) -> StepKind {
    match kind {
        EngineStepKind::Subagent => StepKind::Subagent,
        EngineStepKind::Command => StepKind::Command,
        EngineStepKind::Message => StepKind::Message,
        // `Tool`, and a kind a later engine adds
        _ => StepKind::Tool,
    }
}

fn step_state(state: EngineStepState) -> StepState {
    match state {
        EngineStepState::Running => StepState::Running,
        EngineStepState::Waiting => StepState::Waiting,
        EngineStepState::Completed => StepState::Completed,
        EngineStepState::Failed => StepState::Failed,
        // `Canceled`, and a state a later engine adds: an end that is no success
        _ => StepState::Canceled,
    }
}

/// A step as the port reports it: its ids made the run's own, as the A2A mapping makes them.
pub(crate) fn step(run: &str, conversation: &str, step: StepEvent) -> AgentEnvelope {
    let state = step_state(step.state);
    let mut env = envelope(
        run,
        conversation,
        IdemKey::Turn(format!("{run}:step:{}:{}", step.id, state.as_str())),
    );
    env.update = Some(AgentUpdate::Step(StepReport {
        id: format!("{run}/{}", step.id),
        parent: step.parent.map(|parent| format!("{run}/{parent}")),
        kind: step_kind(step.kind),
        label: step.label,
        state,
        icon: step.icon.map(|icon| icon.as_str().to_owned()),
        detail: step.detail,
        input: step.input,
        output: step.output.map(|output| StepOutput {
            text: output.text,
            truncated: output.truncated,
            bytes: output.bytes,
            error: output.error,
        }),
    }));
    env
}

/// A model call's usage report as the port reports it, under the key the A2A mapping gives the same
/// call (`a2a:<run>:usage:<call>`), its step made the run's own. The report goes through the core's
/// door here, as the A2A mapping parses it: a billing id that is no label is left out, never a
/// reason to drop the call; a report that still fails is `UsageRejected`.
pub(crate) fn usage(run: &str, conversation: &str, usage: UsageEvent) -> AgentEnvelope {
    let tokens = TokenCounts {
        input_tokens: usage.usage.input_tokens,
        output_tokens: usage.usage.output_tokens,
        total_tokens: usage
            .usage
            .input_tokens
            .saturating_add(usage.usage.output_tokens),
        reasoning_tokens: usage.usage.reasoning_tokens,
        cached_input_tokens: usage.usage.cached_input_tokens,
        cache_write_input_tokens: usage.usage.cache_write_input_tokens,
    };
    let mut call = UsageCall {
        task: run.to_owned(),
        call: usage.call,
        step: usage.step.map(|step| format!("{run}/{step}")),
        provider: usage.provider,
        model: usage.model,
        tokens,
        context_window: usage.context_window,
        billing_id: usage.usage.billing_id,
        // The engine's report at the pinned adam-rs names no response id.
        response_id: None,
        // What the call's tool list weighed, as the engine measured it: the client cannot see the tools
        // of an agent that loads them on demand.
        tools_bytes: usage.usage.tools_bytes,
        tools_tokens: usage.usage.tools_tokens,
    };
    if call.billing_id.is_some() && call.check().is_err() {
        call.billing_id = None;
    }
    let (key, update) = match call.check() {
        Ok(()) => (
            IdemKey::Task(format!("a2a:{run}:usage:{}", call.call)),
            AgentUpdate::Usage(UsageUpdate::Call(call)),
        ),
        Err(why) => (
            IdemKey::Turn(format!("{run}:usage-rejected")),
            AgentUpdate::UsageRejected(why),
        ),
    };
    let mut env = envelope(run, conversation, key);
    env.update = Some(update);
    env
}

impl Follow {
    fn push(&mut self, env: AgentEnvelope) {
        self.queue.push_back(Ok(env));
    }

    fn fail(&mut self, error: AgentError) {
        self.ended = true;
        self.queue.push_back(Err(error));
    }

    /// The whole text of a reply stream, as a message.
    fn message(&mut self, words: Collected, text: String, purpose: MessagePurpose) {
        self.say(words.id, text, purpose);
    }

    fn say(&mut self, message_id: String, text: String, purpose: MessagePurpose) {
        let mut env = envelope(
            &self.run,
            &self.conversation,
            IdemKey::Task(format!("a2a:msg:{message_id}")),
        );
        env.update = Some(AgentUpdate::Message {
            message_id,
            text,
            is_final: true,
            purpose: Some(purpose),
        });
        self.push(env);
    }

    /// The reply said whole and not yet logged is working text: more work came after it.
    fn flush_words(&mut self) {
        if let Some(words) = self.words.take() {
            let text = words.text.clone();
            if !text.trim().is_empty() {
                self.message(words, text, MessagePurpose::Working);
            }
        }
    }

    /// The run is in `info`'s state. A run that ended or waits ends the stream, its last reply said
    /// first: as the answer when it is the run's words, as working text otherwise.
    fn state(&mut self, info: &RunInfo) {
        let ends = info.state.is_terminal() || info.state.waits_for_the_person();
        if ends {
            let said = words_of(info);
            match (self.words.take(), said.as_deref()) {
                (Some(words), Some(said)) if words.text.trim() == said.trim() => {
                    let text = said.to_owned();
                    self.message(words, text, MessagePurpose::Answer);
                }
                // The run went on before this stream was opened (an answer to a question set can
                // finish a fast run before `events` subscribes, and the events are "from now on"),
                // so none of its text came here. The store has the answer whole and decides (the
                // notification never is the truth): it is said from there, as the run's answer.
                (None, Some(said))
                    if info.state == RunState::Done
                        && !self.seen_reply
                        && !said.trim().is_empty() =>
                {
                    let text = said.to_owned();
                    self.say(format!("{}:answer", self.run), text, MessagePurpose::Answer);
                }
                (words, _) => {
                    self.words = words;
                    self.flush_words();
                }
            }
            self.ended = true;
        }
        // The set comes before the status that makes the interrupt, so the projection holds it
        // when the status arrives (as the A2A mapping orders them), and it is said once.
        if info.state.waits_for_the_person()
            && let Some(asked) = questions_envelope(info)
            && let Some(AgentUpdate::QuestionsAsked(data)) = &asked.update
            && self.asked.as_deref() != Some(data.ask_id.as_str())
        {
            self.asked = Some(data.ask_id.clone());
            self.push(asked);
        }
        // Likewise the call a hook holds: the ask, once, before the status that pauses the run.
        if info.state == RunState::AwaitingApproval
            && let Some(asked) = approval_envelope(info)
            && let Some(AgentUpdate::ToolApprovalAsked(data)) = &asked.update
            && self.approval_asked.as_deref() != Some(data.call_id.as_str())
        {
            self.approval_asked = Some(data.call_id.clone());
            self.push(asked);
        }
        if info.state == RunState::Working {
            if self.working {
                // said already: the status says nothing new
                return;
            }
            self.working = true;
        }
        self.push(status(info));
    }

    /// The run works: a worker took it, or a piece or a step came, as an A2A agent's `working`
    /// status comes before its words. Said once per stream; the orchestrator opens the agent's invocation on it, so the
    /// live pieces after it have a place on the screen.
    fn works(&mut self) {
        if self.working {
            return;
        }
        self.working = true;
        let mut env = envelope(
            &self.run,
            &self.conversation,
            IdemKey::Turn(format!("{}:status:working", self.run)),
        );
        env.task_state = Some(AgentTaskState::Working);
        env.update = Some(AgentUpdate::Status {
            network_tier: None,
            state: AgentTaskState::Working,
            detail: None,
            tier: None,
        });
        self.push(env);
    }

    /// Reads the run from the store: what a status, an approval or a lag says to read.
    async fn read(&mut self) {
        match self.inner.engine.get(self.inner.run_id(&self.run)).await {
            Ok(Some(info)) if info.state.is_terminal() => {
                // The engine's own `Ended` follows and says it, so it is said once.
            }
            Ok(Some(info)) => self.state(&info),
            Ok(None) => self.fail(AgentError::TaskNotFound(self.run.clone())),
            Err(error) => self.fail(engine_error(error, &self.run)),
        }
    }

    fn live(
        &mut self,
        stream: String,
        offset: u64,
        text: String,
        last: bool,
        abandoned: bool,
        kind: LiveKind,
    ) {
        self.works();
        let end = if abandoned {
            LiveEnd::Abandoned
        } else if last {
            LiveEnd::Last
        } else {
            LiveEnd::Open
        };
        let mut env = envelope(
            &self.run,
            &self.conversation,
            IdemKey::Turn(format!("{}:live:{stream}:{offset}", self.run)),
        );
        env.live = Some(LiveChunk {
            message_id: stream.clone(),
            offset,
            text: text.clone(),
            end,
            kind,
        });
        self.push(env);
        match kind {
            LiveKind::Reply => {
                self.seen_reply = true;
                self.reply_piece(stream, offset, &text, end);
            }
            LiveKind::Reasoning => self.reasoning_piece(stream, offset, &text, end),
            // Relayed, and never logged: the artifact of the call states the whole surface.
            LiveKind::Surface => {}
        }
    }

    fn reply_piece(&mut self, stream: String, offset: u64, text: &str, end: LiveEnd) {
        if self.reply.as_ref().is_none_or(|reply| reply.id != stream) {
            // A new reply: the one before it, if it ended whole, was working text.
            self.flush_words();
            if offset != 0 {
                // Joined mid-way: the whole is not known, so it is not logged from here.
                self.reply = None;
                return;
            }
            self.reply = Some(Collected::new(&stream));
        }
        let Some(reply) = self.reply.as_mut() else {
            return;
        };
        reply.add(offset, text);
        match end {
            LiveEnd::Open => {}
            LiveEnd::Last => {
                if let Some(reply) = self.reply.take().filter(|reply| !reply.lost) {
                    self.words = Some(reply);
                }
            }
            LiveEnd::Abandoned => self.reply = None,
        }
    }

    fn reasoning_piece(&mut self, stream: String, offset: u64, text: &str, end: LiveEnd) {
        let at = match self.reasoning.iter().position(|c| c.id == stream) {
            Some(at) => at,
            None if offset == 0 => {
                if self.reasoning.len() == MAX_OPEN_REASONING {
                    self.reasoning.remove(0);
                }
                self.reasoning.push(Collected::new(&stream));
                self.reasoning.len() - 1
            }
            // Joined mid-way: the beginning is not held, so the whole is not either.
            None => return,
        };
        self.reasoning[at].add(offset, text);
        if end == LiveEnd::Open {
            return;
        }
        let done = self.reasoning.remove(at);
        if done.text.trim().is_empty() {
            return;
        }
        let (text, cut) = bound_reasoning(&done.text);
        let mut env = envelope(
            &self.run,
            &self.conversation,
            IdemKey::Task(format!("a2a:{}:reasoning:{}", self.run, done.id)),
        );
        env.update = Some(AgentUpdate::Reasoning {
            message_id: done.id,
            text,
            truncated: cut || done.lost || end == LiveEnd::Abandoned,
        });
        self.push(env);
    }

    async fn event(&mut self, event: EngineEvent) {
        match event {
            // A worker took the run (`claimed`): it is stepped now, though the store still says
            // `submitted` until its first commit.
            EngineEvent::Live(RunEvent::Status {
                detail: Some(detail),
                ..
            }) if detail == CLAIMED => {
                self.works();
                self.read().await;
            }
            // The set is read from the run with its status, so it comes before it and once
            // (`state`); a stream opened on a run that already waits starts with this event.
            EngineEvent::Live(RunEvent::Status { .. })
            | EngineEvent::ApprovalAsked(_)
            | EngineEvent::QuestionsAsked(_) => {
                self.read().await;
            }
            EngineEvent::Live(RunEvent::TextDelta {
                stream,
                offset,
                text,
                last,
                abandoned,
            }) => self.live(stream, offset, text, last, abandoned, LiveKind::Reply),
            EngineEvent::Live(RunEvent::ReasoningDelta {
                stream,
                offset,
                text,
                last,
                abandoned,
            }) => self.live(stream, offset, text, last, abandoned, LiveKind::Reasoning),
            EngineEvent::Live(RunEvent::Step(event)) => {
                // Work after the words: they were working text.
                self.flush_words();
                self.works();
                let env = step(&self.run, &self.conversation, event);
                self.push(env);
            }
            EngineEvent::Live(RunEvent::Usage(report)) => {
                self.works();
                let env = usage(&self.run, &self.conversation, report);
                self.push(env);
            }
            EngineEvent::Behind { .. } => {
                // Pieces were lost: no stream open now is known whole.
                if let Some(reply) = self.reply.as_mut() {
                    reply.lost = true;
                }
                for reasoning in &mut self.reasoning {
                    reasoning.lost = true;
                }
            }
            EngineEvent::Snapshot(info) => {
                if !info.state.is_terminal() {
                    self.state(&info);
                }
            }
            EngineEvent::Ended(info) => self.state(&info),
            // Artifacts, progress, the resource report and an answered approval say nothing the port
            // carries for a local agent yet. Nor does a piece of a drawing (`RunEvent::SurfaceDelta`): with
            // no artifact to take its place, it would appear and then be taken away.
            _ => {}
        }
    }
}

/// Maps the run's events to envelopes until the run ends or waits, or the first error. A run this
/// send started opens with its `submitted` status, which names the task.
pub(crate) fn follow(
    inner: std::sync::Arc<Inner>,
    events: RunEvents,
    run: String,
    conversation: String,
    started: bool,
    guard: Option<Box<dyn Send>>,
) -> AgentStream {
    let mut queue = VecDeque::new();
    if started {
        queue.push_back(Ok(submitted(&run, &conversation)));
    }
    let mut state = Follow {
        inner,
        events,
        run,
        conversation,
        queue,
        ended: false,
        reply: None,
        words: None,
        seen_reply: false,
        reasoning: Vec::new(),
        working: false,
        asked: None,
        approval_asked: None,
        _guard: guard,
    };
    if started {
        // The engine took the message and its worker steps the run: it works, as an A2A agent says
        // `working` after the task. The store says `submitted` until the run's first commit, and the
        // orchestrator opens the agent's invocation on this status, before the model writes.
        state.works();
    }
    futures::stream::unfold(state, |mut st| async move {
        loop {
            if let Some(item) = st.queue.pop_front() {
                return Some((item, st));
            }
            if st.ended {
                return None;
            }
            match st.events.next().await {
                Some(Ok(event)) => st.event(event).await,
                Some(Err(error)) => {
                    let error = engine_error(error, &st.run);
                    st.fail(error);
                }
                None => st.fail(AgentError::protocol(
                    "the engine's run stream closed before the run ended",
                )),
            }
        }
    })
    .boxed()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use adam_engine::adam_model::Usage;
    use adam_engine::adam_runtime::UsageEvent;
    use orch_core::{AgentUpdate, UsageUpdate};

    use super::{Collected, usage};

    /// What the engine measured of the call's tool list reaches the call report, which carries it to the thread's log.
    #[test]
    fn the_size_of_the_calls_tool_list_reaches_the_report() {
        let event = UsageEvent::new(
            "c1",
            "m",
            Usage::new(10, 2).with_tools_size(Some((12_113, 3_029))),
        );
        let envelope = usage("run", "conversation", event);
        let Some(AgentUpdate::Usage(UsageUpdate::Call(call))) = envelope.update else {
            panic!("a call report");
        };
        assert_eq!(
            (call.tools_bytes, call.tools_tokens),
            (Some(12_113), Some(3_029))
        );
        let event = UsageEvent::new("c2", "m", Usage::new(10, 2));
        let Some(AgentUpdate::Usage(UsageUpdate::Call(call))) =
            usage("run", "conversation", event).update
        else {
            panic!("a call report");
        };
        assert_eq!((call.tools_bytes, call.tools_tokens), (None, None));
    }

    #[test]
    fn pieces_build_the_text_an_overlap_is_trimmed_and_a_gap_is_lost() {
        let mut text = Collected::new("s");
        text.add(0, "Hello");
        text.add(3, "lo, wor");
        text.add(10, "ld");
        assert_eq!(text.text, "Hello, world");
        assert!(!text.lost);
        text.add(20, "!");
        assert!(text.lost);
    }

    #[test]
    fn an_overlap_that_splits_a_character_is_lost_not_garbled() {
        let mut text = Collected::new("s");
        text.add(0, "é");
        text.add(1, "éa");
        assert!(text.lost);
        assert_eq!(text.text, "é");
    }
}
