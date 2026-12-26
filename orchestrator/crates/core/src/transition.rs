//! The pure state machine: `(state, input) -> (next state, commands)`.
//!
//! Every `match` over [`ThreadState`], [`Input`], [`AgentUpdate`] and
//! [`AgentTaskState`] is exhaustive with no wildcard arm, so adding a variant
//! makes the compiler point at every decision that must be revisited (ADR 0004).
//!
//! Rule for `thread_state` events: one is appended only when the thread *enters*
//! `blocked`, `done`, `failed` or `cancelled`. Entering `queued`/`working` is implied
//! by `user_message` / `agent_status` and visible through `Thread.state`; entering
//! `verifying` by the `check_result` events that follow the agent's `completed`.
//!
//! The function takes and returns a [`Snapshot`]: the state and the job ledger. Under a gate
//! with no required source (the default) the job is never touched and every decision is the one
//! made before the gate existed. Under an active gate the agent finishing is not enough: see
//! [`crate::verify`] for the rules and ADR 0018 for the reasoning.

use jiff::SignedDuration;

mod project_turns;
use project_turns::Tried;

use crate::access_tier::AccessTier;
use crate::agent::{AgentTaskState, AgentUpdate, FileRefusal};
use crate::answer::announce;
use crate::approvals::{AnsweredCall, ToolApprovalAnswered, ToolApprovalBy, ToolApprovalDecision};
use crate::ask::{self, AskLimits, AskRefusal, AskRequest, AskResult};
use crate::child_sessions::{self, SessionBy, SessionRefusal, SessionReport, SessionStartOutcome};
use crate::description::{DescribedBy, DescriptionSource, ThreadDescribedData, check_description};
use crate::edge_client::EdgeClient;
use crate::error::{Classify, ErrorClass};
use crate::event::{
    Actor, AgentMessageData, AgentStatus, AgentStatusData, ArtifactData, Delivery, ErrorData,
    EventBody, JobStartedData, Origin, ThreadStateData, UserMessageData,
};
use crate::gate::{
    CheckResult, CheckSource, CheckStatus, CiReport, Hold, Job, MAX_AFTER_STOP_BYTES,
    MAX_SUMMARY_BYTES, OWN_MODEL_NEEDS_MESSAGE, PushedRef, Recognised, Snapshot, Timer, Verdict,
    WatchKey, add_task_message, cap_findings, recognise_artifact, repo_key, truncate_to,
};
use crate::ids::{AgentId, ThreadId, UserId};
use crate::locale::LocaleHint;
use crate::mention::{MAX_MENTIONS, Mention, utf16_len};
use crate::model_relay::RelayCall;
use crate::parts::MessagePart;
use crate::pick::ModelPick;
use crate::prompt_signature::SignedPrompt;
use crate::reasoning::{AgentReasoningData, bound_reasoning};
use crate::run_limit::{RunTerms, StopFacts};
use crate::share::{ShareLevel, ShareNonce, ThreadSharedData, ThreadUnsharedData};
use crate::step::{StepReport, StepSource, record_step};
use crate::suggestions::{ThreadSuggestedData, check_suggestions};
use crate::team::TeamEvent;
use crate::team::WrittenEvent;
use crate::thread::ThreadState;
use crate::thread_tools::Caller;
use crate::title::{ThreadTitledData, TitleSource, TitledBy, check_title, speaks};
use crate::tools::{ToolsData, changes, normalized};
use crate::ui::{UiActionData, UiSurfaceData, check_operation_list};
use crate::ui_catalog::{UiCatalogData, UiDelivery};
use crate::usage::{ModelTokens, UsageUpdate, record_relay_call, record_small_job, record_usage};
use crate::usage_record::UsageKind;
use crate::verify;

