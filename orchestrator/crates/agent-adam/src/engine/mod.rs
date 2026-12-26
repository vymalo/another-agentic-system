//! [`EngineAgentClient`]: the [`AgentClient`] port over an [`adam_engine::Engine`] the application
//! builds (ADR 0076 decision 5).
//!
//! | Port | Engine |
//! |---|---|
//! | `read_card` | the card the application describes: its models, the input it takes; `steer/v1`, `text-stream/v1`, `steps/v1`, `questions/v1`, `approvals/v1`, `usage/v1` |
//! | `send_stream` | `send` into the conversation (the engine decides: a new run, a continuation, or the answer to a waiting run), then `events` of the run |
//! | `send_stream` of the answer to a question set (`questions/v1`) | `answer_questions_with_files` of the run the task names, typed (no A2A part), then `events` of the run |
//! | `send_stream` of the answer to a held tool call (`approvals/v1`) | `approve` of the run the task names, by the call's id (typed, never words), then `events` of the run; a retried answer (`NotAwaitingApproval`, or a run that ended) is delivered already |
//! | `send_stream` with `steer` | `steer` of the running task, answered with its `working` status |
//! | `resubscribe` | `get`, then `events` of a run that has not ended |
//! | `get_task`, `cancel` | `get`, `cancel`, as a snapshot |
//! | `find_task_by_message` | none: a message sent again under its id reaches the run it started (the engine's rule) |
//!
//! A run is a task, its conversation the task's context. The envelopes are keyed as
//! `orch-a2a-mapping` keys an A2A agent's (see `map`).

mod map;
mod tools;

use std::sync::Arc;

use adam_engine::adam_core::RunId;
use adam_engine::adam_error::{Classify as _, ErrorClass};
use adam_engine::adam_model::{ModelProfile, ModelProfiles, PromptStatement};
use adam_engine::{ConversationId, Decision, Delivered, Engine, EngineError, Say, SayPart};
use orch_core::{
    CommandsListing, EffortOffer, KnownExtension, Listing, LocaleListing, ModelChoice, ModelId,
    ModelPickOffer, PickListings, QUESTIONS_ANSWER_MEDIA_TYPE, QuestionAnswers, ReasoningEffort,
    ThreadId, TierListing, history_preamble,
};
use orch_ports::{
    AgentCardInfo, AgentClient, AgentEndpoint, AgentError, AgentStream, AgentTransport,
    PersonStamp, SendContent, SendRequest, TaskHandle, TaskSnapshot, parts_refusal,
};

pub use tools::{HostToolCall, HostToolOutcome, HostToolSpec, HostTools, host_tools};

/// Signs the prompt of each message the adapter sends (the person's envelope, ADR 0087 on a device):
/// the engine sends it with every model call of the run. Fail closed: a message that cannot be
/// signed is refused with the error this returns, never sent without one.
pub trait PromptSigner: Send + Sync + 'static {
    /// The statement of `req`, whose text the agent receives as `text` (a fork's preamble included).
    /// The message's data parts and file ids are `req.data` and `req.files`.
    ///
    /// # Errors
    /// The port's error the send fails with: [`AgentError::Rejected`] for a message that cannot be
    /// signed, [`AgentError::Unavailable`] while a key renews.
    fn statement(&self, req: &SendRequest, text: &str) -> Result<PromptStatement, AgentError>;
}

/// Told which runs are followed, and for which thread: what the application needs to answer a host
/// tool's call, which names its root run only ([`HostToolCall::run`]).
pub trait RunFollower: Send + Sync + 'static {
    /// A stream begins to follow `run`. `thread` is the thread the dispatcher named on the message
    /// that started or continued it; `None` when the stream re-attaches to a run (a restart). The
    /// guard it returns is dropped when that stream ends, however it ends.
    fn follow(&self, run: &str, thread: Option<&ThreadId>) -> Option<Box<dyn Send>>;
}

/// A file the message names, as the engine takes it: by id, never read.
fn file_part(file: &orch_ports::SendFile) -> SayPart {
    SayPart::File {
        file_id: file.file_id.to_string(),
        media_type: file.media_type.clone(),
        name: file.filename.clone(),
        size: file.size,
    }
}