/// Everything that can happen to a thread, already translated to protocol-neutral terms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// The user wrote a message (first message, follow-up, answer to a blocked job, or the next
    /// request on a finished thread, which starts the thread's next job: ADR 0020).
    UserMessage {
        /// Author.
        user: UserId,
        /// Text.
        text: String,
        /// The id the surface gave the message (an AG-UI message id), recorded in the log.
        message_id: Option<String>,
        /// The id of the run the surface started or continued with it, recorded in the log.
        run_id: Option<String>,
        /// The surface the message came in through, recorded in the log (ADR 0019).
        origin: Origin,
        /// The UI catalog the person's screen sent with it, when it sent one (ADR 0023): the
        /// caller has checked it ([`UiCatalogData::from_json`]). The thread records a digest it
        /// has not seen, and the agent is sent it when it becomes the current catalog.
        catalog: Option<UiCatalogData>,
        /// The agents the message mentions (ADR 0026, `mentions/v1`), already checked against the
        /// text, the registry and the person's roles by the caller (`orch_app::mentions`); empty
        /// for a message that mentions none. Recorded on the `user_message` as sent, and added
        /// to the job's set of mentioned agents ([`Job::mentioned`]).
        mentions: Vec<Mention>,
        /// The typed parts the person sent beside the text (ADR 0128): data and file references,
        /// already checked by the caller ([`check_parts`](crate::check_parts), and that each file
        /// is in the store). Recorded on the `user_message` as sent and carried by its delegation
        /// or steer. Empty for a message that has none. A message that has some is refused while a
        /// stop is pending ([`TransitionError::PartsWhileStopping`]): the held text carries none.
        parts: Vec<MessagePart>,
        /// The access tier the person picked for this message (ADR 0061, `access-tier/v1`),
        /// already checked by the caller (`orch_app::tier`): its shape, the person's cap and the
        /// live card. Recorded on the `user_message` as sent, and sent with the message to an
        /// agent whose card still honours it; `None` for a message that names none and was given
        /// none (see `tier_cap`).
        tier: Option<AccessTier>,
        /// The cap of the person's role on the agent (`max_tier`, ADR 0061) when `tier` is `None`
        /// **because the agent's card offered no tier when the message was accepted** and a cap
        /// applies; `None` otherwise. Recorded on the `user_message` and carried by everything the
        /// job sends on the message's behalf: the dispatcher reads the live card when it sends,
        /// and sends the highest tier within the cap if the card offers tiers by then.
        tier_cap: Option<AccessTier>,
        /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
        network: crate::NetworkPin,
        /// The interface locale the person's screen named for this message (ADR 0085,
        /// `locale/v1`), already checked by the caller ([`LocaleHint::parse`](crate::LocaleHint::parse)):
        /// a hint, **recorded on the `user_message`** because the log is the state (so a redelivery,
        /// a fork's first message and an edit carry it), carried on the delegation (and on the
        /// steer, or the held text of a Stop & send), and shown by no projection: it is not
        /// conversation content. `None` for a message that names none.
        locale: Option<LocaleHint>,
        /// The model and reasoning effort picked for the message (ADR 0086), checked against the live card before anything is written, and carried as the tier is.
        pick: Option<ModelPick>,
        /// The person's prompt signature for this message (ADR 0087, decision 2): the `COSE_Sign1`
        /// their app sent in the `Prompt-User-Signature` header, with its binding, already checked
        /// at intake and passed on byte for byte. It is **not conversation content**:
        /// it is never written to the log (no event, no frame, no step, no export), and it rides
        /// the delegation's outbox row and then the agent's request. `None` for a message that
        /// carries none.
        signed_prompt: Option<SignedPrompt>,
        /// The client the person's token was issued to (`azp`, ADR 0087), as the intake received it
        /// (`Some("")` is the token-with-no-client sentinel). **Not conversation content**: it is
        /// written in no event, and it rides the delegation's outbox row to the dispatcher, which
        /// names it in the prompt statement it signs. `None` for a credential that names no client
        /// (the proxy header, an MCP static token).
        client: Option<String>,
        /// The credential's token subject (`sub`, ADR 0087, ANR-1429), as the intake received it:
        /// the statement's `sub`, an opaque subject the issuer assigned and **never** the owner key
        /// (the e-mail). **Not conversation content**: it is written in no event, and it rides the
        /// delegation's outbox row to the dispatcher, which names it in the prompt statement it
        /// signs. `None` for a credential that names no token subject (the proxy header, an MCP
        /// static token): no statement is built rather than one naming an e-mail.
        subject: Option<String>,
        /// The client the edge in front of the orchestrator stamped on the request (ADR 0119):
        /// its kind and device, read only from a verified stamp by the edge authenticator, so
        /// `None` for a request that did not come through the edge. The kind is written on the
        /// `user_message` (`clientKind`); the kind and the device go to the job's ledger
        /// ([`Job::edge_client`]), the device nowhere else. When the message **stops a running
        /// job** it is held with its text ([`Job::after_stop_edge_client`]).
        edge: Option<EdgeClient>,
    },
    /// The user sent a message with "Stop & send" (ADR 0036): the same fields as
    /// [`Input::UserMessage`], and a different decision while a job runs. On a thread that is
    /// `queued` or `working` it asks the agent to cancel the running task, keeps the text, and
    /// starts the next job with it once the task has ended ([`Job::after_stop`]); the
    /// `user_message` it logs says `delivery: interrupt`. On any other state nothing is running,
    /// so it is exactly [`Input::UserMessage`] (`delivery` absent).
    StopAndSend {
        /// Author.
        user: UserId,
        /// Text.
        text: String,
        /// The id the surface gave the message, recorded in the log.
        message_id: Option<String>,
        /// The id of the run the surface started or continued with it, recorded in the log.
        run_id: Option<String>,
        /// The surface the message came in through, recorded in the log (ADR 0019).
        origin: Origin,
        /// The UI catalog the person's screen sent with it, as for [`Input::UserMessage`].
        catalog: Option<UiCatalogData>,
        /// The agents the message mentions, as for [`Input::UserMessage`]. When the message
        /// stops a running job they go to **the next job** ([`Job::after_stop_mentions`]).
        mentions: Vec<Mention>,
        /// The access tier of the message, as for [`Input::UserMessage`]. When the message stops a
        /// running job it goes to **the next job** ([`Job::after_stop_tier`]).
        tier: Option<AccessTier>,
        /// The cap that goes with `tier`, as for [`Input::UserMessage`]
        /// ([`Job::after_stop_tier_cap`]).
        tier_cap: Option<AccessTier>,
        /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
        network: crate::NetworkPin,
        /// The interface locale of the message, as for [`Input::UserMessage`]. When the message
        /// stops a running job it goes to **the next job**
        /// ([`Job::after_stop_locale`]).
        locale: Option<LocaleHint>,
        /// The model and reasoning effort picked for the message (ADR 0086), checked against the live card before anything is written, and carried as the tier is.
        pick: Option<ModelPick>,
        /// The person's prompt signature of the message (ADR 0087), as for [`Input::UserMessage`].
        /// When the message **stops a running job** the envelope is held with its text
        /// ([`Job::after_stop_signed_prompt`]) and goes to the next job's delegation, or to the
        /// steer of a stop the agent refuses. A held message and a second one are never joined if
        /// either is signed ([`TransitionError::StopPending`]).
        signed_prompt: Option<SignedPrompt>,
        /// The client the person's token was issued to (`azp`, ADR 0087), as for
        /// [`Input::UserMessage`]. When the message **stops a running job** it is held with its
        /// text ([`Job::after_stop_client`]) and goes to the next job's delegation, or to the
        /// steer of a stop the agent refuses.
        client: Option<String>,
        /// The credential's token subject (`sub`, ADR 0087, ANR-1429), as the intake received it:
        /// the statement's `sub`, an opaque subject the issuer assigned and **never** the owner key
        /// (the e-mail). **Not conversation content**: it is written in no event, and it rides the
        /// delegation's outbox row to the dispatcher, which names it in the prompt statement it
        /// signs. `None` for a credential that names no token subject (the proxy header, an MCP
        /// static token): no statement is built rather than one naming an e-mail.
        subject: Option<String>,
        /// The client the edge in front of the orchestrator stamped on the request (ADR 0119):
        /// its kind and device, read only from a verified stamp by the edge authenticator, so
        /// `None` for a request that did not come through the edge. The kind is written on the
        /// `user_message` (`clientKind`); the kind and the device go to the job's ledger
        /// ([`Job::edge_client`]), the device nowhere else. When the message **stops a running
        /// job** it is held with its text ([`Job::after_stop_edge_client`]).
        edge: Option<EdgeClient>,
    },
    /// The user acted on an A2UI surface (a button with an event action). Like a message, it
    /// answers a blocked thread and is delegated to the agent; unlike one it carries no text.
    /// The caller has checked that the thread has the surface ([`UiActionData::check`] checks
    /// the sizes).
    UiAction {
        /// Who acted.
        user: UserId,
        /// What they did.
        action: UiActionData,
        /// The UI catalog the person's screen sent with it, when it sent one (as for
        /// [`Input::UserMessage`]).
        catalog: Option<UiCatalogData>,
        /// The access tier the action is sent under (ADR 0061), which the application sets from
        /// the job's tier, lowered to what the person's role and the agent's live card allow now.
        /// With `tier_cap`, `None` leaves the job's own ([`Job::tier`], [`Job::tier_cap`]).
        tier: Option<AccessTier>,
        /// The cap of the person's role on the agent when no tier could be decided, as for
        /// [`Input::UserMessage`].
        tier_cap: Option<AccessTier>,
        /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
        network: crate::NetworkPin,
    },
    /// The person decided a tool call the agent holds (`approvals/v1`, ADR 0135): the decision on
    /// the call the job's ledger says waits ([`Job::approval`]), by id. It is not a message and
    /// carries no text the agent could read as one. Valid only while that call waits, **once**:
    /// the second press, a retry and the other device are refused (409) with who answered.
    /// Only a person who may run the thread submits it: the application refuses it for anyone
    /// else, and for a helper session's thread.
    Approval {
        /// Who decided.
        user: UserId,
        /// The call decided ([`ToolApprovalAsked::call_id`](crate::ToolApprovalAsked::call_id)).
        call_id: String,
        /// Allow or refuse.
        decision: ToolApprovalDecision,
        /// The access tier the answer is sent under, as for [`Input::UiAction`]: the application
        /// sets it from the job's tier, lowered to what the person's role and the live card allow.
        tier: Option<AccessTier>,
        /// The cap of the person's role, as for [`Input::UiAction`].
        tier_cap: Option<AccessTier>,
        /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
        network: crate::NetworkPin,
    },
    /// A user message that is in the log already but whose delegation never reached the agent
    /// (its outbox row was claimed after the job ended). The dispatcher builds it so that the
    /// message is not lost (ADR 0020): on a `done` or `failed` thread it starts the next job for
    /// `text` (the `user_message` event is in the log, so none is appended); on a `cancelled` one
    /// it changes nothing, because the person asked to stop; on an open thread it delegates.
    ///
    /// `sent` is the other half of open question 33 (ADR 0036): the message **was** sent, as a new
    /// task the agent created while the thread was ending, so the transition is the same but
    /// writes no `Delegate`: the dispatcher keeps following that task.
    Redeliver {
        /// The message text.
        text: String,
        /// The typed parts the message was written with (ADR 0128), as its `user_message` records
        /// them: the redelivery carries them to the agent, or the message would reach it as bare
        /// words. Already checked when the message was accepted. Empty for a message that has none.
        parts: Vec<MessagePart>,
        /// The message reached the agent already, as a task of its own (the dispatcher saw the
        /// task, and follows it): no delegation is written.
        sent: bool,
        /// The agents the message mentioned, as its `user_message` records them: they join the
        /// job's set ([`Job::mentioned`]) that the redelivery lands in.
        mentions: Vec<Mention>,
        /// The access tier the message was written with, as its `user_message` records it: the
        /// redelivery carries it.
        tier: Option<AccessTier>,
        /// The cap that went with it, as its `user_message` records it.
        tier_cap: Option<AccessTier>,
        /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
        network: crate::NetworkPin,
        /// The interface locale it was written with, as its `user_message` records it (ADR 0085):
        /// the redelivery carries it, because the log is the state and the hint changed the words
        /// the agent is about to be sent.
        locale: Option<LocaleHint>,
        /// The model and reasoning effort picked for the message (ADR 0086), checked against the live card before anything is written, and carried as the tier is.
        pick: Option<ModelPick>,
        /// The person's prompt signature the message was written with (ADR 0087), as the
        /// delegation's outbox row holds it (never the log): the redelivery carries it to the agent.
        signed_prompt: Option<SignedPrompt>,
        /// The client the person's token was issued to (`azp`, ADR 0087), as the delegation's
        /// outbox row holds it (never the log): the redelivery carries it, so that the statement
        /// names the same client.
        client: Option<String>,
        /// The credential's token subject (`sub`, ADR 0087, ANR-1429), as the intake received it:
        /// the statement's `sub`, an opaque subject the issuer assigned and **never** the owner key
        /// (the e-mail). **Not conversation content**: it is written in no event, and it rides the
        /// delegation's outbox row to the dispatcher, which names it in the prompt statement it
        /// signs. `None` for a credential that names no token subject (the proxy header, an MCP
        /// static token): no statement is built rather than one naming an e-mail.
        subject: Option<String>,
    },
    /// The user asked to cancel.
    Cancel {
        /// Who asked.
        user: UserId,
    },
    /// The delegated agent reported something.
    Agent {
        /// Which agent.
        agent: AgentId,
        /// The revision that produced it, when known.
        revision: Option<String>,
        /// What it reported.
        update: AgentUpdate,
    },
    /// A step of the work that does not come from the delegated agent's own report: a tool call
    /// the orchestrator relays for it (ADR 0024), an agent it asked for (ADR 0026). It goes
    /// through the same rules as an agent's step ([`record_step`]: coalesced, bounded, nested
    /// under its parent), by `actor`, and may name an MCP server as its icon. A thread that is
    /// finished takes none ([`TransitionError::InvalidInState`]).
    Step {
        /// Who the step is attributed to (the agent whose call it is, or the orchestrator).
        actor: Actor,
        /// What happened.
        report: StepReport,
    },
    /// The agent announces its answer (the `turn_output` thread tool, ADR 0031): recorded as an
    /// `agent_message` marked `purpose: answer, via: turn_output`, with the id
    /// `out-<token>-<n>` (`n` counts the announcements of that token in the turn). Valid while
    /// the thread is `queued` or `working`, for the current job, under the token that announced
    /// before in this turn, else [`TransitionError::InvalidInState`] ("this turn is over").
    /// From then on the turn's other words are working text ([`AnswerLedger`](crate::AnswerLedger)).
    Answer {
        /// Whose answer it is (the token's agent).
        actor: Actor,
        /// The answer, Markdown ([`check_answer`](crate::check_answer) has checked it).
        text: String,
        /// The job the token was minted for (`claims.job`).
        job: u32,
        /// The `jti` of the token: the A2A message id the call is made under.
        token: String,
    },
    /// A delegation could not be delivered (dead-lettered outbox row).
    DeliveryFailed {
        /// Why.
        reason: String,
        /// Whether trying again (a new message) can help.
        retryable: bool,
    },
    /// A cancel arrived before any delegation reached the agent.
    CancelledBeforeStart,
    /// The agent refused to cancel (or cancelling failed for good).
    CancelRejected {
        /// The agent that was asked.
        agent: AgentId,
        /// Why.
        reason: String,
        /// Whether retrying can help.
        retryable: bool,
    },
    /// A CI provider reported a completed check on some commit (a webhook, already normalised
    /// and matched to this thread by its watch key). The core decides whether it is about the
    /// commit the agent pushed.
    CiReported(CiReport),
    /// The verifier answered the request made for `attempt` in `verification`. The dispatcher builds it
    /// from the verifier's `verdict` artifact, or from its absence (`passed: false`, the
    /// finding "no verdict").
    VerifierReported {
        /// The attempt the verification was requested in.
        attempt: u32,
        /// The verification it was requested in.
        verification: u32,
        /// The verdict.
        verdict: Verdict,
    },
    /// The verifier could not be used for the request made for `attempt` in `verification`: its
    /// agent is gone from the configuration, cannot be reached, refused the request or ended its
    /// task without answering. The thread waits for the user ([`Hold::VerifierFailed`]) and no
    /// attempt is spent: the verifier being down is not the code's fault. The dispatcher builds
    /// it when it gives up on a `verify` row; one for a verification that is over changes
    /// nothing.
    VerifierFailed {
        /// The attempt the verification was requested in.
        attempt: u32,
        /// The verification it was requested in.
        verification: u32,
        /// Why, worded for the people who see the thread (no transport detail, no secret).
        reason: String,
    },
    /// A deadline armed by [`Command::Schedule`] passed.
    TimerFired(Timer),
    /// The user renamed the thread. Valid in every state, finished or not: a title is a label of
    /// the conversation, not a step of a job. The caller has checked `title`
    /// ([`check_title`](crate::check_title)). From then on the thread's title is the person's, and
    /// nothing else replaces it.
    Rename {
        /// Who renamed it.
        user: UserId,
        /// The new title.
        title: String,
    },
    /// A comment on a message was written, resolved, reopened or deleted (`comments`). Valid in every
    /// state, and moves nothing: a comment is a note beside the job, and the rows are the store's. The
    /// log gets one event with ids and counts and no text, so the stream can say it and the text can be
    /// deleted for good.
    CommentChanged {
        /// Who: the thread's owner, or an agent the thread runs.
        actor: Actor,
        /// What changed.
        data: crate::comment::CommentChangedData,
    },
    /// The thread's memory switch is set (ADR 0091): by the person, or by the orchestrator as a thread starts with an
    /// agent the person allowed. Valid in every state, finished or not: the switch belongs to the conversation. A
    /// change is logged as `memory_switched`; the same value changes nothing and logs nothing.
    SetMemory {
        /// Who set it.
        actor: Actor,
        /// Whether the switch is on.
        on: bool,
    },
    /// The thread's agent saved or forgot one of the person's notes (ADR 0091). Valid in every state, and moves
    /// nothing: the note is a row of the person's, and the log gets its id and never its words, so that a note a
    /// person deletes is gone.
    MemoryNoted {
        /// The agent.
        actor: Actor,
        /// Which note, and what happened to it.
        data: crate::memory::MemoryNotedData,
    },
    /// The line of a person in a shared project suggested where their words belong, or the person
    /// decided about a suggestion (ADR 0139). Valid in every state, and moves nothing: the line sends
    /// nothing, and what the person sends is a message to another thread.
    ProjectProposed {
        /// Who: the line's agent, or the person.
        actor: Actor,
        /// The proposal as it is now.
        proposal: crate::project_line::ProjectProposal,
    },
    /// The owner answered the hand-off or the checkpoint that waits for them (ADR 0074 decisions
    /// 10 and 11, amended 2026-12-12 and 2026-12-13). Valid in every state: the answer is the
    /// person's, and the team's own ledger, not the job's, says whether anything waited. The caller
    /// replayed the ledger from the log and took the events from
    /// [`TeamLedger::decide`](crate::TeamLedger::decide) or
    /// [`TeamLedger::decide_checkpoint`](crate::TeamLedger::decide_checkpoint), so each one is
    /// accepted by it: a `handoff_decided` and, when a redirect went over the cap, a `team_capped`,
    /// or a checkpoint's answer. Nothing else moves: routing the hand-off is the dispatcher's, which
    /// reads the log, and an answer to a checkpoint starts no turn.
    TeamDecided {
        /// Who answered: the thread's owner.
        user: UserId,
        /// What the log gains, in order.
        events: Vec<TeamEvent>,
    },
    /// A team member's turn ended and the writer folded it (ADR 0074, amended 2026-12-13). Valid
    /// in every state: the events were taken from
    /// [`TeamLedger::end_turn`](crate::TeamLedger::end_turn), which replayed the log, so each is
    /// accepted by the ledger. When `waits`, a hand-off waits for the person and a thread that is
    /// queued or working blocks (`thread_state{blocked}`). Nothing is routed: a turn is started by
    /// the dispatcher, which reads the log.
    TeamTurnEnded {
        /// What the log gains, in order.
        events: Vec<WrittenEvent>,
        /// Whether a hand-off now waits for the person.
        waits: bool,
    },
    /// A running team member asked for a checkpoint with the `checkpoint` tool (ADR 0074 decision
    /// 11, amended 2026-12-13). Valid in every state: the event was taken from
    /// [`TeamLedger::ask_checkpoint`](crate::TeamLedger::ask_checkpoint), which replayed the log, so
    /// the ledger accepts it. It is the member's own act. The thread does not move: the member's
    /// turn goes on, and the end of that turn blocks the thread (`TeamTurnEnded`).
    TeamCheckpointAsked {
        /// What the log gains: one `team_checkpoint`, by the member's agent.
        events: Vec<WrittenEvent>,
    },
    /// A summary of a range of a thread's events was written for a team's members (`read_thread`
    /// with `include: "summary"`, ADR 0074 amendment). Valid in every state: it is a note of the
    /// log, the orchestrator's own act, and nothing moves. The application checks the range and
    /// the thread before it asks; the text is the model's, cut.
    TeamSummaryWritten {
        /// What the log gains: one `team_summary`.
        summary: crate::team::TeamSummaryData,
    },
    /// A timer of a hand-off fired while the hand-off still waited (ADR 0074, amended 2026-12-13).
    /// Valid in every state. The caller replayed the ledger from the log and took the events from
    /// [`TeamLedger::due`](crate::TeamLedger::due), so a timer that is stale never gets here: the
    /// log decides, and the timer is only the wake-up. The decision is the system's, not a
    /// person's. Nothing else moves: routing is the dispatcher's, which reads the log.
    TeamTimed {
        /// What the log gains: one `handoff_decided`, `auto` or `expired`.
        events: Vec<TeamEvent>,
    },
    /// The dispatcher began the turn of a member that **the person's own message** addressed (the
    /// lead of an unaddressed message): one `turn_started` by the system, and the thread works. A
    /// turn a route started has its `turn_started` already (it was written with the decision), so
    /// this is never written for one. Valid in `queued`, `working` and `blocked`; a thread that
    /// is over takes none, and the message is the next job's.
    TeamTurnBegan {
        /// The member whose turn begins.
        member: crate::team::MemberName,
    },
    /// The team is idle and the floor went back to the person after a `stop`, an expired
    /// hand-off, a hand-off over the cap or a checkpoint's `continue` (ADR 0074): the job is over
    /// and the thread rests as `idle`. When the job pushed work under an active gate, the gate runs
    /// as for a completion (the thread is `verifying`, then ends as the gate decides, and returns to
    /// `idle` when it passes: the owner's decision of 2026-12-18, Q186). Valid in `queued`, `working` and `blocked`; any other state is refused, because the
    /// thread is over already or a gate holds it. The caller has checked that the team's ledger
    /// says nothing runs and nothing waits ([`crate::team::TeamLedger::is_idle`]).
    TeamIdle {
        /// The lead of the team, who the note is attributed to.
        agent: AgentId,
        /// What the thread says of how it came to rest: plain words of the orchestrator.
        detail: Option<String>,
    },
    /// The owner shared the thread, widened or narrowed the share, or made a new link
    /// (ADR 0040). Valid in every state, finished or not: a thread is shared as a conversation,
    /// not as a job. The caller has checked everything this input does not know: that `user`
    /// owns the thread, holds `thread.share`, that `level` is within the deployment's cap, and
    /// that this changes something (the thread's visibility is the row's, not the ledger's, so
    /// the core cannot tell a repeat from a change). `nonce` is the one the link is built on: a
    /// new one for a first share or a new link, the thread's own for a change of level.
    Share {
        /// Who shared it: the owner.
        user: UserId,
        /// Who may read from now on.
        level: ShareLevel,
        /// The capability, drawn by the application through a port.
        nonce: ShareNonce,
    },
    /// The owner took the link down (ADR 0040). Valid in every state. The caller has checked that
    /// `user` owns the thread and that it is shared.
    Unshare {
        /// Who took it down: the owner.
        user: UserId,
    },
    /// The model wrote a title for the thread, asked for by [`Command::RequestTitle`]. The
    /// dispatcher built it from the model's answer ([`clean_title`](crate::clean_title)). It is the
    /// thread's title if the thread still has the first message's words, in any state of the
    /// thread; a title a person wrote (or the model already wrote) is not replaced, and nothing
    /// is logged. The core checks the title again ([`check_title`]).
    Titled {
        /// The request it answers.
        ask: u8,
        /// The title.
        title: String,
    },
    /// The model had no title to give for the request `ask` (the conversation has no topic yet, it
    /// could not be reached, the answer was not usable): nothing changes, and the next reply of
    /// the agent asks again while there are asks left.
    TitleDeclined {
        /// The request it answers.
        ask: u8,
    },
    /// The user wrote, or cleared, the thread's description (ADR 0035). Valid in every state,
    /// finished or not. The caller has checked `description`
    /// ([`check_description`](crate::check_description)); empty is the person clearing it. From
    /// then on the description is the person's, an empty one included, and the model is never
    /// asked again for this thread.
    SetDescription {
        /// Who wrote it.
        user: UserId,
        /// The new description, possibly empty.
        description: String,
    },
    /// The model wrote a description for the thread, asked for by
    /// [`Command::RequestDescription`] at the end of `job`. The dispatcher built it from the
    /// model's answer ([`clean_description`](crate::clean_description)). It is the thread's
    /// description unless a person wrote or cleared it meanwhile, in any state of the thread; the
    /// core checks it again ([`check_description`](crate::check_description)). An answer to an
    /// ask that is not the one in flight is ignored.
    Described {
        /// The job whose end asked.
        job: u32,
        /// The description.
        description: String,
    },
    /// The model had no description to give for the ask of `job` (too few new messages, nothing
    /// to describe yet, it could not be reached, the answer was not usable): nothing changes.
    DescriptionDeclined {
        /// The job whose end asked.
        job: u32,
    },
    /// The model wrote the suggestions offered under the final answer of `job`, asked for by
    /// [`Command::RequestSuggestions`] at the end of `job` (ADR 0035, amended 2026-11-28). The
    /// dispatcher built them from the model's answer ([`clean_suggestions`](crate::clean_suggestions));
    /// the core checks them again ([`check_suggestions`](crate::check_suggestions)). They are
    /// logged as one `thread_suggested`, scoped to the job, and fill the message box; they are
    /// never sent. An answer to an ask that is not the one in flight is ignored.
    Suggested {
        /// The job whose end asked.
        job: u32,
        /// At most [`MAX_SUGGESTIONS`](crate::MAX_SUGGESTIONS) suggestions.
        suggestions: Vec<String>,
    },
    /// The model had no suggestions to give for the ask of `job` (nothing to suggest, it could
    /// not be reached, the answer was not usable): nothing changes and nothing is logged.
    SuggestionsDeclined {
        /// The job whose end asked.
        job: u32,
    },
    /// The user set the MCP servers attached to the thread (ADR 0024): `servers` is the whole set
    /// they want, by id. Valid in every state, finished or not: the set belongs to the
    /// conversation and applies to the next message sent. The caller has checked it
    /// ([`check_servers`](crate::check_servers), and that the deployment lists each server for
    /// the thread's agent; the core knows ids only). The difference with what the thread has is
    /// logged as a `tools_attached` and a `tools_detached`; the same set changes nothing and
    /// logs nothing.
    SetTools {
        /// Who set it.
        user: UserId,
        /// The servers to have attached.
        servers: Vec<String>,
    },
    /// The orchestrator read an agent's live card as it was about to give it work, and says what
    /// the card said (ADR 0053): the build of the agent that works on this thread. Valid in every
    /// state, finished or not; it is a note in the job ledger (`Job.builds`), not an event, so it
    /// writes nothing to the log and changes nothing when the agent's latest entry says the same.
    /// The core bounds the text again and sets the job it was seen in. Only the dispatcher sends
    /// it: a surface must never let a user submit one.
    AgentBuild {
        /// What the card said.
        build: crate::AgentBuild,
    },
    /// The agent the job is running on, or an agent it asked, asks one of the agents the person
    /// mentioned to do part of the work (`ask_agent`, ADR 0026). The application builds it from a
    /// call on the thread's tools endpoint that its token authorised. The core accepts it while the
    /// job runs and refuses it, with a reason ([`AskRefusal`], as
    /// [`TransitionError::AskRefused`]), otherwise; accepted, it logs an `ask_started`, writes the
    /// `ask` outbox row and arms the deadline. See [`crate::ask`] for the rules.
    Ask {
        /// Who is asking: the agent's actor, as for [`Input::Step`].
        actor: Actor,
        /// Which side of the thread asks: the addressed agent, or an ask of this job.
        caller: Caller,
        /// The agent asked: one of [`Job::mentioned`].
        agent: AgentId,
        /// The question, untrusted text from an agent (at most
        /// [`MAX_ASK_TEXT_BYTES`](crate::MAX_ASK_TEXT_BYTES) bytes).
        text: String,
        /// The caller's name for this call: the same call again is the same ask, not a second one.
        call_key: Option<String>,
        /// The step of the asking agent the ask is shown under (its `ask_agent` call), when it
        /// named one.
        parent_step: Option<String>,
        /// What the ask is checked against.
        limits: AskLimits,
    },
    /// The asked agent took the message and has a task: recorded on the ask so that a later ask of
    /// the same agent can continue or refer to it. Writes no event; dropped when the ask has ended
    /// or has a task already.
    AskSent {
        /// The job the ask belongs to: a report about an earlier job's ask is dropped, whatever
        /// number it carries (the ledger is forgotten with the job, and a later job's asks are
        /// numbered again from 1).
        job: u32,
        /// The ask.
        ask: u32,
        /// The asked agent's A2A task.
        task_id: String,
        /// The A2A context the asked agent put the task in, as it assigned it (ADR 0055); `None`
        /// when its answer named none. Recorded once, so the next ask of the same agent in this
        /// job is sent in it.
        context_id: Option<String>,
    },
    /// The asked agent's task ended: the ask ends with this result, once. The dispatcher builds it
    /// from the task's final state, and the core cuts what is too long. An ask that ended already
    /// (its deadline, a cancel) drops it.
    AskFinished {
        /// The job the ask belongs to; a result for another job's ask is dropped.
        job: u32,
        /// The ask.
        ask: u32,
        /// The revision of the asked agent that produced it, when known.
        revision: Option<String>,
        /// What it ended with.
        result: AskResult,
    },
    /// The asked agent could not be had (its agent is not listed any more, cannot be reached,
    /// refused the request; the dispatcher gave up on its `ask` row): the ask ends `failed`, once.
    AskFailed {
        /// The job the ask belongs to; a failure of another job's ask is dropped.
        job: u32,
        /// The ask.
        ask: u32,
        /// Why, worded for the people who see the thread (no transport detail, no secret).
        reason: String,
    },
    /// An asked agent reported the tokens of a model call, or its task's totals, on its ask's own
    /// stream (`usage/v1`, ADR 0056): the dispatcher reads them there, never as
    /// [`Input::Agent`]. Logged as a `model_usage` or a `model_usage_total` attributed to the asked
    /// agent, under the path `["ask-<n>"]`, while the job is not finished; dropped for another job's
    /// ask or one the ledger does not have. It moves no state.
    AskUsage {
        /// The job the ask belongs to; a report about another job's ask is dropped.
        job: u32,
        /// The ask.
        ask: u32,
        /// The revision of the asked agent that produced it, when known.
        revision: Option<String>,
        /// What it reported.
        usage: UsageUpdate,
    },
    /// The tokens a **small job** of the orchestrator spent for the thread's owner (ADR 0065,
    /// amended 2026-12-12): the model call that titled or described the thread. The dispatcher
    /// sums the answers it had for the job, and applies this under the job's own id, once. Valid in
    /// every state, finished or not: tokens spent are spent. Logged as one `model_usage_total` of the
    /// orchestrator, with the `kind` of work and the job's id as its task, so it is a row of its own
    /// in the ledger and a total that replaces itself when the job is counted again. Dropped when
    /// the kind is not a small job, or the id or the counts fail the door. It moves no state, and
    /// is the dispatcher's alone (a person never submits it).
    UtilityUsage {
        /// The kind of work: [`UsageKind::is_small_job`].
        kind: UsageKind,
        /// The job's own id, unique within the thread (`title:<outbox row id>`): the ledger's task.
        task: String,
        /// The tokens the job spent, one entry per provider and model.
        totals: Vec<ModelTokens>,
    },
    /// One model call the orchestrator's own relay forwarded for an agent (`model-relay/v1`, ADR
    /// 0063): logged as one `model_usage`, by what the model server said it cost. Valid in every
    /// state, finished or not: tokens spent are spent, and a call may outlive the state its agent
    /// was in. Dropped when a label or a count fails the door. It moves no state, and is the relay's
    /// alone (a person never submits it).
    RelayUsage(Box<RelayCall>),
    /// The thread's model budget is used up and the relay refused a call: one `error` in the log, so
    /// the person sees why. The relay applies it once per job, under the job's own idempotency key.
    /// Logged only while that job runs. It moves no state: the call failed, not the thread.
    RelayBudgetSpent {
        /// The job whose call was refused.
        job: u32,
    },
    /// The parent's agent told of a session (`child-sessions/v1`, ADR 0072), and the child thread
    /// for it exists (`child`). Valid in every state, finished or not, and never moves the
    /// thread: it writes the session's `child_session_opened`, `child_session_reported` and
    /// `child_session_closed` that the ledger says are owed, each once, however often and in
    /// whatever order the reports come. A thread that already notes [`MAX_CHILD_SESSIONS`] sessions
    /// refuses a new one ([`TransitionError::ChildSessionRefused`]).
    ///
    /// [`MAX_CHILD_SESSIONS`]: crate::MAX_CHILD_SESSIONS
    ChildSession {
        /// Whose words the events are: the parent's agent.
        actor: Actor,
        /// What the agent said, through the adapter's strict read.
        report: SessionReport,
        /// The child thread made for the session.
        child: ThreadId,
    },
    /// A child thread is told what its session looks like now (ADR 0072). Valid in every state;
    /// writes no event. The ledger follows the report, and a round it has not been told to follow
    /// and that has a task is ordered followed, once ([`Command::Observe`]).
    ChildSessionSaid(SessionReport),
    /// The orchestrator began to follow a round of this child thread's session (ADR 0072): the
    /// job becomes the round's. A fresh thread, or one blocked or over, takes it; the same round
    /// again changes nothing; a thread that works refuses
    /// ([`TransitionError::InvalidInState`]) and the dispatcher tries again. A round at or below
    /// the highest started is a replay and changes nothing; a thread that is not the session's
    /// child, or round 0, is refused.
    RoundStarted {
        /// The session this thread is the child of; another session's round is refused.
        session: String,
        /// The round's number, from 1.
        number: u32,
        /// The round's A2A task.
        task_id: String,
        /// Who started it, when the agent said: a round a person started is counted in this
        /// thread's usage, any other is not.
        by: Option<SessionBy>,
    },
    /// A person asks this parent thread to start a session with one of its agent's helpers
    /// (`child-sessions/v1` section 4, ADR 0072). Valid in every state of a parent and never moves
    /// it: it writes `child_session_start_asked` (no text) and orders the start
    /// ([`Command::StartSession`]). The caller has checked the card (the helper is offered), the
    /// text and the tier. The same `request` again changes nothing; a child, a bad request or
    /// description, and a fifth start waiting for its outcome are refused
    /// ([`TransitionError::ChildSessionRefused`]).
    StartSession {
        /// The person.
        user: UserId,
        /// The id of the request: what makes a repeat change nothing and what the outcome names.
        request: String,
        /// The helper, one of the card's.
        agent: String,
        /// What the helper is for, 1 to 80 characters on one line.
        description: String,
        /// What the helper is asked first. Not written to the log.
        text: String,
        /// Whether the session goes idle after a round.
        keep_open: bool,
        /// The access tier of the first round, as for [`Input::UserMessage`].
        tier: Option<AccessTier>,
        /// The cap that goes with `tier`, as for [`Input::UserMessage`].
        tier_cap: Option<AccessTier>,
        /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
        network: crate::NetworkPin,
        /// The person's prompt signature of `text` (ADR 0087), as for [`Input::UserMessage`]: it
        /// goes to [`Command::StartSession`] and is written in no event and held in no ledger.
        signed_prompt: Option<SignedPrompt>,
    },
    /// A start a person asked for ended (ADR 0072, S3): the session opened and its child thread
    /// exists, or it did not. Drops the pending start and writes `child_session_start_ended`; a
    /// request nobody waits for changes nothing.
    SessionStartEnded {
        /// The id of the request.
        request: String,
        /// How it ended.
        outcome: SessionStartOutcome,
    },
    /// A person asks to close the session this child thread is (ADR 0072, S3). Valid in every
    /// state of a child, never moves it. Nothing when the session is closed or a close at least as
    /// strong was asked; else `child_session_close_asked` and [`Command::CloseSession`]. A thread
    /// that is no child is refused ([`TransitionError::NotAChild`]).
    CloseSession {
        /// The person.
        user: UserId,
        /// The close cancels the working round first.
        cancel: bool,
    },
    /// The agent refused the close a person asked for (ADR 0072, S3): the ask is cleared, so the
    /// person may ask again, and the agent's words are logged as an `error` in the child. Nothing
    /// when no close was asked; a thread that is no child is refused
    /// ([`TransitionError::NotAChild`]).
    SessionCloseFailed {
        /// What the agent said (untrusted; cut to the log's bound).
        reason: String,
    },
    /// The answer to a message this child thread sent names round `number` of its session (ADR
    /// 0072, S3): the round is followed, never observed again. Moves no state. A thread that is
    /// no child is refused ([`TransitionError::NotAChild`]).
    RoundSent {
        /// The session the thread is the child of; another session's answer changes nothing.
        session: String,
        /// The round's number, from 1.
        number: u32,
        /// The round's A2A task.
        task_id: String,
    },
    /// A schedule the **agent** keeps fired and its task ended (`schedules/v1`, `source: "agent"`):
    /// the log records the person's prompt (origin [`Origin::Schedule`]) and the agent's answer,
    /// and **starts no job**: the agent ran it already. Moves no state of an existing thread; a
    /// thread this makes (through [`start_thread`]) is `done`, so the person's next message is the
    /// next job. A machine input: the application applies it, a user cannot submit it.
    ScheduleFired {
        /// The schedule's owner.
        user: UserId,
        /// The prompt the schedule was made with.
        prompt: String,
        /// What the agent's task answered; empty when it ended without words.
        answer: String,
        /// The agent's task, the id of the message that holds the answer.
        task_id: String,
        /// The agent that ran it, for the actor of the answer.
        agent: AgentId,
    },
    /// `input`, a message of the person, accepted under the terms their limits give it
    /// (`docs/api/limits.md`): the run it starts may be deferred to the turn of a window, and the job is
    /// held to the token allowance the person has. Decided as `input` is; the terms are added to the job and
    /// to the log in the same commit. A deployment with no `limits` section never sends one.
    WithTerms {
        /// What the person's limits make of the run.
        terms: RunTerms,
        /// The message.
        input: Box<Input>,
    },
    /// `input`, a message that nothing may send to the agent: it is written with `reason`, and not delegated.
    Unattended {
        /// What the thread says.
        reason: String,
        /// The message.
        input: Box<Input>,
    },
    /// `input`, what a person of a shared project does in one of its chats (ADR 0139). The agent answers one person's
    /// question at a time: a message of somebody else waits ([`Delivery::Wait`]), and only the person who asked
    /// answers what the agent asks. Decided as `input` is in a thread that is no project's.
    FromPerson {
        /// Who, in the project.
        person: crate::ProjectPersonId,
        /// Now, from the caller's clock: a message that waits says how long.
        at: jiff::Timestamp,
        /// The project is paused: a message waits, whoever sent it.
        held: bool,
        /// They own or manage the project: they may stop anybody's run.
        manages: bool,
        /// What they do.
        input: Box<Input>,
    },
    /// It may be the turn of a message that waits in a project's chat: what waited too long and what people sent who are
    /// gone is dropped, and the first that is left starts, when the agent is free. Nothing when none waits.
    NextWaiting {
        /// The people who are not in the project any more.
        gone: Vec<crate::ProjectPersonId>,
        /// Now, from the caller's clock.
        now: jiff::Timestamp,
        /// The project is paused, or words of the last asker are still on their way: nothing starts.
        held: bool,
    },
    /// The run that a limit of the project stopped may go on now ([`ProjectChat::stopped`](crate::ProjectChat)): the agent
    /// is asked to try again. Nothing when no run stands still.
    GoOn {
        /// Now, from the caller's clock.
        now: jiff::Timestamp,
        /// Something changed (a pledge, an owner): the waits between tries start over.
        anew: bool,
    },
    /// The agent could not be asked to go on ([`Command::Resume`]): the run stands still as before.
    NotTried,
    /// The words of `person` were taken out of the log of a project's chat, because their account is erased. The caller has
    /// seen that nothing of theirs runs.
    WordsErased {
        /// Who, in the project.
        person: crate::ProjectPersonId,
        /// The chat's title is their words too, so it goes.
        title: bool,
    },
    /// A running job reached the person's token allowance, read at a safe point (between two model calls)
    /// by the dispatcher. The job is stopped as the person's Stop stops it: the reason is logged, and the
    /// task is asked to cancel. One for a job that is not running, or stopped already, changes nothing.
    LimitStopped(StopFacts),
}

impl Input {
    /// A short static name, for errors and logs.
    pub fn name(&self) -> &'static str {
        match self {
            Input::UserMessage { .. } => "user message",
            Input::StopAndSend { .. } => "stop and send",
            Input::UiAction { .. } => "ui action",
            Input::Approval { .. } => "approval",
            Input::Redeliver { .. } => "redelivery",
            Input::Cancel { .. } => "cancel",
            Input::Agent { .. } => "agent update",
            Input::Step { .. } => "step",
            Input::Answer { .. } => "answer",
            Input::DeliveryFailed { .. } => "delivery failure",
            Input::CancelledBeforeStart => "cancelled before start",
            Input::CancelRejected { .. } => "cancel rejection",
            Input::CiReported(_) => "ci report",
            Input::VerifierReported { .. } => "verifier report",
            Input::VerifierFailed { .. } => "verifier failure",
            Input::TimerFired(_) => "timer",
            Input::WithTerms { .. } => "message with limit terms",
            Input::Unattended { .. } => "unattended message",
            Input::LimitStopped(_) => "limit stop",
            Input::FromPerson { .. } => "input of a project's person",
            Input::NextWaiting { .. } => "next waiting message",
            Input::GoOn { .. } | Input::NotTried => "going on",
            Input::WordsErased { .. } => "erased words",
            Input::Rename { .. } => "rename",
            Input::CommentChanged { .. } => "comment",
            Input::SetMemory { .. } => "memory switch",
            Input::MemoryNoted { .. } => "memory note",
            Input::ProjectProposed { .. } => "project proposal",
            Input::TeamDecided { .. } => "team decision",
            Input::TeamTurnEnded { .. } => "team turn",
            Input::TeamCheckpointAsked { .. } => "team checkpoint",
            Input::TeamSummaryWritten { .. } => "team summary",
            Input::TeamTimed { .. } => "team timer",
            Input::TeamTurnBegan { .. } => "team turn began",
            Input::TeamIdle { .. } => "team idle",
            Input::Share { .. } => "share",
            Input::Unshare { .. } => "unshare",
            Input::Titled { .. } => "title",
            Input::TitleDeclined { .. } => "title declined",
            Input::SetDescription { .. } => "set description",
            Input::Described { .. } => "description",
            Input::DescriptionDeclined { .. } => "description declined",
            Input::Suggested { .. } => "suggestions",
            Input::SuggestionsDeclined { .. } => "suggestions declined",
            Input::SetTools { .. } => "set tools",
            Input::AgentBuild { .. } => "agent build",
            Input::Ask { .. } => "ask",
            Input::AskSent { .. } => "ask sent",
            Input::AskFinished { .. } => "ask result",
            Input::AskFailed { .. } => "ask failure",
            Input::AskUsage { .. } => "ask usage",
            Input::UtilityUsage { .. } => "utility usage",
            Input::RelayUsage(_) => "relay usage",
            Input::RelayBudgetSpent { .. } => "relay budget spent",
            Input::ChildSession { .. } => "child session",
            Input::ChildSessionSaid(_) => "child session said",
            Input::RoundStarted { .. } => "round started",
            Input::StartSession { .. } => "start session",
            Input::SessionStartEnded { .. } => "session start ended",
            Input::CloseSession { .. } => "close session",
            Input::SessionCloseFailed { .. } => "session close failed",
            Input::RoundSent { .. } => "round sent",
            Input::ScheduleFired { .. } => "schedule fired",
        }
    }
}

/// An event to append; the application stamps `at`, the store assigns `seq`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventDraft {
    /// Who produced it.
    pub actor: Actor,
    /// The payload.
    pub body: EventBody,
}

/// What the application must do as a consequence of a transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Append an event to the thread's log.
    Append(EventDraft),
    /// Run this member's turn, which the log says was routed (ADR 0074, amended 2026-12-13): an
    /// outbox row in the commit of the `turn_started` or `fan_in` that routed it, so the two are
    /// had together or not at all. The row names the member and nothing else: what the member is
    /// told is read from the log when the turn runs.
    StartTeamTurn {
        /// The member whose turn starts.
        member: crate::team::MemberName,
    },
    /// Delegate this text to the target agent (outbox kind `delegate`).
    Delegate {
        /// The user's text.
        text: String,
        /// What to tell the agent of the person's UI catalog, if the thread has one (ADR 0023).
        catalog: Option<UiDelivery>,
        /// The agents `text` mentions, with their offsets in **this** text (ADR 0026). The
        /// dispatcher resolves each one's name and card URL when it sends, and tells the agent
        /// only when its live card lists `mentions/v1`. Empty for a rework, which is the core's
        /// own words and not the person's.
        mentions: Vec<Mention>,
        /// The typed parts of the message (ADR 0128), as the `user_message` records them. Empty
        /// for a rework, which is the core's own words and not the person's, and for a held
        /// Stop & send message.
        parts: Vec<MessagePart>,
        /// The access tier of the message (ADR 0061): the dispatcher reads the card again when it
        /// sends and sends the message under it only if the card still honours it, else the job
        /// fails. A rework carries the tier of the job ([`Job::tier`]): it continues the person's
        /// work, and the agent must not do it at its own default.
        tier: Option<AccessTier>,
        /// The cap of the person's role (ADR 0061) when `tier` is `None` because the card offered
        /// no tier when the message was accepted. The dispatcher reads the card again when it
        /// sends: an agent that offers tiers by then is sent the highest tier within the cap (the
        /// job fails when it has none, or when its card lists the extension badly); one that
        /// still offers none gets the plain message. A rework carries the job's
        /// ([`Job::tier_cap`]).
        tier_cap: Option<AccessTier>,
        /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
        network: crate::NetworkPin,
        /// The interface locale the person's screen named for the message (ADR 0085, `locale/v1`):
        /// the dispatcher puts it on the request and the adapter sends it to an agent whose live
        /// card lists the extension. `None` for a rework, which is the core's own words, and for a
        /// redelivery, whose message has nothing of the hint in the log.
        locale: Option<LocaleHint>,
        /// The model and reasoning effort picked for the message (ADR 0086), checked against the live card before anything is written, and carried as the tier is.
        pick: Option<ModelPick>,
        /// The person's prompt signature for the message (ADR 0087, decision 2), as the person's
        /// app sent it: the application puts it on the delegation's outbox row (never in the log),
        /// and the dispatcher puts it on the agent's request byte for byte, so that the verifier
        /// behind the model gateway can check it. `None` for a message that carries none and for a
        /// rework, which is the core's own words.
        signed_prompt: Option<SignedPrompt>,
        /// The client the person's token was issued to (`azp`, ADR 0087), as for the person's
        /// prompt signature: the application writes it on the delegation's outbox row (never in the
        /// log), and the dispatcher names it in the statement it signs. `None` for a message that
        /// names none and for a rework.
        client: Option<String>,
        /// The credential's token subject (`sub`, ADR 0087, ANR-1429), as for the person's prompt
        /// signature: the application writes it on the delegation's outbox row (never in the log),
        /// and the dispatcher names it as the statement's `sub` — **never** the owner key. `None`
        /// for a message whose credential names no token subject, and for a rework.
        subject: Option<String>,
    },
    /// Send this text to the agent's **running task** (ADR 0036): a message written while a job
    /// runs, with no stop on its way. The application writes a `steer` outbox row, and the
    /// dispatcher sends it into the task when the agent's live card lists `steer/v1`, else it
    /// becomes the delegation it always was, which reaches the agent after its turn.
    Steer {
        /// The user's text.
        text: String,
        /// What to tell the agent of the person's UI catalog, if the thread has one (ADR 0023);
        /// the delegation this stands for carries it.
        catalog: Option<UiDelivery>,
        /// The agents `text` mentions, as for [`Command::Delegate`].
        mentions: Vec<Mention>,
        /// The typed parts of the message, as for [`Command::Delegate`]; the delegation this steer
        /// may become keeps them.
        parts: Vec<MessagePart>,
        /// The access tier of the message, as for [`Command::Delegate`]; the delegation this
        /// steer may become keeps it.
        tier: Option<AccessTier>,
        /// The cap that goes with `tier`, as for [`Command::Delegate`].
        tier_cap: Option<AccessTier>,
        /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
        network: crate::NetworkPin,
        /// The interface locale of the message, as for [`Command::Delegate`]; the delegation this
        /// steer may become keeps it.
        locale: Option<LocaleHint>,
        /// The model and reasoning effort picked for the message (ADR 0086), checked against the live card before anything is written, and carried as the tier is.
        pick: Option<ModelPick>,
        /// The person's prompt signature, as for [`Command::Delegate`]: a steer carries it into the
        /// running task, and the delegation it becomes keeps it.
        signed_prompt: Option<SignedPrompt>,
        /// The client the person's token was issued to (`azp`), as for [`Command::Delegate`]: a
        /// steer carries it into the running task's statement, and the delegation it becomes keeps
        /// it.
        client: Option<String>,
        /// The credential's token subject (`sub`, ADR 0087, ANR-1429), as for the person's prompt
        /// signature: the application writes it on the delegation's outbox row (never in the log),
        /// and the dispatcher names it as the statement's `sub` — **never** the owner key. `None`
        /// for a message whose credential names no token subject, and for a rework.
        subject: Option<String>,
    },
    /// Follow a round of the thread's child session without sending anything (ADR 0072): the
    /// application writes an `observe` row, and the dispatcher answers with
    /// [`Input::RoundStarted`] and then follows the task `task_id` to its end.
    Observe {
        /// The session's id.
        session: String,
        /// The round's number.
        round: u32,
        /// The round's A2A task.
        task_id: String,
        /// Who started the round, when the report said: the dispatcher passes it to
        /// [`Input::RoundStarted`].
        by: Option<SessionBy>,
    },
    /// Start a session a person asked for (ADR 0072, S3): the application writes a `steer` row (the
    /// lane beside the delegation in flight, so a start never waits behind a working parent), and
    /// the dispatcher sends the text to the parent's context with the helper named and answers
    /// with [`Input::SessionStartEnded`].
    StartSession {
        /// The id of the person's request.
        request: String,
        /// The helper.
        agent: String,
        /// What the helper is for.
        description: String,
        /// What the helper is asked first.
        text: String,
        /// Whether the session goes idle after a round.
        keep_open: bool,
        /// The access tier of the first round, as for [`Command::Delegate`].
        tier: Option<AccessTier>,
        /// The cap that goes with `tier`, as for [`Command::Delegate`].
        tier_cap: Option<AccessTier>,
        /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
        network: crate::NetworkPin,
        /// The person's prompt signature of `text`, as for [`Command::Delegate`]: the bytes
        /// received, for round 1's request.
        signed_prompt: Option<SignedPrompt>,
    },
    /// Close the session this child thread is (ADR 0072, S3): the application writes a `steer`
    /// row, so a close with `cancel` reaches a working round now.
    CloseSession {
        /// Cancel the working round first.
        cancel: bool,
    },
    /// Finish the thread's **unsent** `delegate` and `steer` rows of the jobs
    /// up to `job` as `skipped`, in the commit that starts the next job (ADR 0036): the message
    /// that stopped `job` supersedes them. Without it a delegation of the abandoned job that had
    /// not been sent would be claimed before the next job's and Stop & send would stop nothing.
    /// The messages stay in the log; the rows written by the same commit are not touched.
    DropQueued {
        /// The abandoned job: the one the stop was for.
        job: u32,
    },
    /// Delegate a user's action on an A2UI surface to the target agent (outbox kind `delegate`).
    DelegateAction {
        /// The action.
        action: UiActionData,
        /// What to tell the agent of the person's UI catalog, if the thread has one (ADR 0023).
        catalog: Option<UiDelivery>,
        /// The access tier the action is sent under (ADR 0061): [`Job::tier`], the tier the
        /// person's last message of the job was sent under. The dispatcher reads the card again
        /// when it sends and sends nothing the card no longer honours.
        tier: Option<AccessTier>,
        /// The cap that goes with `tier` ([`Job::tier_cap`]), as for [`Command::Delegate`].
        tier_cap: Option<AccessTier>,
        /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
        network: crate::NetworkPin,
    },
    /// Hand the person's decision on a held tool call to the agent (outbox kind `delegate`,
    /// `approvals/v1`): it names the call and carries no text.
    DelegateApproval {
        /// The call decided.
        call_id: String,
        /// Allow or refuse.
        decision: ToolApprovalDecision,
        /// The access tier the answer is sent under, as for [`Command::DelegateAction`].
        tier: Option<AccessTier>,
        /// The cap that goes with `tier`.
        tier_cap: Option<AccessTier>,
        /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
        network: crate::NetworkPin,
    },
    /// Ask the agent to go on with the task that a limit of the project stopped (outbox kind `delegate`). It says nothing.
    Resume,
    /// Ask the agent to cancel the running task (outbox kind `cancel`). `job` is the number of
    /// the job the person asked to stop: a row claimed after that job ended and the next began
    /// is finished without touching the agent (ADR 0020).
    RequestCancel {
        /// The job to cancel.
        job: u32,
    },
    /// Route inbound CI reports for this key to the thread (a row of the `watches` table,
    /// ADR 0016). Idempotent.
    ///
    /// The application does not execute it yet: the inbox arrives with slice 5 of the MVP plan.
    Watch {
        /// `ci:<repo-key>@<sha>`.
        key: WatchKey,
    },
    /// Feed `timer` back as [`Input::TimerFired`] once `after` has passed (an inbox row with
    /// `source = 'timer'`, ADR 0016).
    ///
    /// The application does not execute it yet: timers arrive with slice 5 of the MVP plan.
    Schedule {
        /// How long from now.
        after: SignedDuration,
        /// What to feed back.
        timer: Timer,
    },
    /// Feed `timer` back as [`Input::TimerFired`] shortly before `at`, a time another system gave:
    /// the application knows the clock and leaves room for its own answer to arrive first.
    ScheduleBefore {
        /// The time to be ahead of.
        at: jiff::Timestamp,
        /// What to feed back.
        timer: Timer,
    },
    /// Store this as the thread's title (`threads.title`), in the commit of the `thread_titled`
    /// event that says so.
    SetTitle(String),
    /// Store this as the thread's share (`threads.visibility`, `threads.share_nonce` and
    /// `threads.shared_at`), in the commit of the `thread_shared` event that says so (ADR 0040).
    SetSharing {
        /// Who may read.
        level: ShareLevel,
        /// The capability the link is built on. Only the row holds it: the event has its digest.
        nonce: ShareNonce,
    },
    /// Make the thread private again and forget its nonce, in the commit of the
    /// `thread_unshared` event that says so (ADR 0040).
    ClearSharing,
    /// Ask the model for a title of the thread (outbox kind `title`); `ask` is the number of the
    /// request, from 1 ([`MAX_TITLE_ASKS`](crate::MAX_TITLE_ASKS) at most per thread). The
    /// dispatcher answers with exactly one [`Input::Titled`] or [`Input::TitleDeclined`] for it.
    /// An application with no model to ask drops it.
    RequestTitle {
        /// Which request.
        ask: u8,
    },
    /// Store this as the thread's description (`threads.description`; empty clears it), in the
    /// commit of the `thread_described` event that says so.
    SetDescription(String),
    /// Ask the model for a description of the thread (outbox kind `description`), because
    /// `job` has just ended or paused for the person: at most once per job. The dispatcher
    /// answers with exactly one [`Input::Described`] or [`Input::DescriptionDeclined`] for it.
    /// An application with no description task drops it.
    RequestDescription {
        /// The job whose end asks.
        job: u32,
    },
    /// Ask the model for the next things the person could say (outbox kind `suggestions`), because
    /// `job` has just ended or paused for the person: at most once per job. The dispatcher answers
    /// with exactly one [`Input::Suggested`] or [`Input::SuggestionsDeclined`] for it. An
    /// application with no suggestions task drops it.
    RequestSuggestions {
        /// The job whose end asks.
        job: u32,
    },
    /// Send `text` to `agent`, asked by the job's agent (outbox kind `ask`, ADR 0026). The
    /// dispatcher answers with exactly one [`Input::AskFinished`] or [`Input::AskFailed`] for
    /// `ask`, unless the ask ends before: the deadline, the person's stop, or the end of the task
    /// that asked end it in the core (`ask_finished`), and the dispatcher that holds the row
    /// finds that it is no longer wanted and cancels the asked agent's task (as a `verify` row
    /// does).
    Ask {
        /// The job the ask belongs to: a row of a job that is over is dropped.
        job: u32,
        /// The ask's number in the job.
        ask: u32,
        /// The agent asked.
        agent: AgentId,
        /// How deep in a chain of asks (1 for the addressed agent's ask): the asked agent's grant
        /// to the thread's tools says it.
        depth: u8,
        /// What it is asked (untrusted).
        text: String,
        /// The task to continue: the last ask of this agent in the job ended waiting for an
        /// answer in words ([`AskOutcome::is_continuable`](crate::AskOutcome::is_continuable)), so
        /// this ask answers it (ADR 0021). Never the task of a form, which is the person's to
        /// answer ([`Ask::form`](crate::Ask::form)): the agent is not asked again. `None` for a
        /// new task.
        continue_task: Option<String>,
        /// For a new task, the earlier tasks of this agent in this job it refers to, oldest
        /// first, at most [`MAX_ASK_REFERENCES`](crate::MAX_ASK_REFERENCES).
        reference_task_ids: Vec<String>,
        /// The A2A context the agent assigned to its earlier asks of this job (ADR 0055), which
        /// this one goes on in; `None` for the agent's first ask in the job, which names no context
        /// and lets the agent start one.
        context: Option<String>,
        /// The cap of the person's role on the asked agent (ADR 0061, `max_tier`), pinned on the
        /// mention that made it askable ([`Job::mentioned_caps`]); `None` when no role of theirs
        /// caps it. The dispatcher sends the ask under the highest tier the agent's live card
        /// offers within the lower of its default and the cap, and fails the ask when it has none
        /// (or lists the extension badly); a card that offers no tier gets the plain message.
        tier_cap: Option<AccessTier>,
    },
    /// Ask `verifier` to review `pushed` (outbox kind `verify`, ADR 0018). The dispatcher
    /// answers with exactly one [`Input::VerifierReported`] for this `attempt` and
    /// `verification`, or with [`Input::VerifierFailed`] when it cannot get an answer.
    RequestVerification {
        /// The attempt it belongs to.
        attempt: u32,
        /// The verification it belongs to.
        verification: u32,
        /// The agent that reviews.
        verifier: AgentId,
        /// What to review.
        pushed: PushedRef,
        /// The prompt, written by the core.
        text: String,
    },
}