/// What the client holds: the engine and the card the application described.
pub(crate) struct Inner {
    engine: Engine,
    name: String,
    description: Option<String>,
    models: Option<ModelPickOffer>,
    /// The levels of the agent's own model (`reasoning/v1`), when a model the card lists takes one.
    efforts: Option<EffortOffer>,
    input_modes: Vec<String>,
    signer: Option<Arc<dyn PromptSigner>>,
    runs: Option<Arc<dyn RunFollower>>,
}

impl Inner {
    /// The extensions the card lists: the same set answers `read_card` and the check of a message's
    /// parts, so the card and what the client takes never differ.
    fn extensions(&self) -> std::collections::BTreeSet<KnownExtension> {
        let mut extensions = std::collections::BTreeSet::from([
            KnownExtension::Steer,
            KnownExtension::TextStream,
            KnownExtension::Steps,
            KnownExtension::Questions,
            KnownExtension::Approvals,
            KnownExtension::Usage,
        ]);
        if !self.input_modes.is_empty() {
            extensions.insert(KnownExtension::FileRefs);
        }
        extensions
    }

    /// The run `run` names; an id that is no run's names the nil run, which the engine does not
    /// have.
    fn run_id(&self, run: &str) -> RunId {
        RunId(uuid::Uuid::parse_str(run).unwrap_or_default())
    }

    fn follow(&self, run: &str, thread: Option<&ThreadId>) -> Option<Box<dyn Send>> {
        self.runs.as_ref().and_then(|runs| runs.follow(run, thread))
    }
}

/// The orchestrator's [`AgentClient`] over the application's [`Engine`]: the agent an endpoint
/// `AgentTransport::Local { name }` names, `name` being the one this client was made with.
///
/// Cheap to clone. The engine is the application's: it builds it (its store, adam's SQLite store on
/// the device; its model client; its tools with [`host_tools`]; its hooks), starts it, and shuts it
/// down after the orchestrator.
#[derive(Clone)]
pub struct EngineAgentClient {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for EngineAgentClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineAgentClient")
            .field("name", &self.inner.name)
            .field("engine", &self.inner.engine)
            .finish_non_exhaustive()
    }
}

impl EngineAgentClient {
    /// The client of `engine`, which serves the local endpoints named `name`. Its card lists no
    /// model and takes no file until [`with_models`](Self::with_models) and
    /// [`with_input_modes`](Self::with_input_modes) say otherwise.
    pub fn new(engine: Engine, name: impl Into<String>) -> Self {
        Self {
            inner: Arc::new(Inner {
                engine,
                name: name.into(),
                description: None,
                models: None,
                efforts: None,
                input_modes: Vec::new(),
                signer: None,
                runs: None,
            }),
        }
    }

    fn with(self, change: impl FnOnce(&mut Inner)) -> Self {
        let mut inner = Arc::try_unwrap(self.inner).unwrap_or_else(|shared| Inner {
            engine: shared.engine.clone(),
            name: shared.name.clone(),
            description: shared.description.clone(),
            models: shared.models.clone(),
            efforts: shared.efforts.clone(),
            input_modes: shared.input_modes.clone(),
            signer: shared.signer.clone(),
            runs: shared.runs.clone(),
        });
        change(&mut inner);
        Self {
            inner: Arc::new(inner),
        }
    }

    /// The card's description.
    #[must_use]
    pub fn with_description(self, description: impl Into<String>) -> Self {
        let description = description.into();
        self.with(|inner| inner.description = Some(description))
    }