/// An input that is not valid in the current state.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TransitionError {
    /// An action on a finished job: its surface belongs to a request that ended, and a person who
    /// wants something else writes a message (which starts the next job, ADR 0020).
    #[error("thread is finished ({state:?})")]
    Finished {
        /// The terminal state.
        state: ThreadState,
    },
    /// A late or replayed input for a state that cannot take it.
    #[error("{input} is not valid in state {state:?}")]
    InvalidInState {
        /// Current state.
        state: ThreadState,
        /// The input's name.
        input: &'static str,
    },
    /// The text a job being stopped would start the next one with is too long (ADR 0036): the
    /// messages sent after Stop & send, joined, may hold at most [`MAX_AFTER_STOP_BYTES`] bytes.
    /// Nothing was written; the person sends less, or waits for the stop to land.
    #[error(
        "the messages sent while the job is stopping may hold at most {max} bytes of text together"
    )]
    TextTooLong {
        /// The most bytes of text held.
        max: usize,
    },
    /// A message while a Stop & send already holds one, when the held message or the new one
    /// carries a prompt signature (ADR 0087, ADR 0036): the two would be joined into one text that
    /// neither signature covers. Nothing was written; the person sends it again once the held
    /// message is no longer waiting.
    #[error(
        "a message is already waiting for the job to stop, and a signed message is never joined to another; send this one again once the held message is no longer waiting"
    )]
    StopPending,
    /// A message with parts while the job is being stopped (ADR 0036, ADR 0128): the text held for
    /// the next job is the words of the messages joined, and has nowhere to hold a part. Nothing
    /// was written; the person sends it again once the job has stopped.
    #[error(
        "a message with files or data cannot be sent while the job is stopping; send it again once it has stopped"
    )]
    PartsWhileStopping,
    /// An ask (`ask_agent`, ADR 0026) was refused: the reason is worded for the agent that asked,
    /// which is told it as the tool's error. Nothing was written.
    #[error("ask refused: {0}")]
    AskRefused(AskRefusal),
    /// A report about a child session (`child-sessions/v1`, ADR 0072) was refused. Nothing was
    /// written; the session stays a step of the parent's task.
    #[error("child session refused: {0}")]
    ChildSessionRefused(SessionRefusal),
    /// The session this thread is closed and takes nothing more (ADR 0072, S3). Nothing was written.
    #[error("this helper session is closed and takes no more messages")]
    SessionClosed,
    /// Stop & send on a session that closes when its round ends: stopping the round is its end
    /// (ADR 0072, S3). Nothing was written.
    #[error("a session that closes when done closes when its round is stopped")]
    SessionClosesOnStop,
    /// A message to a helper session mentions an agent: a helper cannot ask other agents (ADR 0072,
    /// S3). Nothing was written.
    #[error("a helper session cannot ask other agents")]
    ChildMentions,
    /// A session was asked of a thread that is no child session's. Nothing was written.
    #[error("this thread is not a helper session")]
    NotAChild,
    /// An answer to a tool call that does not wait for one (`approvals/v1`, ADR 0135). When the
    /// call was answered already, `answered_by` says by whom (the loser of two presses hears it);
    /// the call runs at most once. Nothing was written.
    #[error("{}", approval_not_open(.call_id, .answered_by))]
    ApprovalNotOpen {
        /// The call the answer named.
        call_id: String,
        /// Who answered this call, when the job's ledger knows.
        answered_by: Option<ToolApprovalBy>,
    },
    /// Only the person who asked answers what the agent asks, and only they or a manager stop the run, in a chat of a
    /// shared project (ADR 0139). Nothing was written.
    #[error("the agent is working on another person's question")]
    NotTheAsker,
    /// As many messages wait in the chat as may ([`crate::MAX_WAITING_MESSAGES`], [`crate::MAX_WAITING_BYTES`]).
    /// Nothing was written; the person sends it again once one has had its turn.
    #[error("too many messages are waiting in this chat; send this one again later")]
    TooManyWaiting,
    /// The project is paused, so the agent does not go on with what it asked: an approval and a card are answered once the
    /// owner's pledge counts again. Nothing was written.
    #[error("this project is paused; answer again once its owner has signed a pledge")]
    ProjectPaused,
    /// A message, a steer or a Stop & send while the agent holds a tool call for the person's
    /// yes (`approvals/v1`, ADR 0135): the client showed the ask as buttons, so words are never
    /// read as the answer. Nothing was written; the person answers the call (or stops the job).
    #[error(
        "a tool call waits for an answer; answer it, or stop the job, before sending a message"
    )]
    ApprovalPending {
        /// The call that waits.
        call_id: String,
    },
    /// The answer breaks a bound of the contract (the call id, the reason): nothing was written.
    #[error("the answer to the tool call is invalid: {0}")]
    ApprovalInvalid(crate::approvals::ToolApprovalRefused),
    /// An approval for a helper session's thread (ADR 0072): the helper's ask is the helper's, and
    /// the parent cannot answer for it. Nothing was written.
    #[error("a helper session's tool call is not answered from this thread")]
    ApprovalOfHelper,
}

fn approval_not_open(call_id: &str, answered_by: &Option<ToolApprovalBy>) -> String {
    match answered_by {
        Some(ToolApprovalBy::Person) => {
            format!("the tool call {call_id} was answered already, by a person")
        }
        Some(ToolApprovalBy::Mode(mode)) => {
            format!("the tool call {call_id} was answered already, by the permission mode {mode}")
        }
        Some(ToolApprovalBy::Expiry) => {
            format!("the tool call {call_id} was refused already, because nobody answered in time")
        }
        None => format!("no answer is waited for the tool call {call_id}"),
    }
}

impl Classify for TransitionError {
    fn class(&self) -> ErrorClass {
        match self {
            TransitionError::Finished { .. }
            | TransitionError::InvalidInState { .. }
            | TransitionError::StopPending
            | TransitionError::PartsWhileStopping
            | TransitionError::ApprovalNotOpen { .. }
            | TransitionError::NotTheAsker
            | TransitionError::TooManyWaiting
            | TransitionError::ProjectPaused
            | TransitionError::ApprovalPending { .. } => ErrorClass::Rejected,
            TransitionError::TextTooLong { .. }
            | TransitionError::SessionClosesOnStop
            | TransitionError::ChildMentions
            | TransitionError::ApprovalOfHelper
            | TransitionError::ApprovalInvalid(_)
            | TransitionError::NotAChild => ErrorClass::Invalid,
            TransitionError::SessionClosed => ErrorClass::Rejected,
            TransitionError::ChildSessionRefused(why) => match why {
                SessionRefusal::LedgerFull | SessionRefusal::TooManyStarts => ErrorClass::Rejected,
                SessionRefusal::Malformed | SessionRefusal::ChildThread => ErrorClass::Invalid,
            },
            TransitionError::AskRefused(why) => match why {
                AskRefusal::TaskOver
                | AskRefusal::UnknownCaller { .. }
                | AskRefusal::FormPending { .. }
                | AskRefusal::DepthReached { .. }
                | AskRefusal::TooManyInJob { .. }
                | AskRefusal::TooManyRunning { .. } => ErrorClass::Rejected,
                AskRefusal::NotMentioned { .. }
                | AskRefusal::Cycle { .. }
                | AskRefusal::EmptyText
                | AskRefusal::TextTooLong { .. }
                | AskRefusal::CallKeyTooLong { .. }
                | AskRefusal::CallKeyReused => ErrorClass::Invalid,
            },
        }
    }
}

/// The `error` event for an A2UI part that was refused.
fn refused_ui(reason: &str) -> EventBody {
    EventBody::Error(ErrorData {
        message: format!("an A2UI part from the agent was refused: {reason}"),
        retryable: false,
    })
}

/// A file that was not kept: its entry in the log without a file, then the error that says why.
fn refused_file(
    actor: Actor,
    name: &str,
    mime_type: Option<&str>,
    reason: FileRefusal,
) -> Vec<Command> {
    vec![
        append(
            actor.clone(),
            EventBody::Artifact(ArtifactData {
                name: name.to_owned(),
                mime_type: mime_type.map(str::to_owned),
                uri: None,
                text: None,
                file: None,
            }),
        ),
        append(
            actor,
            EventBody::Error(ErrorData {
                message: reason.message().to_owned(),
                retryable: false,
            }),
        ),
    ]
}

pub(crate) fn append(actor: Actor, body: EventBody) -> Command {
    Command::Append(EventDraft { actor, body })
}

pub(crate) fn entered(state: ThreadState) -> Command {
    append(
        Actor::system(),
        EventBody::ThreadState(ThreadStateData { state }),
    )
}

/// A stop wins over the text a Stop & send held: the person wants the job over, not continued.
fn clear_after_stop(job: &mut Job) {
    job.after_stop = None;
    job.after_stop_signed_prompt = None;
    job.after_stop_client = None;
    job.after_stop_subject = None;
    job.after_stop_edge_client = None;
    job.after_stop_mentions.clear();
    job.after_stop_tier = None;
    job.after_stop_tier_cap = None;
    job.after_stop_network = crate::NetworkPin::default();
    job.after_stop_locale = None;
    job.after_stop_pick = None;
}

/// Puts the terms of the person's limits on the job a message started or continued, and in the log. The job
/// is deferred only when the message sends the agent a delegation: a message steered into a running job starts
/// nothing to defer.
fn apply_terms(job: &mut Job, cmds: &mut Vec<Command>, terms: &RunTerms) {
    job.token_cap = terms.token_cap.clone();
    job.sandbox_caps = terms.sandbox;
    job.unproven = terms.unproven.clone();
    if let Some(deferral) = &terms.defer
        && cmds.iter().any(|c| matches!(c, Command::Delegate { .. }))
    {
        job.deferred_until = Some(deferral.until);
        cmds.push(append(
            Actor::system(),
            EventBody::RunLimited(deferral.event()),
        ));
    }
}

fn error_event(message: &str, retryable: bool) -> Command {
    append(
        Actor::system(),
        EventBody::Error(ErrorData {
            message: message.to_owned(),
            retryable,
        }),
    )
}

fn agent_status(actor: Actor, status: AgentStatus, detail: Option<String>) -> Command {
    append(
        actor,
        EventBody::AgentStatus(AgentStatusData {
            network_tier: None,
            status,
            detail,
            tier: None,
        }),
    )
}

fn prefixed(prefix: &str, detail: &Option<String>) -> String {
    match detail {
        Some(d) if !d.is_empty() => format!("{prefix}: {d}"),
        Some(_) | None => prefix.to_owned(),
    }
}

/// The commands that record a catalog the input carried (first in the commit, before the message
/// or the action it came with) and say what the agent is sent of it, as the thread's ledger
/// decides ([`UiCatalogLedger::accept`]). One rule for every branch that delegates.
fn deliver(
    job: &mut Job,
    user: &UserId,
    carried: Option<&UiCatalogData>,
) -> (Option<Command>, Option<UiDelivery>) {
    let accepted = job.catalog.accept(carried);
    let record = carried
        .filter(|_| accepted.record)
        .map(|catalog| append(Actor::user(user), EventBody::UiCatalog(catalog.clone())));
    (record, accepted.delivery)
}

/// What a person sent as a message, borrowed from the input that carried it.
struct Said<'a> {
    user: &'a UserId,
    text: &'a str,
    message_id: &'a Option<String>,
    run_id: &'a Option<String>,
    origin: Origin,
    catalog: &'a Option<UiCatalogData>,
    mentions: &'a [Mention],
    parts: &'a [MessagePart],
    tier: Option<AccessTier>,
    tier_cap: Option<AccessTier>,
    network: crate::NetworkPin,
    locale: Option<LocaleHint>,
    pick: Option<ModelPick>,
    /// The person's prompt signature (ADR 0087): carried to the delegation, never to the event.
    signed_prompt: Option<&'a SignedPrompt>,
    /// The client the person's token was issued to (ADR 0087): carried to the delegation, never to
    /// the event.
    client: Option<&'a String>,
    /// The credential's token subject (ADR 0087, ANR-1429): the statement's `sub`, carried to the
    /// delegation, never to the event.
    subject: Option<&'a String>,
    /// The client the edge stamped on the request: its kind goes to the event, kind and device to
    /// the job's ledger.
    edge: Option<&'a EdgeClient>,
}

/// The `user_message` event for `said`, with how it reached the running job (ADR 0036).
fn user_message_event(said: &Said<'_>, delivery: Option<Delivery>) -> Command {
    append(
        Actor::user(said.user),
        EventBody::UserMessage(UserMessageData {
            text: said.text.to_owned(),
            message_id: said.message_id.clone(),
            run_id: said.run_id.clone(),
            origin: said.origin,
            delivery,
            mentions: said.mentions.to_vec(),
            parts: said
                .parts
                .iter()
                .filter(|p| !matches!(p, MessagePart::Data { media_type, .. } if media_type == crate::QUESTIONS_ANSWER_MEDIA_TYPE))
                .cloned()
                .collect(),
            tier: said.tier,
            tier_cap: said.tier_cap,
            network: said.network,
            locale: said.locale.clone(),
            pick: said.pick.clone(),
            client_kind: said.edge.and_then(|e| e.kind),
            source: None,
            hook: None,
        }),
    )
}

/// The answer a message's parts carry (`questions/v1`): the data part of the answer's media type,
/// read as an answer. `None` when there is none, or it is not an answer's shape.
fn answered_in(parts: &[MessagePart]) -> Option<crate::QuestionsAnsweredData> {
    parts.iter().find_map(|part| match part {
        MessagePart::Data { media_type, data }
            if media_type == crate::QUESTIONS_ANSWER_MEDIA_TYPE =>
        {
            crate::QuestionsAnsweredData::from_data(data)
        }
        _ => None,
    })
}

/// Keeps the pick of a message on the job ([`Job::pick`]): one that names none leaves the last.
fn note_pick(job: &mut Job, pick: Option<&ModelPick>) {
    job.pick = ModelPick::then(job.pick.take(), pick);
}

/// A message that goes to the agent as a delegation (the thread is blocked, being verified or
/// finished, or the message starts a job): the catalog it carried, the message, the delegation.
fn user_message(job: &mut Job, said: &Said<'_>) -> Vec<Command> {
    job.answer.reset();
    // the job's usage is counted under the client of the message it last delegated
    job.edge_client = said.edge.cloned();
    job.tier = said.tier;
    job.tier_cap = said.tier_cap;
    job.network = said.network;
    note_pick(job, said.pick.as_ref());
    job.signed_prompt = said.signed_prompt.cloned();
    let (record, delivery) = deliver(job, said.user, said.catalog.as_ref());
    job.note_mentions(said.mentions);
    let mut cmds: Vec<Command> = record.into_iter().collect();
    cmds.push(user_message_event(said, None));
    cmds.push(Command::Delegate {
        text: said.text.to_owned(),
        catalog: delivery,
        mentions: said.mentions.to_vec(),
        parts: said.parts.to_vec(),
        tier: said.tier,
        tier_cap: said.tier_cap,
        network: said.network,
        locale: said.locale.clone(),
        pick: said.pick.clone(),
        signed_prompt: said.signed_prompt.cloned(),
        client: said.client.cloned(),
        subject: said.subject.cloned(),
    });
    cmds
}

/// A message written while a job runs and no stop is on its way (ADR 0036, row 3): it is the
/// same job and the same attempt, and it is steered to the running task.
fn steered_message(job: &mut Job, said: &Said<'_>) -> Vec<Command> {
    job.answer.reset();
    job.tier = said.tier;
    job.tier_cap = said.tier_cap;
    job.network = said.network;
    note_pick(job, said.pick.as_ref());
    job.signed_prompt = said.signed_prompt.cloned();
    let (record, delivery) = deliver(job, said.user, said.catalog.as_ref());
    // The agents of a message sent while the job runs may be asked for from then on (ADR 0026).
    job.note_mentions(said.mentions);
    let mut cmds: Vec<Command> = record.into_iter().collect();
    cmds.push(user_message_event(said, Some(Delivery::Steer)));
    cmds.push(Command::Steer {
        text: said.text.to_owned(),
        catalog: delivery,
        mentions: said.mentions.to_vec(),
        parts: said.parts.to_vec(),
        tier: said.tier,
        tier_cap: said.tier_cap,
        network: said.network,
        locale: said.locale.clone(),
        pick: said.pick.clone(),
        signed_prompt: said.signed_prompt.cloned(),
        client: said.client.cloned(),
        subject: said.subject.cloned(),
    });
    cmds
}

/// A message that stops the running job (ADR 0036, rows 1 and 2): it is logged `interrupt` and
/// its text is held for the next job, after a blank line from what the stop holds already. The
/// first of them also asks for the cancel. Its prompt signature is held with it (ADR 0087). Nothing
/// is changed when the text held would be over [`MAX_AFTER_STOP_BYTES`], or when a message is held
/// already and it or the new one is signed: a signature covers one message, and the joined text
/// would pass for what was signed.
fn stopping_message(job: &mut Job, said: &Said<'_>) -> Result<Vec<Command>, TransitionError> {
    if job.after_stop.is_some()
        && (job.after_stop_signed_prompt.is_some() || said.signed_prompt.is_some())
    {
        return Err(TransitionError::StopPending);
    }
    // the held text is joined from words only: parts would be written to the log and then lost
    if !said.parts.is_empty() {
        return Err(TransitionError::PartsWhileStopping);
    }
    // Joined behind what is held, the message's mentions stand `in front` code units further on
    // (the held text and the blank line); the ones past the cap are not carried.
    let (held, in_front) = match &job.after_stop {
        Some(held) => (
            format!("{held}\n\n{}", said.text),
            utf16_len(held) + "\n\n".len(),
        ),
        None => (said.text.to_owned(), 0),
    };
    if held.len() > MAX_AFTER_STOP_BYTES {
        return Err(TransitionError::TextTooLong {
            max: MAX_AFTER_STOP_BYTES,
        });
    }
    let first = job.after_stop.is_none();
    job.after_stop = Some(held);
    // the first message's, or none: the check above lets nothing signed be joined
    job.after_stop_signed_prompt = said.signed_prompt.cloned();
    // held with the text and the envelope: the next job's statement names the same client and
    // the same subject
    job.after_stop_client = said.client.cloned();
    job.after_stop_subject = said.subject.cloned();
    // the newest held message's client starts the next job
    job.after_stop_edge_client = said.edge.cloned();
    let room = MAX_MENTIONS.saturating_sub(job.after_stop_mentions.len());
    job.after_stop_mentions
        .extend(said.mentions.iter().take(room).map(|m| m.shifted(in_front)));
    // the newest message that was given a tier, or a cap to keep, sets the next job's; one that
    // was given neither leaves it
    if said.tier.is_some() || said.tier_cap.is_some() {
        job.after_stop_tier = said.tier;
        job.after_stop_tier_cap = said.tier_cap;
    }
    if !said.network.is_empty() {
        job.after_stop_network = said.network;
    }
    // the newest message that named a locale sets the next job's; one that names none leaves it
    if said.locale.is_some() {
        job.after_stop_locale = said.locale.clone();
    }
    // a pick is held as the tier is: the newest message that named one sets the next job's
    if said.pick.is_some() {
        job.after_stop_pick = ModelPick::then(job.after_stop_pick.take(), said.pick.as_ref());
    }
    job.tier = said.tier;
    job.tier_cap = said.tier_cap;
    job.network = said.network;
    note_pick(job, said.pick.as_ref());
    job.signed_prompt = said.signed_prompt.cloned();
    let (record, _) = deliver(job, said.user, said.catalog.as_ref());
    let mut cmds: Vec<Command> = record.into_iter().collect();
    cmds.push(user_message_event(said, Some(Delivery::Interrupt)));
    if first {
        cmds.push(Command::RequestCancel { job: job.number });
    }
    Ok(cmds)
}

/// The next job, started by what the stopped one held ([`Job::after_stop`], ADR 0036): the job
/// the stop was for is replaced (no gate, no verification and no rework for it), its unsent
/// delegations are dropped, and the held text is delegated as the first message of the new job.
/// The thread is `queued` again.
fn start_after_stop(job: &mut Job) -> Vec<Command> {
    let text = job.after_stop.take().unwrap_or_default();
    let signed_prompt = job.after_stop_signed_prompt.take();
    let client = job.after_stop_client.take();
    let subject = job.after_stop_subject.take();
    let edge = job.after_stop_edge_client.take();
    let mentions = std::mem::take(&mut job.after_stop_mentions);
    let tier = job.after_stop_tier.take();
    let tier_cap = job.after_stop_tier_cap.take();
    let network = std::mem::take(&mut job.after_stop_network);
    let locale = job.after_stop_locale.take();
    let pick = job.after_stop_pick.take();
    let abandoned = job.number;
    *job = job.next();
    job.edge_client = edge;
    job.tier = tier;
    job.tier_cap = tier_cap;
    job.network = network;
    note_pick(job, pick.as_ref());
    job.signed_prompt = signed_prompt.clone();
    note_task(job, &text);
    // The next job starts with the mentions of the messages that stopped this one (ADR 0026).
    job.note_mentions(&mentions);
    vec![
        job_started(job),
        Command::DropQueued { job: abandoned },
        Command::Delegate {
            parts: Vec::new(),
            text,
            catalog: job.catalog.redelivery(),
            mentions,
            tier,
            tier_cap,
            network,
            locale,
            pick,
            // the held message's own (ADR 0087): `text` is that message and nothing else
            signed_prompt,
            // and the client its token named, held with it
            client,
            // and the subject its credential named
            subject,
        },
    ]
}

fn job_started(job: &Job) -> Command {
    append(
        Actor::system(),
        EventBody::JobStarted(JobStartedData {
            job: job.number,
            round: None,
        }),
    )
}

/// The delegation of a message that is in the log already: the screen's catalog is the thread's
/// current one, since the message carries none of its own.
#[allow(clippy::too_many_arguments)]
fn redelegate(
    job: &mut Job,
    text: &str,
    parts: &[MessagePart],
    mentions: &[Mention],
    tier: Option<AccessTier>,
    tier_cap: Option<AccessTier>,
    network: crate::NetworkPin,
    locale: Option<LocaleHint>,
    pick: Option<ModelPick>,
    signed_prompt: Option<&SignedPrompt>,
    client: Option<&String>,
    subject: Option<&String>,
) -> Command {
    job.answer.reset();
    job.tier = tier;
    job.tier_cap = tier_cap;
    job.network = network;
    note_pick(job, pick.as_ref());
    job.signed_prompt = signed_prompt.cloned();
    job.note_mentions(mentions);
    Command::Delegate {
        parts: parts.to_vec(),
        text: text.to_owned(),
        catalog: job.catalog.redelivery(),
        mentions: mentions.to_vec(),
        tier,
        tier_cap,
        network,
        locale,
        pick,
        signed_prompt: signed_prompt.cloned(),
        client: client.cloned(),
        subject: subject.cloned(),
    }
}