    /// The models a person may pick (`model-pick/v1`, ADR 0086): every alias of `profiles` (the
    /// profiles given to `EngineBuilder::models`) that is a valid alias, with the profile's endpoint
    /// label and the reasoning levels it lists, and `default`, the alias the engine was built with.
    /// A message that picks one is sent with `Say::with_model`; one the engine cannot bind is
    /// refused by it, and the send is `Rejected`. The card offers `reasoning/v1` when a listed model
    /// takes a level: its levels are those of `default`'s profile, and its default that profile's
    /// own level. A message's level goes with `Say::with_reasoning_effort`.
    #[must_use]
    pub fn with_models(self, profiles: &ModelProfiles, default: &str) -> Self {
        let own = profiles.profile(default);
        let default = ModelId::parse(default).ok();
        let mut choices: Vec<ModelChoice> = profiles
            .profiles
            .iter()
            .filter_map(|(alias, profile)| {
                let efforts = levels(profile);
                Some(ModelChoice {
                    id: ModelId::parse(alias).ok()?,
                    label: alias.clone(),
                    endpoint: profile.endpoint.clone(),
                    // the engine refuses a level the profile does not declare: say so on the card, so
                    // the dispatcher refuses it before the message is written
                    no_efforts: efforts.is_empty(),
                    efforts,
                })
            })
            .collect();
        if let Some(default) = &default
            && !choices.iter().any(|choice| &choice.id == default)
        {
            choices.push(ModelChoice {
                id: default.clone(),
                label: default.to_string(),
                endpoint: None,
                efforts: Vec::new(),
                no_efforts: own.is_none_or(|profile| levels(profile).is_empty()),
            });
        }
        let own_levels = own.map(levels).unwrap_or_default();
        let takes_levels =
            !own_levels.is_empty() || choices.iter().any(|choice| !choice.efforts.is_empty());
        let efforts = takes_levels.then(|| EffortOffer {
            default: own
                .and_then(|profile| profile.reasoning_effort)
                .and_then(|level| ReasoningEffort::parse(level.as_str()))
                .filter(|level| own_levels.contains(level)),
            efforts: own_levels.clone(),
        });
        let offer = (!choices.is_empty()).then_some(ModelPickOffer {
            choices,
            default,
            default_model: None,
            default_efforts: own_levels,
        });
        self.with(|inner| {
            inner.models = offer;
            inner.efforts = efforts;
        })
    }

    /// The media types a person may attach (`file-refs/v1`): the engine passes a file on by its id
    /// and never reads it, so these are the types the application's agent can use. Empty (the
    /// default): no file is offered.
    #[must_use]
    pub fn with_input_modes(self, modes: Vec<String>) -> Self {
        self.with(|inner| inner.input_modes = modes)
    }

    /// Signs every message's prompt with `signer` ([`PromptSigner`]).
    #[must_use]
    pub fn with_prompt_signer(self, signer: Arc<dyn PromptSigner>) -> Self {
        self.with(|inner| inner.signer = Some(signer))
    }

    /// Tells `runs` which runs are followed, for which thread ([`RunFollower`]).
    #[must_use]
    pub fn with_run_follower(self, runs: Arc<dyn RunFollower>) -> Self {
        self.with(|inner| inner.runs = Some(runs))
    }

    /// The engine.
    pub fn engine(&self) -> &Engine {
        &self.inner.engine
    }

    /// The endpoint of the agent `id` this client serves, for the application's directory.
    pub fn endpoint(&self, id: orch_core::AgentId) -> AgentEndpoint {
        AgentEndpoint::local(id, self.inner.name.clone())
    }

    /// Checks that `ep` is the agent this client serves.
    fn serves(&self, ep: &AgentEndpoint) -> Result<(), AgentError> {
        match &ep.transport {
            AgentTransport::Local { name } if *name == self.inner.name => Ok(()),
            AgentTransport::Local { name } => Err(AgentError::unreachable(format!(
                "this application does not host the local agent {name:?}"
            ))),
            AgentTransport::A2a { .. } => Err(AgentError::Unsupported(format!(
                "agent {} is a remote A2A agent; the engine's client serves its own agent only",
                ep.id
            ))),
        }
    }