/// What a redelivered message asks of the application: its delegation, or nothing when it was
/// sent already (the agent has the task, the dispatcher follows it: open question 33).
#[allow(clippy::too_many_arguments)]
fn redelegation(
    job: &mut Job,
    text: &str,
    parts: &[MessagePart],
    sent: bool,
    mentions: &[Mention],
    tier: Option<AccessTier>,
    tier_cap: Option<AccessTier>,
    network: crate::NetworkPin,
    locale: Option<LocaleHint>,
    pick: Option<ModelPick>,
    signed_prompt: Option<&SignedPrompt>,
    client: Option<&String>,
    subject: Option<&String>,
) -> Vec<Command> {
    if sent {
        job.answer.reset();
        // the agents it mentioned are the job's all the same
        job.note_mentions(mentions);
        // so is its tier and the cap that went with it: the message went out under them, and what
        // follows continues it
        job.tier = tier;
        job.tier_cap = tier_cap;
        job.network = network;
        note_pick(job, pick.as_ref());
        job.signed_prompt = signed_prompt.cloned();
        Vec::new()
    } else {
        vec![redelegate(
            job,
            text,
            parts,
            mentions,
            tier,
            tier_cap,
            network,
            locale,
            pick,
            signed_prompt,
            client,
            subject,
        )]
    }
}

fn ui_action(
    job: &mut Job,
    user: &UserId,
    action: &UiActionData,
    catalog: &Option<UiCatalogData>,
    tier: Option<AccessTier>,
    tier_cap: Option<AccessTier>,
    network: crate::NetworkPin,
) -> Vec<Command> {
    job.answer.reset();
    let (record, delivery) = deliver(job, user, catalog.as_ref());
    let mut cmds: Vec<Command> = record.into_iter().collect();
    // the person's action continues the task under the tier of their last message (ADR 0061), as
    // the application lowered it to what the role and the card allow now; what follows (a rework)
    // continues it too. An action the application had nothing to say about (no tier, no cap)
    // leaves the job's own.
    if tier.is_some() || tier_cap.is_some() {
        job.tier = tier;
        job.tier_cap = tier_cap;
    }
    if !network.is_empty() {
        job.network = network;
    }
    cmds.push(append(
        Actor::user(user),
        EventBody::UiAction(UiActionData {
            tier: job.tier,
            tier_cap: job.tier_cap,
            network: job.network,
            ..action.clone()
        }),
    ));
    cmds.push(Command::DelegateAction {
        action: action.clone(),
        catalog: delivery,
        tier: job.tier,
        tier_cap: job.tier_cap,
        network: job.network,
    });
    cmds
}

/// The reason of a refusal nobody gave, as the agent's model reads it.
/// What the log says when the thread's model budget refused a call (`model-relay/v1`).
const RELAY_BUDGET_SPENT: &str = "this thread's model budget is used up";

const NOBODY_ANSWERED: &str = "nobody answered in time";

/// The person's decision on the call the job holds (`approvals/v1`, ADR 0135).
///
/// The ledger is checked first and inside the commit's version check, so two presses, a retry
/// and two devices decide the call once: whoever commits second finds it closed and is told who
/// answered. The answer is valid only on a thread that waits (`blocked`): before the pause is
/// committed the agent does not wait for it yet, and the call would be sent to a task that does not
/// continue.
#[allow(clippy::too_many_arguments)]
fn approval(
    state: ThreadState,
    job: &mut Job,
    user: &UserId,
    call_id: &str,
    decision: &ToolApprovalDecision,
    tier: Option<AccessTier>,
    tier_cap: Option<AccessTier>,
    network: crate::NetworkPin,
) -> Result<(ThreadState, Vec<Command>), TransitionError> {
    // a helper's ask is the helper's: the parent never answers for it
    if job.child.is_some() {
        return Err(TransitionError::ApprovalOfHelper);
    }
    if job.approval.open.as_deref() != Some(call_id) {
        return Err(TransitionError::ApprovalNotOpen {
            call_id: call_id.to_owned(),
            answered_by: job
                .approval
                .answered
                .as_ref()
                .filter(|a| a.call_id == call_id)
                .map(|a| a.by.clone()),
        });
    }
    if state != ThreadState::Blocked {
        return Err(TransitionError::InvalidInState {
            state,
            input: "approval",
        });
    }
    let answered = ToolApprovalAnswered::new(call_id, decision.clone(), ToolApprovalBy::Person)
        .map_err(TransitionError::ApprovalInvalid)?;
    // as for an action: what continues the task is sent under the tier of the job, lowered to what
    // the person's role and the card allow now
    if tier.is_some() || tier_cap.is_some() {
        job.tier = tier;
        job.tier_cap = tier_cap;
    }
    if !network.is_empty() {
        job.network = network;
    }
    Ok((
        ThreadState::Queued,
        settle_call(job, Actor::user(user), answered),
    ))
}

/// The time to answer a held call ran out: it is refused for the person, which the agent does by
/// itself a moment later. Stale, and changes nothing, once the call was answered or the job held
/// another one.
fn approval_expired(
    state: ThreadState,
    job: &mut Job,
    of: u32,
    ask: u32,
) -> (ThreadState, Vec<Command>) {
    let waits = state == ThreadState::Blocked && job.number == of && job.approval.asks == ask;
    let Some(call_id) = job.approval.open.clone().filter(|_| waits) else {
        return (state, vec![]);
    };
    let decision = ToolApprovalDecision::Refuse {
        reason: Some(NOBODY_ANSWERED.to_owned()),
    };
    match ToolApprovalAnswered::new(call_id, decision, ToolApprovalBy::Expiry) {
        Ok(answered) => (
            ThreadState::Queued,
            settle_call(job, Actor::system(), answered),
        ),
        Err(_) => (state, vec![]),
    }
}

/// Closes the held call with its answer: logged, and sent to the agent under the tier of the job.
fn settle_call(job: &mut Job, actor: Actor, answered: ToolApprovalAnswered) -> Vec<Command> {
    job.approval.close();
    job.approval.answered = Some(AnsweredCall {
        call_id: answered.call_id.clone(),
        by: answered.by.clone(),
    });
    job.answer.reset();
    job.hold = None;
    let (call_id, decision) = (answered.call_id.clone(), answered.decision.clone());
    vec![
        append(actor, EventBody::ToolApprovalAnswered(answered)),
        Command::DelegateApproval {
            call_id,
            decision,
            tier: job.tier,
            tier_cap: job.tier_cap,
            network: job.network,
        },
    ]
}

/// Decides the next state, job and commands for `input` in `snapshot`. Pure: no I/O, no clock.
pub fn transition(
    snapshot: &Snapshot,
    input: &Input,
) -> Result<(Snapshot, Vec<Command>), TransitionError> {
    let mut job = snapshot.job.clone();
    let (state, commands) = decide(snapshot.state, &mut job, input)?;
    // A call the agent held is held no more once the person stopped the job, its delivery failed,
    // or its task is over or checked (ADR 0135): nothing is left to answer, and nothing may stay
    // refusing the person's messages.
    if matches!(
        input,
        Input::Cancel { .. } | Input::DeliveryFailed { .. } | Input::CancelledBeforeStart
    ) {
        job.approval.close();
    }
    match state {
        ThreadState::Verifying
        | ThreadState::Idle
        | ThreadState::Done
        | ThreadState::Failed
        | ThreadState::Cancelled => job.approval.close(),
        ThreadState::Queued | ThreadState::Working | ThreadState::Blocked => {}
    }
    // Only a `blocked` run stands still. What stopped it is said right before the status that blocks it.
    let says_why = matches!(
        input,
        Input::Agent {
            update: AgentUpdate::ProjectStopped { .. },
            ..
        }
    );
    if state != ThreadState::Blocked
        && !says_why
        && let Some(chat) = &mut job.project
    {
        chat.stopped = None;
    }
    // A hold explains a `blocked` thread; a thread that is anything else has none.
    match state {
        ThreadState::Blocked => {}
        ThreadState::Queued
        | ThreadState::Working
        | ThreadState::Verifying
        | ThreadState::Idle
        | ThreadState::Done
        | ThreadState::Failed
        | ThreadState::Cancelled => job.hold = None,
    }
    // A reply lasts while the thread works: once it blocks, is verified or finishes, whatever the
    // agent says next is another reply, which may ask the model for a title again.
    match state {
        ThreadState::Queued | ThreadState::Working => {}
        ThreadState::Blocked
        | ThreadState::Verifying
        | ThreadState::Idle
        | ThreadState::Done
        | ThreadState::Failed
        | ThreadState::Cancelled => job.title.reply_over(),
    }
    let mut commands = commands;
    end_asks(snapshot.state, state, &mut job, input, &mut commands);
    ask_for_description(snapshot.state, state, &mut job, &mut commands);
    ask_for_suggestions(snapshot.state, state, &mut job, &mut commands);
    Ok((Snapshot { state, job }, commands))
}

/// No ask runs after the task that asked it has ended (ADR 0026, [`crate::ask`]): the person's
/// stop (a cancel, or a Stop & send that replaces the job) ends the job's asks, and so does the
/// thread leaving the states in which its task runs for `verifying`, `done`, `failed` or
/// `cancelled`. Done once here for every way of getting there, after the decision, so a new way
/// cannot forget it; the `ask_finished` events go in front of the `thread_state` event of the same
/// transition when there is one.
fn end_asks(
    before: ThreadState,
    after: ThreadState,
    job: &mut Job,
    input: &Input,
    cmds: &mut Vec<Command>,
) {
    if job.asks.iter().all(|a| !a.is_running()) {
        return;
    }
    let live = |state: ThreadState| match state {
        ThreadState::Queued | ThreadState::Working | ThreadState::Blocked => true,
        ThreadState::Verifying
        | ThreadState::Idle
        | ThreadState::Done
        | ThreadState::Failed
        | ThreadState::Cancelled => false,
    };
    let stopped_by_person = (matches!(input, Input::Cancel { .. }) && live(before))
        || (job.after_stop.is_some() && live(after));
    let why = if stopped_by_person {
        ask::PERSON_STOPPED
    } else if !live(after) {
        ask::ASKER_ENDED
    } else {
        return;
    };
    let ending = ask::cancel_all(job, why);
    ask::place(cmds, ending);
}

/// A job has just ended (`done`) or paused for the person (`blocked`): the model is asked for a
/// description of the thread, once for the job, unless a person wrote it (ADR 0035). `failed` and
/// `cancelled` never ask, and a state the thread was in already asks nothing: only the transition
/// that gets there does.
fn ask_for_description(
    before: ThreadState,
    after: ThreadState,
    job: &mut Job,
    cmds: &mut Vec<Command>,
) {
    let stops = matches!(after, ThreadState::Done | ThreadState::Blocked);
    if stops && before != after && job.description.may_ask(job.number) {
        job.description.asked(job.number);
        cmds.push(Command::RequestDescription { job: job.number });
    }
}

/// A job has just ended (`done`) or paused for the person (`blocked`): the model is asked for the
/// next things the person could say, once for the job (ADR 0035, amended 2026-11-28). `failed` and
/// `cancelled` never ask, and a state the thread was in already asks nothing: only the transition
/// that gets there does. A **child thread** never asks: its jobs follow the rounds of a helper
/// session, which are not a conversation with the person to suggest the next words of, and each
/// round would bill a call for suggestions nobody reads. Unlike a description, nothing a person
/// wrote makes it final: a later job asks again.
fn ask_for_suggestions(
    before: ThreadState,
    after: ThreadState,
    job: &mut Job,
    cmds: &mut Vec<Command>,
) {
    let stops = matches!(after, ThreadState::Done | ThreadState::Blocked);
    if stops && before != after && job.child.is_none() && job.suggestions.may_ask(job.number) {
        job.suggestions.asked(job.number);
        cmds.push(Command::RequestSuggestions { job: job.number });
    }
}

/// Most bytes of a verifier failure's reason that reach the log.
const MAX_HOLD_REASON_BYTES: usize = 512;

/// Keeps what the person wrote, for the prompts the core writes (the rework and the verifier's):
/// every user message of the job in order, capped (`add_task_message`). Under an active gate
/// only: a job with no gate never has a ledger to keep it in, and never needs one.
fn note_task(job: &mut Job, text: &str) {
    if job.gate.is_active() {
        job.task = add_task_message(job.task.as_deref(), text);
    }
}

/// Keeps what the agent said about its work, for the verifier's prompt: only under a gate that
/// requires the verifier (nothing else reads it), capped, the latest word replacing the earlier.
pub(crate) fn note_summary(job: &mut Job, text: &str) {
    let text = text.trim();
    if job.gate.requires(CheckSource::Verifier) && !text.is_empty() {
        job.summary = Some(truncate_to(text, MAX_SUMMARY_BYTES).to_owned());
    }
}

/// Whether an [`Input::NextWaiting`] could start a message of a project's chat that is in `snapshot`.
pub fn may_start_waiting(snapshot: &Snapshot) -> bool {
    project_turns::may_start(snapshot.state, &snapshot.job)
}

/// The transition of a thread's **first** message, under `gate` (the thread does not exist yet):
/// the thread is `queued` with the first job, and the message is delegated. Nothing is running
/// that it could steer or stop, so it carries no `delivery` (ADR 0036): [`transition`] from a
/// `queued` thread would say `steer`, which is what a message to a job that has begun is.
///
/// Any input but a message is [`transition`] of a new thread.
///
/// # Errors
///
/// As [`transition`].
pub fn start_thread(
    gate: crate::gate::GatePolicy,
    input: &Input,
) -> Result<(Snapshot, Vec<Command>), TransitionError> {
    match input {
        Input::UserMessage {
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
        } => {
            let said = Said {
                user,
                text,
                message_id,
                run_id,
                origin: *origin,
                catalog,
                mentions,
                parts: parts_of(input),
                tier: *tier,
                tier_cap: *tier_cap,
                network: *network,
                locale: locale.clone(),
                pick: pick.clone(),
                signed_prompt: signed_prompt.as_ref(),
                client: client.as_ref(),
                subject: subject.as_ref(),
                edge: edge.as_ref(),
            };
            let mut job = Job::with_gate(gate);
            // the request that created the thread
            job.thread_edge_client = edge.clone();
            note_task(&mut job, text);
            let cmds = user_message(&mut job, &said);
            Ok((
                Snapshot {
                    state: ThreadState::Queued,
                    job,
                },
                cmds,
            ))
        }
        // an imported firing makes a thread that is `done`: nothing runs, and the next message of
        // the person is the next job
        Input::ScheduleFired { .. } => {
            let (_, mut cmds) = transition(&Snapshot::queued(gate.clone()), input)?;
            cmds.push(entered(ThreadState::Done));
            Ok((
                Snapshot {
                    state: ThreadState::Done,
                    job: Job::with_gate(gate),
                },
                cmds,
            ))
        }
        // the first message of the thread, accepted under the terms of the person's limits
        Input::WithTerms {
            terms,
            input: first,
        } => {
            let (mut snapshot, mut cmds) = start_thread(gate, first)?;
            apply_terms(&mut snapshot.job, &mut cmds, terms);
            Ok((snapshot, cmds))
        }
        other => transition(&Snapshot::queued(gate), other),
    }
}

/// The parts of a message, when the input is one with parts: only [`Input::UserMessage`] carries
/// any (a Stop & send holds its text for the next job, which has none to hold).
fn parts_of(input: &Input) -> &[MessagePart] {
    match input {
        Input::UserMessage { parts, .. } => parts,
        _ => &[],
    }
}

/// A message from the person, or one that asks to stop (`stop`: [`Input::StopAndSend`]).
///
/// While a job runs (`queued`, `working`) there are three cases (ADR 0036): a stop is on its way
/// already, so the message is joined to what the next job starts with (row 2); it asks to stop
/// (row 1); or it is steered (row 3). In every other state nothing runs: a stop has nothing to
/// stop (row 4), and the rules of ADR 0020 are unchanged.
fn message(
    state: ThreadState,
    job: &mut Job,
    said: &Said<'_>,
    stop: bool,
) -> Result<(ThreadState, Vec<Command>), TransitionError> {
    match state {
        ThreadState::Queued | ThreadState::Working => {
            if stop || job.after_stop.is_some() {
                Ok((state, stopping_message(job, said)?))
            } else {
                note_task(job, said.text);
                Ok((state, steered_message(job, said)))
            }
        }
        // Blocked, or being verified: the user's message re-delegates. It does not use an
        // attempt: an attempt is used only when the gate fails.
        ThreadState::Blocked | ThreadState::Verifying => {
            note_task(job, said.text);
            // A verification or a gate hold ends in a new task, which runs on this message's pick alone. A thread
            // that waits for an answer continues its task, which keeps what it was not told to change.
            if state == ThreadState::Verifying || job.hold.is_some() {
                job.pick = None;
            }
            job.hold = None;
            let mut cmds = user_message(job, said);
            // The answer to a set the thread waits on (ADR 0129): recorded with the message that
            // carries it, in the same commit, before it. Only a blocked thread has a set to answer.
            if state == ThreadState::Blocked
                && let Some(answered) = answered_in(said.parts)
            {
                cmds.insert(
                    cmds.len().saturating_sub(1).saturating_sub(1),
                    append(
                        Actor::user(said.user),
                        EventBody::QuestionsAnswered(answered),
                    ),
                );
            }
            Ok((ThreadState::Queued, cmds))
        }
        // The thread is a conversation (ADR 0020): the next message is the next job, on the
        // same agent and under the same gate, whatever state the last one ended in. The next
        // job keeps the catalogs the conversation has seen.
        ThreadState::Idle | ThreadState::Done | ThreadState::Failed | ThreadState::Cancelled => {
            *job = job.next();
            note_task(job, said.text);
            let mut cmds = user_message(job, said);
            // the boundary comes right after the message, before its delegation
            cmds.insert(cmds.len().saturating_sub(1), job_started(job));
            Ok((ThreadState::Queued, cmds))
        }
    }
}

/// The pick a message names, under whatever it is wrapped in.
fn pick_of(message: &Input) -> Option<&ModelPick> {
    match message {
        Input::UserMessage { pick, .. } => pick.as_ref(),
        Input::WithTerms { input, .. } => pick_of(input),
        _ => None,
    }
}

/// A message that nothing may send to the agent: it is written, and the thread says why (ADR 0137: a schedule or a
/// GitHub comment carries no signature of the person, so their own key cannot be spent). A job that was running,
/// held or being verified goes on as it was; a message that would have started the next job fails it.
fn unattended(
    state: ThreadState,
    job: &mut Job,
    reason: &str,
    message: &Input,
) -> Result<(ThreadState, Vec<Command>), TransitionError> {
    // Decided here, on the job as the commit finds it. A message that names an own model cannot be sent. Nor can one
    // that names none and would open a task in place of one of a job on an own model: it would run on the agent's.
    let named = pick_of(message).and_then(|pick| pick.model.as_ref());
    let replaces_own = named.is_none()
        && job.on_own_model()
        && (state == ThreadState::Verifying
            || (state == ThreadState::Blocked && job.hold.is_some()));
    if !replaces_own && !named.is_some_and(|m| crate::is_own_model(m.as_str())) {
        return decide(state, job, message);
    }
    let before = job.clone();
    let (_, mut cmds) = decide(state, job, message)?;
    cmds.retain(|c| matches!(c, Command::Append(_)));
    cmds.push(error_event(reason, false));
    match state {
        ThreadState::Idle | ThreadState::Done | ThreadState::Failed | ThreadState::Cancelled => {
            job.pick = None;
            cmds.push(entered(ThreadState::Failed));
            Ok((ThreadState::Failed, cmds))
        }
        ThreadState::Queued
        | ThreadState::Working
        | ThreadState::Blocked
        | ThreadState::Verifying => {
            *job = before;
            Ok((state, cmds))
        }
    }
}