    /// The message the engine is sent for `req`: its text, parts, model and prompt statement.
    fn say(&self, req: &SendRequest) -> Result<Say, AgentError> {
        // A file by link is never dropped (`docs/api/attachments.md`), and the engine takes files by
        // id only: the message is refused, never sent without it.
        if !req.attachments.is_empty() {
            return Err(AgentError::Unsupported(
                "the agent on this device does not take an attachment by link".to_owned(),
            ));
        }
        // A file the card does not take is refused, as the A2A adapter refuses it (`file-refs/v1`):
        // the engine would read a file of a type its agent cannot use as a line of text, and the
        // person's file would go unread without a word. The card is this client's own, so the check
        // is the card's rule on the card this client lists. A data part is not judged here: the
        // engine carries it to the model as JSON whatever the input modes say, and an app that
        // never listed its type has always sent it.
        if let Some(why) = parts_refusal(
            &self.inner.input_modes,
            &self.inner.extensions(),
            req.files.iter().map(|file| file.media_type.as_str()),
            std::iter::empty::<&str>(),
        ) {
            return Err(AgentError::Unsupported(why.to_owned()));
        }
        // The card lists no access tier, no network tier and no release, and none is ever dropped.
        if let Some(tier) = req.tier {
            return Err(AgentError::Unsupported(format!(
                "the agent does not take the access tier '{tier}'"
            )));
        }
        if let Some(tier) = req.network.tier {
            return Err(AgentError::Unsupported(format!(
                "the agent does not take the network tier '{tier}'"
            )));
        }
        if req.release.is_some() {
            return Err(AgentError::Rejected(
                "a local agent does not offer release channels; refusing to run a default release"
                    .to_owned(),
            ));
        }
        let text = match &req.content {
            // The first task of a fork is told the conversation it continues (ADR 0029).
            SendContent::Text(text) => match &req.history {
                Some(history) => format!("{}{text}", history_preamble(history)),
                None => text.clone(),
            },
            SendContent::UiAction { .. } => {
                return Err(AgentError::Rejected(
                    "a local agent does not offer A2UI surfaces, so it takes no UI action"
                        .to_owned(),
                ));
            }
            // answered by `send_stream` before a message is built
            SendContent::Approval { .. } => {
                return Err(AgentError::Rejected(
                    "an answer to a tool approval is no message".to_owned(),
                ));
            }
            SendContent::Resume => {
                return Err(AgentError::Unsupported(
                    "a local agent works in no shared project".to_owned(),
                ));
            }
            SendContent::SessionStart { .. } | SendContent::SessionClose { .. } => {
                return Err(AgentError::Unsupported(
                    "a local agent does not run child sessions (child-sessions/v1)".to_owned(),
                ));
            }
        };
        let mut say = Say::with_id(req.message_id.clone(), text.clone());
        let parts: Vec<SayPart> = req
            .data
            .iter()
            .map(|part| SayPart::Data {
                media_type: part.media_type.clone(),
                value: part.data.clone(),
            })
            .chain(req.files.iter().map(file_part))
            .collect();
        if !parts.is_empty() {
            say = say.with_parts(parts);
        }
        if let Some(pick) = &req.pick {
            // A pick is never dropped (ADR 0086): running the default when another was asked for
            // would be worse than refusing.
            if let Some(effort) = pick.reasoning_effort {
                // The picked model's levels, else the agent's own. The engine checks the level again
                // against the model the conversation is on.
                let levels = match &pick.model {
                    Some(model) => self
                        .inner
                        .models
                        .as_ref()
                        .and_then(|offer| offer.efforts_of(model)),
                    None => self
                        .inner
                        .efforts
                        .as_ref()
                        .map(|own| own.efforts.as_slice()),
                };
                if !levels.is_some_and(|levels| levels.contains(&effort)) {
                    return Err(AgentError::Unsupported(format!(
                        "the agent does not take the reasoning effort '{effort}' for this model"
                    )));
                }
                let level = effort.as_str().parse().map_err(|_| {
                    AgentError::Unsupported(format!(
                        "the engine does not know the reasoning effort '{effort}'"
                    ))
                })?;
                say = say.with_reasoning_effort(level);
            }
            if let Some(model) = &pick.model {
                if !self
                    .inner
                    .models
                    .as_ref()
                    .is_some_and(|offer| offer.offers(model))
                {
                    return Err(AgentError::Unsupported(format!(
                        "the agent does not offer the model '{model}'"
                    )));
                }
                say = say.with_model(model.as_str());
            }
        }
        if let Some(signer) = &self.inner.signer {
            say = say.with_prompt_statement(signer.statement(req, &text)?);
        }
        Ok(say)
    }

    /// A steer into the running task: the engine's `steer`, answered with the run's state.
    async fn steer(&self, req: &SendRequest, say: Say) -> Result<AgentStream, AgentError> {
        let Some(task) = req.task_id.as_deref() else {
            return Err(AgentError::Rejected(
                "a steer names no running task".to_owned(),
            ));
        };
        let info = self
            .inner
            .engine
            .steer(self.inner.run_id(task), say)
            .await
            .map_err(|error| engine_error(error, task))?;
        Ok(Box::pin(futures::stream::iter([Ok(map::status(&info))])))
    }

    /// The answer to a question set the run waits on (`questions/v1`, ADR 0129), given to the engine
    /// as the crate's typed value. The application checked it against the contract before it was
    /// written; the engine checks it again with the same function, and a refusal of its own is the
    /// same code ([`AgentError::AnswerRefused`]). The files the answer names go as file parts, so
    /// that `file_not_in_thread` and `wrong_type` hold here as on the A2A path.
    async fn answer_questions(
        &self,
        req: &SendRequest,
        answers: QuestionAnswers,
    ) -> Result<AgentStream, AgentError> {
        let Some(task) = req.task_id.as_deref() else {
            return Err(AgentError::Rejected(
                "an answer to questions names no waiting task".to_owned(),
            ));
        };
        // Nothing of an answer is dropped: the engine's typed answer has no place for these.
        if req.pick.is_some() {
            return Err(AgentError::Unsupported(
                "an answer to questions takes no model or effort pick".to_owned(),
            ));
        }
        let ask_id = answers.ask_id.clone();
        let files: Vec<SayPart> = req.files.iter().map(file_part).collect();
        let info = self
            .inner
            .engine
            .answer_questions_with_files(self.inner.run_id(task), &ask_id, answers, files)
            .await
            .map_err(|error| answer_error(error, task))?;
        let thread = req.thread_tools.as_ref().map(|grant| &grant.thread);
        self.follow(info.run, &info.conversation, false, thread)
            .await
    }

    /// The person's decision on the call the run holds (`approvals/v1`), given to the engine typed:
    /// `approve` by the call's id, never as words the run could read as something else.
    ///
    /// A retried answer is delivered already, not an error: after a crash between the engine's
    /// `approve` and the dispatcher's note, the same row is sent again, and the engine says the run
    /// awaits no such call (`NotAwaitingApproval`) or has ended (`Finished`). The call ran at most
    /// once, in the engine's journaled step; the run is followed as it stands. A run that waits for
    /// **another** call, or on a plain question, is not "delivered": the answer is refused.
    async fn approve(
        &self,
        req: &SendRequest,
        call_id: &str,
        decision: &orch_core::ToolApprovalDecision,
    ) -> Result<AgentStream, AgentError> {
        let Some(task) = req.task_id.as_deref() else {
            return Err(AgentError::Rejected(
                "an answer to a tool approval names no waiting task".to_owned(),
            ));
        };
        // Nothing of an answer is dropped: the engine's typed answer has no place for these.
        if req.pick.is_some() {
            return Err(AgentError::Unsupported(
                "an answer to a tool approval takes no model or effort pick".to_owned(),
            ));
        }
        let decision = match decision {
            orch_core::ToolApprovalDecision::Allow => Decision::Approve,
            orch_core::ToolApprovalDecision::Refuse { reason } => Decision::Refuse(reason.clone()),
        };
        let run = self.inner.run_id(task);
        let info = match self.inner.engine.approve(run, call_id, decision).await {
            Ok(info) => info,
            Err(EngineError::NotAwaitingApproval {
                awaited: None,
                state,
                ..
            }) if state != adam_engine::RunState::Waiting => self
                .inner
                .engine
                .get(run)
                .await
                .map_err(|error| engine_error(error, task))?
                .ok_or_else(|| AgentError::TaskNotFound(task.to_owned()))?,
            Err(EngineError::Finished { .. }) => self
                .inner
                .engine
                .get(run)
                .await
                .map_err(|error| engine_error(error, task))?
                .ok_or_else(|| AgentError::TaskNotFound(task.to_owned()))?,
            Err(error) => return Err(engine_error(error, task)),
        };
        let thread = req.thread_tools.as_ref().map(|grant| &grant.thread);
        self.follow(info.run, &info.conversation, false, thread)
            .await
    }

    async fn follow(
        &self,
        run: RunId,
        conversation: &ConversationId,
        started: bool,
        thread: Option<&ThreadId>,
    ) -> Result<AgentStream, AgentError> {
        let id = run.0.to_string();
        let events = self
            .inner
            .engine
            .events(run)
            .await
            .map_err(|error| engine_error(error, &id))?;
        let guard = self.inner.follow(&id, thread);
        Ok(map::follow(
            Arc::clone(&self.inner),
            events,
            id,
            conversation.as_str().to_owned(),
            started,
            guard,
        ))
    }
}