fn decide(
    state: ThreadState,
    job: &mut Job,
    input: &Input,
) -> Result<(ThreadState, Vec<Command>), TransitionError> {
    // A message accepted under the terms of the person's limits is decided as the message is; the terms
    // are added to the job and to the log after.
    if let Input::WithTerms {
        terms,
        input: inner,
    } = input
    {
        let (next, mut cmds) = decide(state, job, inner)?;
        apply_terms(job, &mut cmds, terms);
        return Ok((next, cmds));
    }
    if let Input::Unattended {
        reason,
        input: inner,
    } = input
    {
        return unattended(state, job, reason, inner);
    }
    if let Input::FromPerson {
        person,
        at,
        held,
        manages,
        input: inner,
    } = input
    {
        return project_turns::from_person(state, job, *person, *at, *held, *manages, inner);
    }
    // what a helper session allows its person (ADR 0072, S3)
    if matches!(
        input,
        Input::UserMessage { .. } | Input::StopAndSend { .. } | Input::UiAction { .. }
    ) {
        let mentions = match input {
            Input::UserMessage { mentions, .. } | Input::StopAndSend { mentions, .. } => {
                !mentions.is_empty()
            }
            _ => false,
        };
        child_sessions::admits_message(job, matches!(input, Input::StopAndSend { .. }), mentions)?;
    }
    // Text is never read as an approval once the client showed the ask as one (ADR 0135): while
    // the job holds a call for the person's yes, a message, a steer and a Stop & send are refused.
    // A finished thread has no call to answer (the ledger is closed with it), and its message
    // starts the next job: never refuse that one for a call that cannot be answered.
    if let Some(call_id) = &job.approval.open
        && !state.is_terminal()
        && matches!(input, Input::UserMessage { .. } | Input::StopAndSend { .. })
    {
        return Err(TransitionError::ApprovalPending {
            call_id: call_id.clone(),
        });
    }
    match input {
        Input::UserMessage {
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
        } => {
            let said = Said {
                user,
                text,
                message_id,
                run_id,
                origin: *origin,
                catalog,
                mentions,
                parts: parts_of(input),
                tier: *tier,
                tier_cap: *tier_cap,
                network: *network,
                locale: locale.clone(),
                pick: pick.clone(),
                signed_prompt: signed_prompt.as_ref(),
                client: client.as_ref(),
                subject: subject.as_ref(),
                edge: edge.as_ref(),
            };
            message(state, job, &said, false)
        }
        Input::StopAndSend {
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
        } => {
            let said = Said {
                user,
                text,
                message_id,
                run_id,
                origin: *origin,
                catalog,
                mentions,
                parts: parts_of(input),
                tier: *tier,
                tier_cap: *tier_cap,
                network: *network,
                locale: locale.clone(),
                pick: pick.clone(),
                signed_prompt: signed_prompt.as_ref(),
                client: client.as_ref(),
                subject: subject.as_ref(),
                edge: edge.as_ref(),
            };
            message(state, job, &said, true)
        }
        Input::Redeliver {
            text,
            parts,
            sent,
            mentions,
            tier,
            tier_cap,
            network,
            locale,
            pick,
            signed_prompt,
            client,
            subject,
        } => match state {
            // The thread moved on while the message waited (an earlier redelivery started the next
            // job): the message joins that job, as one written during it would, and is sent
            // after what that job has been told, so it may reach the agent out of the order it
            // was written in (the wrinkle that remains of open question 33).
            ThreadState::Queued | ThreadState::Working => {
                // A job that is being stopped starts the next one with what the person sent
                // with the stop: a message of the job it abandons is superseded, as the rows
                // `DropQueued` finishes are (ADR 0036).
                if job.after_stop.is_some() {
                    return Ok((state, vec![]));
                }
                // sent: the message is in this job's task already, from when it was written
                if !*sent {
                    note_task(job, text);
                }
                Ok((
                    state,
                    redelegation(
                        job,
                        text,
                        parts,
                        *sent,
                        mentions,
                        *tier,
                        *tier_cap,
                        *network,
                        locale.clone(),
                        pick.clone(),
                        signed_prompt.as_ref(),
                        client.as_ref(),
                        subject.as_ref(),
                    ),
                ))
            }
            ThreadState::Blocked | ThreadState::Verifying => {
                if !*sent {
                    note_task(job, text);
                    if state == ThreadState::Verifying || job.hold.is_some() {
                        job.pick = None;
                    }
                }
                job.hold = None;
                Ok((
                    ThreadState::Queued,
                    redelegation(
                        job,
                        text,
                        parts,
                        *sent,
                        mentions,
                        *tier,
                        *tier_cap,
                        *network,
                        locale.clone(),
                        pick.clone(),
                        signed_prompt.as_ref(),
                        client.as_ref(),
                        subject.as_ref(),
                    ),
                ))
            }
            ThreadState::Idle | ThreadState::Done | ThreadState::Failed => {
                *job = job.next();
                note_task(job, text);
                let mut cmds = vec![job_started(job)];
                cmds.extend(redelegation(
                    job,
                    text,
                    parts,
                    *sent,
                    mentions,
                    *tier,
                    *tier_cap,
                    *network,
                    locale.clone(),
                    pick.clone(),
                    signed_prompt.as_ref(),
                    client.as_ref(),
                    subject.as_ref(),
                ));
                Ok((ThreadState::Queued, cmds))
            }
            // The person asked to stop: a message they wrote before that stays undelivered.
            ThreadState::Cancelled => Ok((state, vec![])),
        },
        Input::UiAction {
            user,
            action,
            catalog,
            tier,
            tier_cap,
            network,
        } => match state {
            // An answer to a job that is being stopped is not wanted (ADR 0036): its surface
            // belongs to a job the person has replaced.
            ThreadState::Queued | ThreadState::Working if job.after_stop.is_some() => {
                Err(TransitionError::InvalidInState {
                    state,
                    input: input.name(),
                })
            }
            ThreadState::Queued | ThreadState::Working => Ok((
                state,
                ui_action(job, user, action, catalog, *tier, *tier_cap, *network),
            )),
            // The agent's task is over while its work is verified: the action would open a new one, with no prompt of
            // the person, which only their own message can give (ADR 0137).
            ThreadState::Blocked | ThreadState::Verifying
                if job.on_own_model()
                    && (state == ThreadState::Verifying || job.hold.is_some()) =>
            {
                // logged, and the job is left as it is: its checks may still pass
                Ok((
                    state,
                    vec![
                        append(
                            Actor::user(user),
                            EventBody::UiAction(UiActionData {
                                tier: job.tier,
                                tier_cap: job.tier_cap,
                                network: job.network,
                                ..action.clone()
                            }),
                        ),
                        error_event(OWN_MODEL_NEEDS_MESSAGE, false),
                    ],
                ))
            }
            ThreadState::Blocked | ThreadState::Verifying => {
                job.hold = None;
                Ok((
                    ThreadState::Queued,
                    ui_action(job, user, action, catalog, *tier, *tier_cap, *network),
                ))
            }
            ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Err(TransitionError::Finished { state }),
        },
        Input::Approval {
            user,
            call_id,
            decision,
            tier,
            tier_cap,
            network,
        } => approval(
            state, job, user, call_id, decision, *tier, *tier_cap, *network,
        ),
        // Never reached: handled before the match.
        // taken apart before the match
        Input::WithTerms { .. } | Input::Unattended { .. } | Input::FromPerson { .. } => {
            Ok((state, vec![]))
        }
        Input::NextWaiting { gone, now, held } => {
            Ok(project_turns::next_waiting(state, job, gone, *now, *held))
        }
        Input::NotTried => Ok((state, project_turns::not_tried(state, job))),
        Input::GoOn { now, anew } => Ok((state, project_turns::go_on(state, job, *now, *anew))),
        Input::WordsErased { person, title } => {
            project_turns::words_erased(state, job, *person);
            if !*title {
                return Ok((state, vec![]));
            }
            job.title.cleared();
            Ok((state, vec![Command::SetTitle(String::new())]))
        }
        Input::LimitStopped(facts) => match state {
            // Stopped as the person's Stop stops it: the task is asked to cancel, and the thread ends
            // `cancelled`, which the next message resumes as any stopped thread. The reason is logged first.
            ThreadState::Queued | ThreadState::Working if !job.limit_stopped => {
                job.limit_stopped = true;
                clear_after_stop(job);
                Ok((
                    state,
                    vec![
                        append(Actor::system(), EventBody::RunLimited(facts.event())),
                        Command::RequestCancel { job: job.number },
                    ],
                ))
            }
            ThreadState::Queued
            | ThreadState::Working
            | ThreadState::Blocked
            | ThreadState::Verifying
            | ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Ok((state, vec![])),
        },
        Input::Cancel { .. } => match state {
            ThreadState::Queued | ThreadState::Working | ThreadState::Blocked => {
                // The person pressed Stop while a Stop & send was landing: they want it over,
                // not continued. The text they sent stays in the log and is never sent
                // (ADR 0036, row 9).
                clear_after_stop(job);
                Ok((state, vec![Command::RequestCancel { job: job.number }]))
            }
            // The agent's task is over, so there is nothing to ask it to cancel: the thread is
            // cancelled at once.
            ThreadState::Verifying => Ok((
                ThreadState::Cancelled,
                vec![entered(ThreadState::Cancelled)],
            )),
            ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Ok((state, vec![])),
        },
        Input::Agent {
            agent,
            revision,
            update,
        } => {
            let (next, mut cmds) = agent_input(
                state,
                job,
                Actor::agent(agent, revision.clone()),
                update,
                input,
            )?;
            ask_for_title(job, &mut cmds);
            Ok((next, cmds))
        }
        Input::Step { actor, report } => match state {
            ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Err(TransitionError::InvalidInState {
                state,
                input: input.name(),
            }),
            ThreadState::Queued
            | ThreadState::Working
            | ThreadState::Blocked
            | ThreadState::Verifying => Ok(record_step(
                state,
                job,
                actor.clone(),
                report,
                StepSource::Orchestrator,
            )),
        },
        Input::Answer {
            actor,
            text,
            job: claimed_job,
            token,
        } => {
            let mut cmds = announce(state, job, actor, text, *claimed_job, token)?;
            ask_for_title(job, &mut cmds);
            Ok((state, cmds))
        }
        Input::DeliveryFailed { reason, retryable } => match state {
            // The job a person is replacing ends here (row 5): the error is logged, and the next
            // job starts. The thread is not blocked or failed for it.
            ThreadState::Queued | ThreadState::Working if job.after_stop.is_some() => {
                let mut cmds = vec![error_event(reason, *retryable)];
                cmds.extend(start_after_stop(job));
                Ok((ThreadState::Queued, cmds))
            }
            ThreadState::Queued
            | ThreadState::Working
            | ThreadState::Blocked
            | ThreadState::Verifying => {
                if *retryable {
                    let mut cmds = vec![error_event(reason, true)];
                    match state {
                        ThreadState::Blocked => {}
                        ThreadState::Queued | ThreadState::Working => {
                            cmds.push(entered(ThreadState::Blocked));
                        }
                        // The verifier could not be reached.
                        ThreadState::Verifying => {
                            job.hold = Some(Hold::VerifierFailed);
                            cmds.push(entered(ThreadState::Blocked));
                        }
                        ThreadState::Idle
                        | ThreadState::Done
                        | ThreadState::Failed
                        | ThreadState::Cancelled => {}
                    }
                    Ok((ThreadState::Blocked, cmds))
                } else {
                    Ok((
                        ThreadState::Failed,
                        vec![error_event(reason, false), entered(ThreadState::Failed)],
                    ))
                }
            }
            ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Ok((state, vec![error_event(reason, false)])),
        },
        Input::CancelledBeforeStart => match state {
            // The agent was never sent the delegation of the job being replaced: there is
            // nothing to cancel, and the next job starts (row 8).
            ThreadState::Queued | ThreadState::Working if job.after_stop.is_some() => {
                Ok((ThreadState::Queued, start_after_stop(job)))
            }
            ThreadState::Queued
            | ThreadState::Working
            | ThreadState::Blocked
            | ThreadState::Verifying => Ok((
                ThreadState::Cancelled,
                vec![entered(ThreadState::Cancelled)],
            )),
            ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Ok((state, vec![])),
        },
        Input::CancelRejected {
            agent,
            reason,
            retryable,
        } => match state {
            // The agent cannot be stopped (row 7): the person's text goes to it as a message of
            // the job that goes on. A rejection that may pass is logged, and the stop waits.
            ThreadState::Queued | ThreadState::Working
                if job.after_stop.is_some() && !*retryable =>
            {
                let text = job.after_stop.take().unwrap_or_default();
                let signed_prompt = job.after_stop_signed_prompt.take();
                let client = job.after_stop_client.take();
                let subject = job.after_stop_subject.take();
                // a steer: the job's client stays the one of the message that started it
                job.after_stop_edge_client = None;
                let mentions = std::mem::take(&mut job.after_stop_mentions);
                let tier = job.after_stop_tier.take();
                let tier_cap = job.after_stop_tier_cap.take();
                let network = std::mem::take(&mut job.after_stop_network);
                let locale = job.after_stop_locale.take();
                let pick = job.after_stop_pick.take();
                // the held messages are the job's now, and so is the tier they named
                job.tier = tier;
                job.tier_cap = tier_cap;
                job.network = network;
                note_pick(job, pick.as_ref());
                job.signed_prompt = signed_prompt.clone();
                note_task(job, &text);
                // The stop did not happen: the held messages are those of the job that goes on.
                job.note_mentions(&mentions);
                Ok((
                    state,
                    vec![
                        error_event(
                            &format!(
                                "{agent} could not be stopped; your message was sent to it instead"
                            ),
                            false,
                        ),
                        Command::Steer {
                            parts: Vec::new(),
                            text,
                            catalog: job.catalog.redelivery(),
                            mentions,
                            tier,
                            tier_cap,
                            network,
                            locale,
                            pick,
                            signed_prompt,
                            client,
                            subject,
                        },
                    ],
                ))
            }
            ThreadState::Queued
            | ThreadState::Working
            | ThreadState::Blocked
            | ThreadState::Verifying => Ok((state, vec![error_event(reason, *retryable)])),
            ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Ok((state, vec![])),
        },
        Input::CiReported(report) => Ok(ci_reported(state, job, report)),
        Input::VerifierReported {
            attempt,
            verification,
            verdict,
        } => Ok(verifier_reported(
            state,
            job,
            *attempt,
            *verification,
            verdict,
        )),
        Input::VerifierFailed {
            attempt,
            verification,
            reason,
        } => Ok(verifier_failed(state, job, *attempt, *verification, reason)),
        Input::TimerFired(timer) => Ok(timer_fired(state, job, *timer)),
        Input::Titled { ask, title } => {
            job.title.answered_ask(*ask);
            let usable = check_title(title).ok();
            match usable {
                Some(title) if job.title.source() == TitleSource::FirstMessage => {
                    job.title.written_by(TitledBy::Model);
                    Ok((
                        state,
                        vec![
                            append(
                                Actor::system(),
                                EventBody::ThreadTitled(ThreadTitledData {
                                    title: title.clone(),
                                    source: TitledBy::Model,
                                }),
                            ),
                            Command::SetTitle(title),
                        ],
                    ))
                }
                // a person's rename (or an earlier title) came first, or the title is not usable
                Some(_) | None => Ok((state, vec![])),
            }
        }
        Input::TitleDeclined { ask } => {
            job.title.answered_ask(*ask);
            Ok((state, vec![]))
        }
        Input::SetDescription { user, description } => {
            job.description.written_by(DescribedBy::User);
            Ok((
                state,
                vec![
                    append(
                        Actor::user(user),
                        EventBody::ThreadDescribed(ThreadDescribedData {
                            description: description.clone(),
                            source: DescribedBy::User,
                        }),
                    ),
                    Command::SetDescription(description.clone()),
                ],
            ))
        }
        Input::Described {
            job: asked,
            description,
        } => {
            let current = job.description.answered(*asked);
            match check_description(description) {
                // a person's description (or clearing) came first: it is final
                Ok(text)
                    if current
                        && !text.is_empty()
                        && job.description.source() != DescriptionSource::User =>
                {
                    job.description.written_by(DescribedBy::Model);
                    Ok((
                        state,
                        vec![
                            append(
                                Actor::system(),
                                EventBody::ThreadDescribed(ThreadDescribedData {
                                    description: text.clone(),
                                    source: DescribedBy::Model,
                                }),
                            ),
                            Command::SetDescription(text),
                        ],
                    ))
                }
                Ok(_) | Err(_) => Ok((state, vec![])),
            }
        }
        Input::DescriptionDeclined { job: asked } => {
            job.description.answered(*asked);
            Ok((state, vec![]))
        }
        Input::Suggested {
            job: asked,
            suggestions,
        } => {
            let current = job.suggestions.answered(*asked);
            match check_suggestions(suggestions) {
                Ok(text) if current => Ok((
                    state,
                    vec![append(
                        Actor::system(),
                        EventBody::ThreadSuggested(ThreadSuggestedData {
                            job: *asked,
                            suggestions: text,
                        }),
                    )],
                )),
                // an answer that is stale, repeated, or not a bounded list changes nothing
                Ok(_) | Err(_) => Ok((state, vec![])),
            }
        }
        Input::SuggestionsDeclined { job: asked } => {
            job.suggestions.answered(*asked);
            Ok((state, vec![]))
        }
        Input::AgentBuild { build } => {
            crate::build::note_build(&mut job.builds, build.recorded_in(job.number));
            Ok((state, vec![]))
        }
        Input::SetTools { user, servers } => {
            let wanted = normalized(servers);
            let (attached, detached) = changes(&job.tools, &wanted);
            let mut cmds = Vec::new();
            if !attached.is_empty() {
                cmds.push(append(
                    Actor::user(user),
                    EventBody::ToolsAttached(ToolsData { servers: attached }),
                ));
            }
            if !detached.is_empty() {
                cmds.push(append(
                    Actor::user(user),
                    EventBody::ToolsDetached(ToolsData { servers: detached }),
                ));
            }
            job.tools = wanted;
            Ok((state, cmds))
        }
        Input::Ask {
            actor,
            caller,
            agent,
            text,
            call_key,
            parent_step,
            limits,
        } => {
            let request = AskRequest {
                actor,
                caller: *caller,
                agent,
                text,
                call_key: call_key.as_deref(),
                parent_step: parent_step.as_deref(),
                limits,
            };
            Ok((state, ask::request(state, job, &request)?))
        }
        // A report about an ask of another job is late: the ledger it names is gone.
        Input::AskSent { job: of, .. }
        | Input::AskFinished { job: of, .. }
        | Input::AskFailed { job: of, .. }
            if *of != job.number =>
        {
            Ok((state, vec![]))
        }
        Input::AskSent {
            ask,
            task_id,
            context_id,
            ..
        } => {
            ask::sent(job, *ask, task_id, context_id.as_deref());
            Ok((state, vec![]))
        }
        Input::AskFinished {
            ask,
            revision,
            result,
            ..
        } => {
            // the asked agent's own words: its actor, with the revision that served the task
            let actor = job
                .asks
                .iter()
                .find(|a| a.n == *ask)
                .map_or_else(Actor::system, |a| Actor::agent(&a.agent, revision.clone()));
            Ok((state, ask::finished(job, *ask, actor, result)))
        }
        Input::AskFailed { ask, reason, .. } => Ok((state, ask::failed(job, *ask, reason))),
        Input::UtilityUsage { kind, task, totals } => {
            Ok(record_small_job(state, job, *kind, task, totals))
        }
        Input::RelayUsage(call) => Ok(record_relay_call(state, job, call)),
        Input::RelayBudgetSpent { job: of } => {
            let running = matches!(
                state,
                ThreadState::Queued
                    | ThreadState::Working
                    | ThreadState::Blocked
                    | ThreadState::Verifying
            );
            if *of != job.number || !running {
                return Ok((state, vec![]));
            }
            let body = EventBody::Error(ErrorData {
                message: RELAY_BUDGET_SPENT.to_owned(),
                retryable: false,
            });
            Ok((state, vec![append(Actor::system(), body)]))
        }
        Input::AskUsage {
            job: of,
            ask,
            revision,
            usage,
        } => match state {
            ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Err(TransitionError::InvalidInState {
                state,
                input: input.name(),
            }),
            ThreadState::Queued
            | ThreadState::Working
            | ThreadState::Blocked
            | ThreadState::Verifying => {
                // the asked agent's own tokens, under its ask; another job's ask is gone
                let asked = (*of == job.number)
                    .then(|| job.asks.iter().find(|a| a.n == *ask))
                    .flatten()
                    .map(|a| Actor::agent(&a.agent, revision.clone()));
                Ok(match asked {
                    Some(actor) => record_usage(state, job, actor, usage, Some(*ask)),
                    None => (state, vec![]),
                })
            }
        },
        Input::ChildSession {
            actor,
            report,
            child,
        } => Ok((state, child_sessions::learn(job, actor, report, *child)?)),
        Input::ChildSessionSaid(report) => Ok((state, child_sessions::said(state, job, report)?)),
        Input::RoundStarted {
            session,
            number,
            task_id,
            by,
        } => child_sessions::round_started(state, job, session, *number, task_id, *by),
        Input::StartSession {
            user,
            request,
            agent,
            description,
            text,
            keep_open,
            tier,
            tier_cap,
            network,
            signed_prompt,
        } => Ok((
            state,
            child_sessions::start_session(
                job,
                &child_sessions::Start {
                    user,
                    request,
                    agent,
                    description,
                    text,
                    keep_open: *keep_open,
                    tier: *tier,
                    tier_cap: *tier_cap,
                    network: *network,
                    signed_prompt: signed_prompt.as_ref(),
                },
            )?,
        )),
        Input::SessionStartEnded { request, outcome } => {
            Ok((state, child_sessions::start_ended(job, request, outcome)))
        }
        Input::CloseSession { user, cancel } => {
            Ok((state, child_sessions::close_session(job, user, *cancel)?))
        }
        Input::SessionCloseFailed { reason } => {
            Ok((state, child_sessions::close_failed(job, reason)?))
        }
        Input::RoundSent {
            session, number, ..
        } => Ok((
            state,
            child_sessions::round_sent(state, job, session, *number)?,
        )),
        Input::ScheduleFired {
            user,
            prompt,
            answer,
            task_id,
            agent,
        } => {
            let mut said = UserMessageData::new(prompt.clone());
            said.origin = Origin::Schedule;
            let mut cmds = vec![append(Actor::user(user), EventBody::UserMessage(said))];
            if !answer.trim().is_empty() {
                cmds.push(append(
                    Actor::agent(agent, None),
                    EventBody::AgentMessage(AgentMessageData::plain(
                        task_id.clone(),
                        answer.clone(),
                    )),
                ));
            }
            Ok((state, cmds))
        }
        Input::Rename { user, title } => {
            job.title.written_by(TitledBy::User);
            Ok((
                state,
                vec![
                    append(
                        Actor::user(user),
                        EventBody::ThreadTitled(ThreadTitledData {
                            title: title.clone(),
                            source: TitledBy::User,
                        }),
                    ),
                    Command::SetTitle(title.clone()),
                ],
            ))
        }
        // Valid in every state: the answer is the person's, and the job has nothing to say of it.
        // A decision that routes also starts turns (`turn_started`, and the outbox row that runs
        // each): a thread that this hand-off blocked works again. An answer that starts none
        // (`stop`, `expired`, a checkpoint's `continue`) leaves the thread as it is: the
        // application then settles it (`App::settle_team`) once the ledger says nothing runs.
        Input::CommentChanged { actor, data } => Ok((
            state,
            vec![append(
                actor.clone(),
                EventBody::CommentChanged(data.clone()),
            )],
        )),
        Input::SetMemory { actor, on } => {
            if job.memory == *on {
                return Ok((state, vec![]));
            }
            job.memory = *on;
            Ok((
                state,
                vec![append(
                    actor.clone(),
                    EventBody::MemorySwitched(crate::memory::MemorySwitchedData { on: *on }),
                )],
            ))
        }
        Input::MemoryNoted { actor, data } => Ok((
            state,
            vec![append(actor.clone(), EventBody::MemoryNoted(data.clone()))],
        )),
        Input::ProjectProposed { actor, proposal } => Ok((
            state,
            vec![append(
                actor.clone(),
                EventBody::ProjectProposal(proposal.clone()),
            )],
        )),
        Input::TeamDecided { user, events } => {
            let mut cmds: Vec<Command> = Vec::new();
            for event in events {
                // the person's own answer is theirs; a cap it ran into, and the turns it
                // starts, are the core's
                let actor = match event {
                    TeamEvent::HandoffDecided { .. }
                    | TeamEvent::CheckpointDecided { .. }
                    | TeamEvent::MemberAdded { .. }
                    | TeamEvent::MemberRemoved { .. } => Actor::user(user),
                    _ => Actor::system(),
                };
                cmds.push(append(actor, event.clone().into_body()));
                cmds.extend(start_turn_of(event));
            }
            let next = routed_state(state, job, events);
            if next != state {
                cmds.push(entered(next));
            }
            Ok((next, cmds))
        }
        // Valid in every state: the log said the hand-off still waited when the timer fired.
        Input::TeamTimed { events } => {
            let kept: Vec<TeamEvent> = events
                .iter()
                .filter(|event| {
                    matches!(
                        event,
                        TeamEvent::HandoffDecided { .. } | TeamEvent::TurnStarted { .. }
                    )
                })
                .cloned()
                .collect();
            let mut cmds: Vec<Command> = Vec::new();
            for event in &kept {
                cmds.push(append(Actor::system(), event.clone().into_body()));
                cmds.extend(start_turn_of(event));
            }
            let next = routed_state(state, job, &kept);
            if next != state {
                cmds.push(entered(next));
            }
            Ok((next, cmds))
        }
        // The dispatcher began the turn of the member a person's message went to.
        Input::TeamTurnBegan { member } => match state {
            ThreadState::Queued | ThreadState::Working | ThreadState::Blocked => {
                let mut cmds = vec![append(
                    Actor::system(),
                    TeamEvent::TurnStarted {
                        member: member.clone(),
                    }
                    .into_body(),
                )];
                if state != ThreadState::Working {
                    cmds.push(entered(ThreadState::Working));
                }
                Ok((ThreadState::Working, cmds))
            }
            ThreadState::Verifying
            | ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Err(TransitionError::InvalidInState {
                state,
                input: input.name(),
            }),
        },
        // The floor went back to the person: the job is over and the thread waits, resumable.
        Input::TeamIdle { agent, detail } => match state {
            ThreadState::Queued | ThreadState::Working | ThreadState::Blocked => {
                job.steps.close_all();
                // A team that pushed work is verified as any job is (the owner's decision of
                // 2026-12-16): the gate starts exactly as it does for an agent that completes.
                // With no gate, or nothing pushed, the team rests as `idle`.
                if job.gate.is_active() && !verify::is_an_answer(job) {
                    // When the gate passes the team returns to `idle` (the owner's decision of
                    // 2026-12-18), not `done`.
                    job.rests_idle = true;
                    return Ok(completed(state, job, Actor::agent(agent, None), detail));
                }
                let mut cmds = vec![
                    agent_status(
                        Actor::agent(agent, None),
                        AgentStatus::Completed,
                        detail.clone(),
                    ),
                    entered(ThreadState::Idle),
                ];
                ask_for_title(job, &mut cmds);
                Ok((ThreadState::Idle, cmds))
            }
            ThreadState::Verifying
            | ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Err(TransitionError::InvalidInState {
                state,
                input: input.name(),
            }),
        },
        // Valid in every state: the member asked while its turn ran; nothing else moves.
        Input::TeamCheckpointAsked { events } => Ok((
            state,
            events
                .iter()
                .map(|w| append(w.actor.clone(), w.body.clone()))
                .collect(),
        )),
        // Valid in every state: the orchestrator's own note of a range it summarised.
        Input::TeamSummaryWritten { summary } => Ok((
            state,
            vec![append(
                Actor::system(),
                EventBody::TeamSummary(summary.clone()),
            )],
        )),
        // Valid in every state: the events are the team's own, written by its ledger.
        Input::TeamTurnEnded { events, waits } => {
            let mut cmds: Vec<Command> = Vec::new();
            for written in events {
                cmds.push(append(written.actor.clone(), written.body.clone()));
                // a turn the commit routed (`auto`), or the fan-in of the last member of a
                // fan-out, runs from an outbox row written with it
                if let Some(event) = TeamEvent::from_body(&written.body) {
                    cmds.extend(start_turn_of(&event));
                }
            }
            cmds.extend(handoff_timers(events));
            if *waits && matches!(state, ThreadState::Queued | ThreadState::Working) {
                cmds.push(entered(ThreadState::Blocked));
                return Ok((ThreadState::Blocked, cmds));
            }
            Ok((state, cmds))
        }
        // Valid in every state: a share is of the conversation, and touches nothing of the job.
        Input::Share { user, level, nonce } => Ok((
            state,
            vec![
                append(
                    Actor::user(user),
                    EventBody::ThreadShared(ThreadSharedData {
                        visibility: *level,
                        nonce_sha256: nonce.sha256_hex(),
                    }),
                ),
                Command::SetSharing {
                    level: *level,
                    nonce: *nonce,
                },
            ],
        )),
        Input::Unshare { user } => Ok((
            state,
            vec![
                append(
                    Actor::user(user),
                    EventBody::ThreadUnshared(ThreadUnsharedData {}),
                ),
                Command::ClearSharing,
            ],
        )),
    }
}