/// The reasoning levels `profile` lists, as the card lists them: lowest first, each a word of the
/// closed vocabulary (`reasoning/v1`).
fn levels(profile: &ModelProfile) -> Vec<ReasoningEffort> {
    profile
        .reasoning_efforts
        .iter()
        .flatten()
        .filter_map(|level| ReasoningEffort::parse(level.as_str()))
        .collect()
}

/// The engine's refusal as the port's, decided by its class. Only fixed words are passed on: the
/// engine's own text may name what the person should not read in the chat (a model list, a path).
pub(crate) fn engine_error(error: EngineError, run: &str) -> AgentError {
    // An engine that was shut down is the application closing: the message waits for the next start.
    if matches!(error, EngineError::Stopped) {
        return AgentError::unreachable("the agent is not running");
    }
    match error.class() {
        ErrorClass::NotFound => AgentError::TaskNotFound(run.to_owned()),
        ErrorClass::Invalid | ErrorClass::Unsupported => {
            AgentError::Rejected("the agent refused the message".to_owned())
        }
        ErrorClass::Rejected | ErrorClass::Conflict => {
            AgentError::Rejected("the run does not take this now".to_owned())
        }
        ErrorClass::Transient | ErrorClass::RateLimited => {
            AgentError::unreachable("the agent is not available now").with_source(error)
        }
        _ => AgentError::protocol("the agent failed").with_source(error),
    }
}

/// The refusal of an answer to a question set: the contract's code when the engine's checks refused
/// it (the same value, whichever way the agent is reached), else as any engine refusal.
fn answer_error(error: EngineError, run: &str) -> AgentError {
    match error {
        EngineError::Questions(refused) => AgentError::AnswerRefused(refused),
        other => engine_error(other, run),
    }
}

/// The answer to a question set a message carries: its one data part of
/// [`QUESTIONS_ANSWER_MEDIA_TYPE`]. `None` for a message with none. The message carries nothing
/// else as data: a part is never dropped.
fn answer_of(req: &SendRequest) -> Result<Option<QuestionAnswers>, AgentError> {
    let mut found = req
        .data
        .iter()
        .filter(|part| part.media_type == QUESTIONS_ANSWER_MEDIA_TYPE);
    let Some(part) = found.next() else {
        return Ok(None);
    };
    if found.next().is_some() || req.data.len() != 1 {
        return Err(AgentError::Unsupported(
            "an answer to questions is the message's only data part".to_owned(),
        ));
    }
    serde_json::from_value(part.data.clone())
        .map(Some)
        .map_err(|_| AgentError::Rejected("the data part is not an answer to questions".to_owned()))
}

/// A cancel's refusal: a run that has ended is not cancelable.
fn cancel_error(error: EngineError, run: &str) -> AgentError {
    match error.class() {
        ErrorClass::Rejected if !matches!(error, EngineError::Stopped) => {
            AgentError::NotCancelable(format!("run {run} has ended"))
        }
        _ => engine_error(error, run),
    }
}

/// A send's refusal: what is missing is the conversation, not a task.
fn send_error(error: EngineError, conversation: Option<&str>) -> AgentError {
    match (error.class(), conversation) {
        (ErrorClass::NotFound, Some(conversation)) => AgentError::Rejected(format!(
            "the agent's store no longer holds conversation {conversation}"
        )),
        _ => engine_error(error, ""),
    }
}

fn snapshot(info: &adam_engine::RunInfo) -> TaskSnapshot {
    let envelope = map::status(info);
    TaskSnapshot {
        task_id: envelope.task_id.clone(),
        context_id: envelope.context_id.clone(),
        state: envelope
            .task_state
            .unwrap_or(orch_core::AgentTaskState::Working),
        revision: None,
        envelopes: map::snapshot_envelopes(info),
    }
}