/// The outbox row that runs the turn an event started: a `turn_started`, or the `fan_in` that gives
/// the member that fanned out its turn with the results. No other event starts a turn.
fn start_turn_of(event: &TeamEvent) -> Option<Command> {
    match event {
        TeamEvent::TurnStarted { member } | TeamEvent::FanIn { member } => {
            Some(Command::StartTeamTurn {
                member: member.clone(),
            })
        }
        _ => None,
    }
}

/// The state after events that may route (ADR 0074, amended 2026-12-13): a thread that a hand-off
/// blocked works again once a decision starts a turn. A thread blocked for another reason (a held
/// verification, a tool call that waits for the person) stays as it is, and so does one that is in
/// any other state. A decision that starts no turn (`stop`, `expired`) changes nothing.
fn routed_state(state: ThreadState, job: &Job, events: &[TeamEvent]) -> ThreadState {
    let starts = events
        .iter()
        .any(|event| matches!(event, TeamEvent::TurnStarted { .. }));
    if starts && state == ThreadState::Blocked && job.hold.is_none() && job.approval.open.is_none()
    {
        ThreadState::Working
    } else {
        state
    }
}

/// The timers of a hand-off a turn proposed (ADR 0074, amended 2026-12-13): `HandoffExpiry`
/// after `expiresAfter`, and `HandoffAuto` after `autoAfter` when the preset says `after`. They
/// are read from the events of the commit, so the log and the timers are written together and
/// cannot differ. A proposal the same commit decided (`auto`) waits for nobody and arms nothing.
/// The timers only wake the application: whether the hand-off still waits is the log's to say
/// (`TeamLedger::due`), so a timer that outlives its proposal is stale and changes nothing.
fn handoff_timers(events: &[WrittenEvent]) -> Vec<Command> {
    let decided = events
        .iter()
        .any(|w| matches!(w.body, EventBody::HandoffDecided(_)));
    if decided {
        return Vec::new();
    }
    let mut timers = Vec::new();
    for written in events {
        let EventBody::HandoffProposed(proposed) = &written.body else {
            continue;
        };
        if proposed.proposal == 0 {
            continue;
        }
        let proposal = proposed.proposal;
        if let Some(seconds) = proposed.auto_after {
            timers.push(Command::Schedule {
                after: SignedDuration::from_secs(i64::from(seconds)),
                timer: Timer::HandoffAuto { proposal },
            });
        }
        if let Some(seconds) = proposed.expires_after {
            timers.push(Command::Schedule {
                after: SignedDuration::from_secs(i64::from(seconds)),
                timer: Timer::HandoffExpiry { proposal },
            });
        }
    }
    timers
}

/// The agent has said something: when it is words the conversation can be titled by, and the
/// thread still has the first message's words, the model is asked for a title (once for the
/// reply, [`MAX_TITLE_ASKS`](crate::MAX_TITLE_ASKS) times for the thread).
fn ask_for_title(job: &mut Job, cmds: &mut Vec<Command>) {
    let said = cmds
        .iter()
        .any(|c| matches!(c, Command::Append(d) if speaks(&d.body)));
    if said && job.title.may_ask() {
        let ask = job.title.asked();
        cmds.push(Command::RequestTitle { ask });
    }
}

fn agent_input(
    state: ThreadState,
    job: &mut Job,
    actor: Actor,
    update: &AgentUpdate,
    input: &Input,
) -> Result<(ThreadState, Vec<Command>), TransitionError> {
    match state {
        ThreadState::Idle | ThreadState::Done | ThreadState::Failed | ThreadState::Cancelled => {
            return Err(TransitionError::InvalidInState {
                state,
                input: input.name(),
            });
        }
        ThreadState::Queued
        | ThreadState::Working
        | ThreadState::Verifying
        | ThreadState::Blocked => {}
    }
    match project_turns::tried_again(state, job, update) {
        Tried::Said => {}
        Tried::Nothing(cmds) => return Ok((state, cmds)),
        // the run goes on: it works again before it says what it has to say
        Tried::Works => {
            let (state, mut cmds) =
                status_input(state, job, actor.clone(), AgentTaskState::Working, &None)?;
            let (state, more) = agent_input(state, job, actor, update, input)?;
            cmds.extend(more);
            return Ok((state, cmds));
        }
    }
    match update {
        AgentUpdate::Artifact {
            name,
            mime_type,
            uri,
            text,
        } => {
            let mut cmds = vec![append(
                actor,
                EventBody::Artifact(ArtifactData {
                    name: name.clone(),
                    mime_type: mime_type.clone(),
                    uri: uri.clone(),
                    text: text.clone(),
                    file: None,
                }),
            )];
            // While the work is being verified the ledger is frozen: what is checked is what
            // the agent had pushed when it finished.
            match state {
                ThreadState::Queued | ThreadState::Working | ThreadState::Blocked => {
                    if job.gate.is_active() {
                        cmds.extend(note_artifact(job, name, uri.as_deref(), text.as_deref()));
                    }
                }
                ThreadState::Verifying
                | ThreadState::Idle | ThreadState::Done
                | ThreadState::Failed
                | ThreadState::Cancelled => {}
            }
            Ok((state, cmds))
        }
        // The worker has put the file in the store before this input exists (ADR 0032): the log
        // gets the reference, never the bytes.
        AgentUpdate::FileKept {
            name,
            mime_type,
            file,
        } => Ok((
            state,
            vec![append(
                actor,
                EventBody::Artifact(ArtifactData {
                    name: name.clone(),
                    mime_type: Some(mime_type.clone()),
                    uri: None,
                    text: None,
                    file: Some(file.clone()),
                }),
            )],
        )),
        AgentUpdate::FileRefused {
            name,
            mime_type,
            reason,
        } => Ok((
            state,
            refused_file(actor, name, mime_type.as_deref(), *reason),
        )),
        // Bytes that reached the core were not put anywhere: not kept, and never logged.
        AgentUpdate::File {
            name, media_type, ..
        }
        // An upload the worker did not check (ADR 0058) is a file nobody vouched for: not kept,
        // and its id is never logged.
        | AgentUpdate::FileUploaded {
            name, media_type, ..
        } => Ok((
            state,
            refused_file(actor, name, media_type.as_deref(), FileRefusal::NotKept),
        )),
        // The adapter has checked the payload; the door is checked again here, so nothing
        // unchecked reaches the log whatever adapter sent it (ADR 0013).
        AgentUpdate::Ui { operations } => Ok((
            state,
            vec![append(
                actor,
                match check_operation_list(operations) {
                    Ok(()) => EventBody::UiSurface(UiSurfaceData {
                        operations: operations.clone(),
                    }),
                    Err(rejection) => refused_ui(&rejection.to_string()),
                },
            )],
        )),
        AgentUpdate::UiRejected { reason } => Ok((state, vec![append(actor, refused_ui(reason))])),
        AgentUpdate::Step(report) => Ok(record_step(state, job, actor, report, StepSource::Agent)),
        // The tokens of a model call or a task's totals (ADR 0056): logged, checked again at the
        // door; they move nothing else. A report the adapter refused is the application's to count.
        AgentUpdate::Usage(usage) => Ok(record_usage(state, job, actor, usage, None)),
        AgentUpdate::UsageRejected(_) => Ok((state, vec![])),
        // counted by the application before the core; a core that is handed one changes nothing
        AgentUpdate::TierRejected | AgentUpdate::NetworkTierRejected => Ok((state, vec![])),
        // a run that waits in the model's queue says so in the log; the state, the job and the
        // delegation are as they were. Nothing runs in any other state, so nothing waits.
        AgentUpdate::ModelBusy { retry_after_secs } => match state {
            ThreadState::Queued | ThreadState::Working => Ok((
                state,
                vec![append(
                    Actor::system(),
                    EventBody::RunLimited(crate::run_limit::RunLimitedData::model_busy(
                        *retry_after_secs,
                    )),
                )],
            )),
            ThreadState::Blocked
            | ThreadState::Verifying
            | ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Ok((state, vec![])),
        },
        AgentUpdate::ProjectStopped { why } => {
            if let Some(chat) = &mut job.project {
                chat.stopped = Some(crate::StoppedRun::new(*why));
            }
            Ok((state, vec![]))
        }
        // a safety check stopped the run: the log says why, and the `canceled` status that follows ends it
        AgentUpdate::SafetyStopped { check } => match state {
            ThreadState::Queued | ThreadState::Working => Ok((
                state,
                vec![append(
                    Actor::system(),
                    EventBody::RunLimited(crate::run_limit::RunLimitedData::safety_stop(*check)),
                )],
            )),
            ThreadState::Blocked
            | ThreadState::Verifying
            | ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Ok((state, vec![])),
        },
        // the dispatcher hands sessions to the application, which writes the events through
        // `Input::ChildSession`; a core that is handed them here changes nothing
        AgentUpdate::ChildSessions(_) | AgentUpdate::ChildSessionsRejected(_) => {
            Ok((state, vec![]))
        }
        // An agent asked the client to draw a trusted component (ADR 0083): a request, never a
        // secret. Checked again at this door, whatever adapter sent it; one out of bounds is
        // dropped and nothing is drawn (fail closed).
        AgentUpdate::TrustedRequest(request) => {
            if request.check().is_err() {
                return Ok((state, vec![]));
            }
            Ok((
                state,
                vec![append(actor, EventBody::TrustedRequest(request.clone()))],
            ))
        }
        // An agent paused with a question set (ADR 0129): data for the client, checked again at this
        // door whatever adapter sent it; a set that breaks a rule is dropped (the status that
        // follows is shown as one text question) and nothing is drawn from it (fail closed).
        AgentUpdate::QuestionsAsked(asked) => {
            if asked.check().is_err() {
                return Ok((state, vec![]));
            }
            Ok((
                state,
                vec![append(actor, EventBody::QuestionsAsked(asked.clone()))],
            ))
        }
        // An agent holds a tool call for the person's yes (ADR 0135): data for the client, checked
        // again at this door whatever adapter sent it; an ask that breaks a bound is dropped (the
        // status that follows stays the ask in words) and nothing is drawn from it (fail closed).
        // It moves no thread state and looks at no earlier ask: a redelivery is the key's to drop
        // (`a2a:<run>:approval:<call_id>`, ADR 0135), as for every other event an agent adds.
        AgentUpdate::ToolApprovalAsked(asked) => {
            if asked.check().is_err() {
                return Ok((state, vec![]));
            }
            // The job now holds the call: only its answer decides it, once, and a message is
            // refused meanwhile (ADR 0135). Not for a job that is being stopped (its task is
            // being cancelled), and not for a call this job answered already (a replay).
            let answered = job
                .approval
                .answered
                .as_ref()
                .is_some_and(|a| a.call_id == asked.call_id);
            let mut cmds = vec![append(actor, EventBody::ToolApprovalAsked(asked.clone()))];
            if job.after_stop.is_none()
                && !answered
                && job.approval.open.as_deref() != Some(asked.call_id.as_str())
            {
                job.approval.open = Some(asked.call_id.clone());
                job.approval.asks = job.approval.asks.saturating_add(1);
                if let Some(at) = asked.expires_at {
                    cmds.push(Command::ScheduleBefore {
                        at,
                        timer: Timer::ApprovalExpiry {
                            job: job.number,
                            ask: job.approval.asks,
                        },
                    });
                }
            }
            Ok((state, cmds))
        }
        // What the model thought: logged as it came, bounded again here (the door is checked at the
        // door, whatever adapter sent it). Not an answer and not a summary: it touches nothing else.
        AgentUpdate::Reasoning {
            message_id,
            text,
            truncated,
        } => {
            let (text, cut) = bound_reasoning(text);
            if text.trim().is_empty() {
                return Ok((state, vec![]));
            }
            Ok((
                state,
                vec![append(
                    actor,
                    EventBody::AgentReasoning(AgentReasoningData {
                        message_id: message_id.clone(),
                        text,
                        truncated: *truncated || cut,
                    }),
                )],
            ))
        }
        AgentUpdate::Message {
            message_id,
            text,
            is_final,
            purpose,
        } => {
            // A turn that announced its answer (`turn_output`) has one: whatever else the agent
            // says is working text, and words that repeat what was said last are not said again.
            let live = matches!(
                state,
                ThreadState::Queued | ThreadState::Working | ThreadState::Blocked
            );
            let purpose = if live {
                let Some(purpose) = job.answer.message(*purpose, *is_final, text) else {
                    return Ok((state, vec![]));
                };
                purpose
            } else {
                *purpose
            };
            // What the agent says about its work is what the verifier is shown (as data), until
            // the work is being verified: the ledger is frozen then.
            if live && *is_final {
                note_summary(job, text);
            }
            Ok((
                state,
                vec![append(
                    actor,
                    EventBody::AgentMessage(AgentMessageData {
                        text: text.clone(),
                        message_id: message_id.clone(),
                        is_final: *is_final,
                        purpose,
                        via: None,
                        stopped: false,
                    }),
                )],
            ))
        }
        // A reply that was cut by a stop: the person read it, so the log has it, marked. It is no
        // answer and no summary of the work.
        AgentUpdate::Stopped { message_id, text } => match state {
            ThreadState::Queued | ThreadState::Working | ThreadState::Blocked => {
                let Some(purpose) = job.answer.message(None, true, text) else {
                    return Ok((state, vec![]));
                };
                Ok((
                    state,
                    vec![append(
                        actor,
                        EventBody::AgentMessage(AgentMessageData {
                            purpose,
                            stopped: true,
                            ..AgentMessageData::plain(message_id.clone(), text.clone())
                        }),
                    )],
                ))
            }
            ThreadState::Verifying
            | ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => Ok((state, vec![])),
        },
        AgentUpdate::Status {
            state: task,
            detail,
            tier,
            network_tier,
        } => {
            // The words that end a turn that announced its answer are not its answer: the core
            // says them as working text, ahead of the status that carries them.
            let words = match (state, task) {
                (
                    ThreadState::Queued | ThreadState::Working | ThreadState::Blocked,
                    AgentTaskState::Completed
                    | AgentTaskState::InputRequired
                    | AgentTaskState::AuthRequired,
                ) => job.answer.status_words(&actor, detail.as_deref()),
                _ => None,
            };
            let stopping = job.after_stop.is_some()
                && matches!(state, ThreadState::Queued | ThreadState::Working);
            let echoing =
                (tier.is_some() || network_tier.is_some()).then(|| (actor.clone(), *tier, *network_tier));
            // Any status but the pause says the run went on: a call it held is not held now.
            if *task != AgentTaskState::InputRequired {
                job.approval.close();
            }
            let (next, mut cmds) = if stopping {
                stopping_status(state, job, actor, *task, detail)?
            } else {
                status_input(state, job, actor, *task, detail)?
            };
            if let Some((actor, tier, network)) = echoing {
                echo_tiers(&mut cmds, actor, state, *task, detail, tier, network);
            }
            if let Some(words) = words {
                cmds.insert(0, words);
            }
            Ok((next, cmds))
        }
    }
}

/// Puts the access tier (ADR 0061) and the network tier (ADR 0062) an agent echoed on the `agent_status` its status wrote. A
/// `working` status with no words, on a thread that works already, writes none, and an echo is
/// news on it (the person changed the tier), so the status is written for it.
fn echo_tiers(
    cmds: &mut Vec<Command>,
    actor: Actor,
    before: ThreadState,
    task: AgentTaskState,
    detail: &Option<String>,
    tier: Option<AccessTier>,
    network: Option<crate::NetworkTier>,
) {
    let mut written = false;
    for cmd in cmds.iter_mut() {
        if let Command::Append(EventDraft {
            body: EventBody::AgentStatus(data),
            ..
        }) = cmd
        {
            data.tier = tier;
            data.network_tier = network;
            written = true;
        }
    }
    if !written && task == AgentTaskState::Working && before == ThreadState::Working {
        let mut cmd = agent_status(actor, AgentStatus::Working, detail.clone());
        if let Command::Append(EventDraft {
            body: EventBody::AgentStatus(data),
            ..
        }) = &mut cmd
        {
            data.tier = tier;
            data.network_tier = network;
        }
        cmds.push(cmd);
    }
}

/// The agent reported a state of a task whose job is being stopped (`job.after_stop`, ADR 0036).
/// What it says is logged as always, but the job is not judged:
///
/// - the task ends (`completed`, `failed`, `canceled`, `rejected`): no gate, no verification, no
///   rework, no attempt used and no `thread_state`; the next job starts (row 5);
/// - it asks for input or authentication: logged, and the thread stays as it is, because an
///   answer to a job being abandoned is not wanted (row 6);
/// - anything else is as it is without a stop.
fn stopping_status(
    state: ThreadState,
    job: &mut Job,
    actor: Actor,
    task: AgentTaskState,
    detail: &Option<String>,
) -> Result<(ThreadState, Vec<Command>), TransitionError> {
    let status = match task {
        AgentTaskState::Submitted | AgentTaskState::Working => {
            return status_input(state, job, actor, task, detail);
        }
        AgentTaskState::InputRequired => {
            return Ok((
                state,
                vec![agent_status(
                    actor,
                    AgentStatus::InputRequired,
                    detail.clone(),
                )],
            ));
        }
        AgentTaskState::AuthRequired => {
            return Ok((
                state,
                vec![agent_status(
                    actor,
                    AgentStatus::AuthRequired,
                    detail.clone(),
                )],
            ));
        }
        AgentTaskState::Completed => agent_status(actor, AgentStatus::Completed, detail.clone()),
        AgentTaskState::Failed => agent_status(actor, AgentStatus::Failed, detail.clone()),
        AgentTaskState::Rejected => agent_status(
            actor,
            AgentStatus::Failed,
            Some(prefixed("rejected", detail)),
        ),
        AgentTaskState::Canceled => agent_status(actor, AgentStatus::Canceled, detail.clone()),
    };
    let mut cmds = vec![status];
    cmds.extend(start_after_stop(job));
    Ok((ThreadState::Queued, cmds))
}

/// The agent waits for the user (input or authentication): the thread blocks, and a repeat of
/// the same wait only shows again when it has something new to say.
fn blocked(
    state: ThreadState,
    status: Command,
    detail: &Option<String>,
) -> (ThreadState, Vec<Command>) {
    match state {
        ThreadState::Queued | ThreadState::Working => (
            ThreadState::Blocked,
            vec![status, entered(ThreadState::Blocked)],
        ),
        ThreadState::Blocked => match detail {
            Some(_) => (ThreadState::Blocked, vec![status]),
            None => (ThreadState::Blocked, vec![]),
        },
        // The agent's task is over; a late wait changes nothing.
        ThreadState::Verifying
        | ThreadState::Idle
        | ThreadState::Done
        | ThreadState::Failed
        | ThreadState::Cancelled => (state, vec![]),
    }
}

fn status_input(
    state: ThreadState,
    job: &mut Job,
    actor: Actor,
    task: AgentTaskState,
    detail: &Option<String>,
) -> Result<(ThreadState, Vec<Command>), TransitionError> {
    // The task is over: whatever step it left open is not going on (the projection closes what it
    // shows; the log gets no event for it).
    if task.is_terminal() {
        job.steps.close_all();
    }
    match task {
        AgentTaskState::Submitted => Ok((state, vec![])),
        AgentTaskState::Working => {
            let cmd = agent_status(actor, AgentStatus::Working, detail.clone());
            match state {
                ThreadState::Queued | ThreadState::Blocked => Ok((ThreadState::Working, vec![cmd])),
                ThreadState::Working => match detail {
                    Some(_) => Ok((ThreadState::Working, vec![cmd])),
                    None => Ok((ThreadState::Working, vec![])),
                },
                // A late update of a task that is over: the verification goes on.
                ThreadState::Verifying
                | ThreadState::Idle
                | ThreadState::Done
                | ThreadState::Failed
                | ThreadState::Cancelled => Ok((state, vec![])),
            }
        }
        AgentTaskState::InputRequired => Ok(blocked(
            state,
            agent_status(actor, AgentStatus::InputRequired, detail.clone()),
            detail,
        )),
        AgentTaskState::AuthRequired => Ok(blocked(
            state,
            agent_status(actor, AgentStatus::AuthRequired, detail.clone()),
            detail,
        )),
        AgentTaskState::Completed => match state {
            // A repeat of the completion that started the verification.
            ThreadState::Verifying => Ok((state, vec![])),
            ThreadState::Queued
            | ThreadState::Working
            | ThreadState::Blocked
            | ThreadState::Idle
            | ThreadState::Done
            | ThreadState::Failed
            | ThreadState::Cancelled => {
                // The agent's own completion ends the job as `done`, whatever an earlier idle
                // team asked for.
                job.rests_idle = false;
                Ok(completed(state, job, actor, detail))
            }
        },
        AgentTaskState::Failed | AgentTaskState::Rejected => {
            let detail = match task {
                AgentTaskState::Rejected => Some(prefixed("rejected", detail)),
                AgentTaskState::Submitted
                | AgentTaskState::Working
                | AgentTaskState::InputRequired
                | AgentTaskState::AuthRequired
                | AgentTaskState::Completed
                | AgentTaskState::Failed
                | AgentTaskState::Canceled => detail.clone(),
            };
            Ok((
                ThreadState::Failed,
                vec![
                    agent_status(actor, AgentStatus::Failed, detail),
                    entered(ThreadState::Failed),
                ],
            ))
        }
        AgentTaskState::Canceled => Ok((
            ThreadState::Cancelled,
            vec![
                agent_status(actor, AgentStatus::Canceled, detail.clone()),
                entered(ThreadState::Cancelled),
            ],
        )),
    }
}

/// The agent finished. With no gate that is the end; under a gate it is where verification
/// starts.
fn completed(
    state: ThreadState,
    job: &mut Job,
    actor: Actor,
    detail: &Option<String>,
) -> (ThreadState, Vec<Command>) {
    match state {
        ThreadState::Idle | ThreadState::Done | ThreadState::Failed | ThreadState::Cancelled => {
            return (state, vec![]);
        }
        ThreadState::Queued
        | ThreadState::Working
        | ThreadState::Blocked
        | ThreadState::Verifying => {}
    }
    let status = agent_status(actor, AgentStatus::Completed, detail.clone());
    // An agent that pushed nothing gave an answer, and the gate verifies only pushed work (ADR
    // 0018, 2026-10-04). No `check_result` is written: nothing was checked, and a card that says
    // "passed" or "failed" about work that does not exist would be a claim the log cannot back.
    if !job.gate.is_active() || verify::is_an_answer(job) {
        return (ThreadState::Done, vec![status, entered(ThreadState::Done)]);
    }
    if let Some(detail) = detail {
        note_summary(job, detail);
    }
    job.verification += 1;
    job.hold = None;
    let (next, more) = verify::conclude(job, true, &[]);
    let mut cmds = vec![status];
    cmds.extend(more);
    (next, cmds)
}

// ---- the gate ------------------------------------------------------------------------------

fn same_repository(a: &str, b: &str) -> bool {
    match (repo_key(a), repo_key(b)) {
        (Some(x), Some(y)) => x == y,
        (Some(_), None) | (None, Some(_)) | (None, None) => false,
    }
}

/// What the gate makes of an artifact of the agent. Only called under an active gate.
fn note_artifact(job: &mut Job, name: &str, uri: Option<&str>, text: Option<&str>) -> Vec<Command> {
    match recognise_artifact(name, uri, text) {
        Recognised::Branch(pushed) => {
            if job.pushed.as_ref() == Some(&pushed) {
                return Vec::new();
            }
            // Facts about another commit no longer count.
            job.results
                .retain(|r| r.commit.as_deref().is_none_or(|c| c == pushed.commit));
            let watch = job.gate.requires(CheckSource::Ci).then(|| Command::Watch {
                key: WatchKey::ci(&pushed.repository, &pushed.commit),
            });
            job.pushed = Some(pushed);
            job.branch_problem = None;
            watch.into_iter().collect()
        }
        Recognised::Checks(report) => {
            if job.gate.requires(CheckSource::AgentChecks) {
                let entry = agent_checks_entry(job.attempt, report);
                replace_agent_checks(job, entry);
            }
            Vec::new()
        }
        Recognised::Malformed {
            artifact: crate::gate::KnownArtifact::Checks,
            reason,
        } => {
            if job.gate.requires(CheckSource::AgentChecks) {
                let entry = CheckResult {
                    source: CheckSource::AgentChecks,
                    name: None,
                    attempt: job.attempt,
                    commit: None,
                    status: CheckStatus::Failed,
                    summary: None,
                    stale: false,
                    findings: cap_findings([format!(
                        "the agent's `checks` artifact cannot be used: {reason}"
                    )]),
                };
                replace_agent_checks(job, entry);
            }
            Vec::new()
        }
        Recognised::Malformed {
            artifact: crate::gate::KnownArtifact::Branch,
            reason,
        } => {
            // Nothing was pushed as far as the gate can tell, and the agent should hear why
            // (a source with no pushed commit says this instead of "no pushed commit"). An earlier
            // usable `branch` stays the pushed commit.
            job.branch_problem = Some(truncate_to(&reason, 512).to_owned());
            Vec::new()
        }
        // The gate has no opinion on a pull request (the checks decide, not the agent opening one).
        Recognised::PullRequest(_)
        | Recognised::FilesChanged(_)
        | Recognised::Sources(_)
        | Recognised::Other => Vec::new(),
    }
}

/// The ledger entry for the agent's `checks` artifact. A failing report whose failures are all
/// marked `preexisting` (they fail on the base commit of the pushed work too) passes, and its
/// summary says which checks those are (ADR 0018, 2026-10-07). A report that fails on something
/// else keeps its findings, with the pre-existing ones named after them as not the agent's to fix.
fn agent_checks_entry(attempt: u32, report: crate::gate::ChecksReport) -> CheckResult {
    let note = report.preexisting_note();
    let passes = report.passes();
    let mut findings = report.findings.clone();
    let mut summary = report.summary.clone();
    match (&note, report.passed) {
        // The agent's own account is all there is to say.
        (None, _) | (Some(_), true) => {}
        (Some(note), false) if passes => {
            summary = Some(match summary {
                Some(s) => format!("{s} - {note}"),
                None => note.clone(),
            });
        }
        (Some(note), false) => {
            findings.push(format!("also {note}; leave those"));
        }
    }
    CheckResult {
        source: CheckSource::AgentChecks,
        name: None,
        attempt,
        commit: Some(report.commit),
        status: if passes {
            CheckStatus::Passed
        } else {
            CheckStatus::Failed
        },
        summary: summary.map(|s| truncate_to(&s, 1024).to_owned()),
        stale: false,
        findings: if passes {
            Vec::new()
        } else {
            cap_findings(findings)
        },
    }
}

fn replace_agent_checks(job: &mut Job, entry: CheckResult) {
    job.results.retain(|r| r.source != CheckSource::AgentChecks);
    job.results.push(entry);
}

/// The ledger entry for a CI report.
fn ci_entry(job: &Job, report: &CiReport) -> CheckResult {
    let passed = report.conclusion.passes();
    let summary = report
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| truncate_to(s, 2048).to_owned());
    let findings = if passed {
        Vec::new()
    } else {
        let mut line = format!("{}: {}", report.name, report.conclusion.as_str());
        if let Some(summary) = &summary {
            line.push_str(" - ");
            line.push_str(summary);
        }
        if let Some(url) = &report.url {
            line.push_str(&format!(" ({url})"));
        }
        cap_findings([line])
    };
    CheckResult {
        source: CheckSource::Ci,
        name: Some(report.name.clone()),
        attempt: job.attempt,
        commit: Some(report.sha.to_lowercase()),
        status: if passed {
            CheckStatus::Passed
        } else {
            CheckStatus::Failed
        },
        summary,
        stale: false,
        findings,
    }
}

/// A CI report. It always leaves its card in the log. It changes the job only when it is about
/// the commit the agent pushed, CI is required and the report counts; then it decides at once
/// if the thread is being verified, otherwise it waits in the ledger for the agent to finish.
fn ci_reported(
    state: ThreadState,
    job: &mut Job,
    report: &CiReport,
) -> (ThreadState, Vec<Command>) {
    let card = append(Actor::system(), EventBody::CiResult(report.clone()));
    match state {
        ThreadState::Idle | ThreadState::Done | ThreadState::Failed | ThreadState::Cancelled => {
            return (state, vec![card]);
        }
        ThreadState::Queued
        | ThreadState::Working
        | ThreadState::Verifying
        | ThreadState::Blocked => {}
    }
    let about_the_push = job.gate.requires(CheckSource::Ci)
        && job.pushed.as_ref().is_some_and(|p| {
            p.commit == report.sha.to_lowercase()
                && same_repository(&p.repository, &report.repository)
        });
    if !about_the_push {
        return (state, vec![card]);
    }
    // Only a check the gate names counts; a gate that names none never passes (configuration
    // refuses it, see `orch_app::GateError::CiWithoutChecks`).
    if !job.gate.ci.required.contains(&report.name) {
        return (state, vec![card]);
    }
    let entry = ci_entry(job, report);
    job.results.retain(|r| {
        !(r.source == CheckSource::Ci && r.name == entry.name && r.commit == entry.commit)
    });
    job.results.push(entry);
    match state {
        ThreadState::Verifying => {
            let (next, more) = verify::conclude(job, false, &[CheckSource::Ci]);
            let mut cmds = vec![card];
            cmds.extend(more);
            (next, cmds)
        }
        ThreadState::Queued
        | ThreadState::Working
        | ThreadState::Blocked
        | ThreadState::Idle
        | ThreadState::Done
        | ThreadState::Failed
        | ThreadState::Cancelled => (state, vec![card]),
    }
}

/// The verifier's answer. Only the answer to the verification in progress decides. Any other
/// (an abandoned verification, a repeat, a finished thread) is recorded as a `check_result`
/// marked `stale` and changes nothing else.
fn verifier_reported(
    state: ThreadState,
    job: &mut Job,
    attempt: u32,
    verification: u32,
    verdict: &Verdict,
) -> (ThreadState, Vec<Command>) {
    let findings = if verdict.passed || !verdict.findings.is_empty() {
        cap_findings(verdict.findings.iter().cloned())
    } else {
        cap_findings(["the verifier rejected the work without saying why"])
    };
    let status = if verdict.passed {
        CheckStatus::Passed
    } else {
        CheckStatus::Failed
    };
    let entry = CheckResult {
        source: CheckSource::Verifier,
        name: None,
        attempt,
        commit: job.pushed.as_ref().map(|p| p.commit.clone()),
        status,
        summary: None,
        stale: false,
        findings,
    };
    let stale = |entry: CheckResult| {
        (
            state,
            vec![append(
                Actor::system(),
                EventBody::CheckResult(CheckResult {
                    stale: true,
                    ..entry
                }),
            )],
        )
    };
    let current = match state {
        ThreadState::Verifying => {
            attempt == job.attempt
                && verification == job.verification
                && job.gate.requires(CheckSource::Verifier)
                && verify::status_of(job, CheckSource::Verifier) == CheckStatus::Pending
        }
        ThreadState::Queued
        | ThreadState::Working
        | ThreadState::Blocked
        | ThreadState::Idle
        | ThreadState::Done
        | ThreadState::Failed
        | ThreadState::Cancelled => false,
    };
    if !current {
        return stale(entry);
    }
    job.results.push(entry);
    verify::conclude(job, false, &[CheckSource::Verifier])
}

/// The verifier could not be used. Only the verification in progress, still waiting for the
/// verifier, is held; a failure reported for any other (an abandoned verification, one already
/// answered, a finished thread) changes nothing. Holding does not use an attempt.
fn verifier_failed(
    state: ThreadState,
    job: &mut Job,
    attempt: u32,
    verification: u32,
    reason: &str,
) -> (ThreadState, Vec<Command>) {
    let waiting = match state {
        ThreadState::Verifying => {
            attempt == job.attempt
                && verification == job.verification
                && job.gate.requires(CheckSource::Verifier)
                && verify::status_of(job, CheckSource::Verifier) == CheckStatus::Pending
        }
        ThreadState::Queued
        | ThreadState::Working
        | ThreadState::Blocked
        | ThreadState::Idle
        | ThreadState::Done
        | ThreadState::Failed
        | ThreadState::Cancelled => false,
    };
    if !waiting {
        return (state, vec![]);
    }
    let reason = truncate_to(reason.trim(), MAX_HOLD_REASON_BYTES);
    let message = if reason.is_empty() {
        "the verifier could not be used".to_owned()
    } else {
        format!("the verifier could not be used: {reason}")
    };
    verify::hold(job, Hold::VerifierFailed, &message)
}

/// A deadline. It blocks the thread only if the verification it was armed for is still waiting
/// for the source it guards; a timer of anything else is stale and changes nothing. Blocking
/// does not use an attempt.
fn timer_fired(state: ThreadState, job: &mut Job, timer: Timer) -> (ThreadState, Vec<Command>) {
    // An ask's deadline is the job's, not a verification's: it ends a running ask whatever the
    // thread is doing, and it is stale (changes nothing) for an ask that has ended.
    if let Timer::AskDeadline { job: of, ask } = timer {
        return (state, ask::deadline(job, of, ask));
    }
    if let Timer::ApprovalExpiry { job: of, ask } = timer {
        return approval_expired(state, job, of, ask);
    }
    // A hand-off's timers are the team's, folded by `TeamLedger::due`, not a job's.
    if matches!(
        timer,
        Timer::HandoffAuto { .. } | Timer::HandoffExpiry { .. }
    ) {
        return (state, vec![]);
    }
    match state {
        ThreadState::Verifying => {}
        ThreadState::Queued
        | ThreadState::Working
        | ThreadState::Blocked
        | ThreadState::Idle
        | ThreadState::Done
        | ThreadState::Failed
        | ThreadState::Cancelled => return (state, vec![]),
    }
    match timer {
        Timer::CiDeadline {
            attempt,
            verification,
        } => {
            let waiting = attempt == job.attempt
                && verification == job.verification
                && job.gate.requires(CheckSource::Ci)
                && verify::status_of(job, CheckSource::Ci) == CheckStatus::Pending;
            if waiting {
                verify::hold(job, Hold::CiTimeout, "CI did not report in time")
            } else {
                (state, vec![])
            }
        }
        Timer::VerifierDeadline {
            attempt,
            verification,
        } => {
            let waiting = attempt == job.attempt
                && verification == job.verification
                && job.gate.requires(CheckSource::Verifier)
                && verify::status_of(job, CheckSource::Verifier) == CheckStatus::Pending;
            if waiting {
                verify::hold(
                    job,
                    Hold::VerifierTimeout,
                    "the verifier did not answer in time",
                )
            } else {
                (state, vec![])
            }
        }
        // handled above, for every state
        Timer::AskDeadline { .. }
        | Timer::HandoffAuto { .. }
        | Timer::HandoffExpiry { .. }
        | Timer::ApprovalExpiry { .. } => (state, vec![]),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn class_table() {
        let errors = [
            TransitionError::Finished {
                state: ThreadState::Done,
            },
            TransitionError::InvalidInState {
                state: ThreadState::Queued,
                input: "cancel",
            },
            TransitionError::TextTooLong { max: 1 },
            TransitionError::StopPending,
            TransitionError::PartsWhileStopping,
            TransitionError::AskRefused(AskRefusal::TaskOver),
            TransitionError::AskRefused(AskRefusal::EmptyText),
            TransitionError::ChildSessionRefused(SessionRefusal::LedgerFull),
            TransitionError::ChildSessionRefused(SessionRefusal::Malformed),
            TransitionError::ChildSessionRefused(SessionRefusal::TooManyStarts),
            TransitionError::ChildSessionRefused(SessionRefusal::ChildThread),
            TransitionError::SessionClosed,
            TransitionError::SessionClosesOnStop,
            TransitionError::ChildMentions,
            TransitionError::NotAChild,
            TransitionError::ApprovalNotOpen {
                call_id: "c".into(),
                answered_by: None,
            },
            TransitionError::ApprovalPending {
                call_id: "c".into(),
            },
            TransitionError::ApprovalInvalid(crate::approvals::ToolApprovalRefused::Broken(
                "x".into(),
            )),
            TransitionError::ApprovalOfHelper,
        ];
        for e in errors {
            // Exhaustive: a new variant forces a class decision.
            let expected = match e {
                TransitionError::Finished { .. }
                | TransitionError::InvalidInState { .. }
                | TransitionError::StopPending
                | TransitionError::PartsWhileStopping
                | TransitionError::ApprovalNotOpen { .. }
                | TransitionError::NotTheAsker
                | TransitionError::TooManyWaiting
                | TransitionError::ProjectPaused
                | TransitionError::ApprovalPending { .. } => ErrorClass::Rejected,
                TransitionError::TextTooLong { .. }
                | TransitionError::SessionClosesOnStop
                | TransitionError::ChildMentions
                | TransitionError::ApprovalInvalid(_)
                | TransitionError::ApprovalOfHelper
                | TransitionError::NotAChild => ErrorClass::Invalid,
                TransitionError::SessionClosed => ErrorClass::Rejected,
                TransitionError::AskRefused(AskRefusal::TaskOver) => ErrorClass::Rejected,
                TransitionError::AskRefused(_) => ErrorClass::Invalid,
                TransitionError::ChildSessionRefused(
                    SessionRefusal::LedgerFull | SessionRefusal::TooManyStarts,
                ) => ErrorClass::Rejected,
                TransitionError::ChildSessionRefused(
                    SessionRefusal::Malformed | SessionRefusal::ChildThread,
                ) => ErrorClass::Invalid,
            };
            assert_eq!(e.class(), expected);
            assert!(!e.is_retryable());
        }
    }
}