impl AgentClient for EngineAgentClient {
    #[allow(
        clippy::unused_async,
        reason = "the port's method is async; this card is known without asking the engine"
    )]
    async fn read_card(&self, ep: &AgentEndpoint) -> Result<AgentCardInfo, AgentError> {
        self.serves(ep)?;
        let inner = &self.inner;
        let extensions = inner.extensions();
        Ok(AgentCardInfo {
            name: None,
            description: inner.description.clone(),
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            releases: None,
            ui: None,
            extensions,
            input_modes: inner.input_modes.clone(),
            access_tier: TierListing::Absent,
            network_tier: orch_core::NetworkListing::Absent,
            // a shared project is a deployment's: this agent hands no statement on
            takes_pledge: false,
            // a local agent is never sent a locale: the card it would list it on is not read
            locale: LocaleListing::Absent,
            pick: PickListings {
                model: inner
                    .models
                    .clone()
                    .map_or(Listing::Absent, Listing::Offered),
                effort: inner
                    .efforts
                    .clone()
                    .map_or(Listing::Absent, Listing::Offered),
            },
            commands: CommandsListing::Absent,
            child_sessions: None,
            trusted_components: None,
            build: std::collections::BTreeMap::new(),
            schedules_pause: false,
            sandbox: None,
        })
    }

    async fn send_stream(&self, req: SendRequest) -> Result<AgentStream, AgentError> {
        self.serves(&req.endpoint)?;
        if let SendContent::Approval { call_id, decision } = &req.content {
            return self.approve(&req, call_id, decision).await;
        }
        let say = self.say(&req)?;
        if req.steer {
            return self.steer(&req, say).await;
        }
        // The answer to a question set is handed over typed, never as a data part.
        if let Some(answers) = answer_of(&req)? {
            return self.answer_questions(&req, answers).await;
        }
        // Into the conversation: the engine answers a waiting run, and starts or continues one
        // otherwise. The same message again reaches the run it started (`Repeated`).
        let conversation = req.context_id.as_deref().map(ConversationId::new);
        let turn = self
            .inner
            .engine
            .send(conversation.as_ref(), say)
            .await
            .map_err(|error| send_error(error, req.context_id.as_deref()))?;
        let started = matches!(turn.delivered, Delivered::Started | Delivered::Continued);
        let thread = req.thread_tools.as_ref().map(|grant| &grant.thread);
        self.follow(turn.run, &turn.conversation, started, thread)
            .await
    }

    async fn resubscribe(&self, task: &TaskHandle) -> Result<AgentStream, AgentError> {
        self.serves(&task.endpoint)?;
        let run = self.inner.run_id(&task.task_id);
        // The A2A rule: a finished task cannot be re-attached to (the dispatcher polls it).
        match self
            .inner
            .engine
            .get(run)
            .await
            .map_err(|error| engine_error(error, &task.task_id))?
        {
            Some(info) if !info.state.is_terminal() => {
                self.follow(info.run, &info.conversation, false, None).await
            }
            Some(_) | None => Err(AgentError::TaskNotFound(task.task_id.clone())),
        }
    }

    async fn get_task(&self, task: &TaskHandle) -> Result<TaskSnapshot, AgentError> {
        self.serves(&task.endpoint)?;
        let info = self
            .inner
            .engine
            .get(self.inner.run_id(&task.task_id))
            .await
            .map_err(|error| engine_error(error, &task.task_id))?
            .ok_or_else(|| AgentError::TaskNotFound(task.task_id.clone()))?;
        Ok(snapshot(&info))
    }

    async fn cancel(&self, task: &TaskHandle) -> Result<TaskSnapshot, AgentError> {
        self.serves(&task.endpoint)?;
        let info = self
            .inner
            .engine
            .cancel(self.inner.run_id(&task.task_id))
            .await
            .map_err(|error| cancel_error(error, &task.task_id))?;
        Ok(snapshot(&info))
    }

    #[allow(
        clippy::unused_async,
        reason = "the port's method is async; the engine needs no search to be asked"
    )]
    async fn find_task_by_message(
        &self,
        ep: &AgentEndpoint,
        _person: Option<&PersonStamp>,
        _context_id: Option<&str>,
        _message_id: &str,
    ) -> Result<Option<String>, AgentError> {
        self.serves(ep)?;
        // The port allows "not found": the dispatcher sends the message again under its id, and
        // the engine delivers it to the run it started.
        Ok(None)
    }
}
