use serde::{Deserialize, Serialize};

use crate::access_tier::AccessTier;
use crate::approvals::ToolApprovalAsked;
use crate::child_sessions::SessionNews;
use crate::event::{FileRef, MessagePurpose};
use crate::questions::QuestionsAskedData;
use crate::safety_stop::SafetyCheck;
use crate::step::StepReport;
use crate::trusted::TrustedRequestData;
use crate::usage::{UsageInvalid, UsageUpdate};

/// Protocol-neutral task state reported by an agent (mirrors A2A `TaskState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentTaskState {
    /// The agent accepted the task.
    Submitted,
    /// The agent is working.
    Working,
    /// The agent needs more input from the user.
    InputRequired,
    /// The agent needs the user to authenticate somewhere.
    AuthRequired,
    /// The task finished successfully.
    Completed,
    /// The task failed.
    Failed,
    /// The task was cancelled.
    Canceled,
    /// The agent refused the task.
    Rejected,
}

impl AgentTaskState {
    /// No further updates will follow for this task.
    pub fn is_terminal(self) -> bool {
        match self {
            AgentTaskState::Completed
            | AgentTaskState::Failed
            | AgentTaskState::Canceled
            | AgentTaskState::Rejected => true,
            AgentTaskState::Submitted
            | AgentTaskState::Working
            | AgentTaskState::InputRequired
            | AgentTaskState::AuthRequired => false,
        }
    }

    /// The task waits for the user.
    pub fn is_interrupted(self) -> bool {
        match self {
            AgentTaskState::InputRequired | AgentTaskState::AuthRequired => true,
            AgentTaskState::Submitted
            | AgentTaskState::Working
            | AgentTaskState::Completed
            | AgentTaskState::Failed
            | AgentTaskState::Canceled
            | AgentTaskState::Rejected => false,
        }
    }

    /// The agent has nothing more to say for this turn (terminal or waiting for the user).
    pub fn ends_turn(self) -> bool {
        self.is_terminal() || self.is_interrupted()
    }
}

/// Why a file an agent handed over was not kept (ADR 0032).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileRefusal {
    /// Over `artifacts.maxFileBytes`.
    TooLarge,
    /// The job has kept as many files, or as many bytes, as it may.
    JobLimit,
    /// Not stored: no store is configured, or the store failed.
    NotKept,
}

impl FileRefusal {
    /// What the people of the thread read in the `error` event.
    pub const fn message(self) -> &'static str {
        match self {
            FileRefusal::TooLarge => "the file is too large to keep",
            FileRefusal::JobLimit => {
                "this job has reached its limit of files, so the file is not kept"
            }
            FileRefusal::NotKept => "the file could not be kept",
        }
    }
}

/// One thing an agent told us, already stripped of protocol framing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentUpdate {
    /// A task state change.
    Status {
        /// The new state.
        state: AgentTaskState,
        /// Human readable detail (the agent's status message).
        detail: Option<String>,
        /// The access tier the agent says it works under (`access-tier/v1`, ADR 0061): the echo in
        /// the task's metadata, carried by the first status after the agent said it and by a
        /// status after it changed. Logged on the `agent_status`, never compared with the ask.
        tier: Option<AccessTier>,
        /// The network tier the agent says it works under (`network-tier/v1`, ADR 0062), as for
        /// `tier`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        network_tier: Option<crate::NetworkTier>,
    },
    /// The model answered busy and the agent waits for it (HTTP 429, a wait asked for): the run
    /// goes on by itself once the wait is over. It is logged as a `run_limited` event with the action
    /// `waiting` and moves nothing else. The agent says it on its working status, and says it once
    /// for each turn here, whatever the number of attempts.
    ModelBusy {
        /// The wait the model asked for, in whole seconds, when the agent reported one (at most a
        /// day).
        retry_after_secs: Option<u32>,
    },
    /// A limit of the shared project stopped the run (`adam.wait` of its status message). It comes right before the
    /// `input-required` status of the same task, whose words say it to people, and writes nothing in the log.
    ProjectStopped {
        /// Which limit it was.
        why: crate::ProjectStop,
    },
    /// A safety check of the agent's host stopped the run. It comes right before the `canceled` status
    /// of the same task, is logged as a `run_limited` event with the action `stopped`, and moves
    /// nothing else: the status that follows ends the run.
    SafetyStopped {
        /// Which check it was.
        check: SafetyCheck,
    },
    /// A produced artifact (a branch, a PR URL, a patch, …).
    Artifact {
        /// Artifact name.
        name: String,
        /// Media type of the payload.
        mime_type: Option<String>,
        /// Where the artifact lives.
        uri: Option<String>,
        /// Inline text content.
        text: Option<String>,
    },
    /// A file the agent handed over, with its bytes (an A2A `raw` part, or a `url` part the worker
    /// fetched: ADR 0032). It is what an adapter reports; **the worker keeps it and replaces it
    /// with [`AgentUpdate::FileKept`] or [`AgentUpdate::FileRefused`] before the core sees it**, so
    /// the bytes never reach the log. A core that is handed one anyway has no store to put it in:
    /// it logs the file as refused ([`FileRefusal::NotKept`]).
    File {
        /// The artifact's name.
        name: String,
        /// The media type the agent declared, if it did.
        media_type: Option<String>,
        /// The file's name, if the agent gave one.
        filename: Option<String>,
        /// The content.
        bytes: Vec<u8>,
    },
    /// A file the agent put in the bucket itself, by a presigned URL the thread tools gave it
    /// (`uploads/v1`, ADR 0058), and names by the **upload id** it was given: no bytes. It is what
    /// an adapter reports; **the worker checks the id and the object and replaces it with
    /// [`AgentUpdate::FileKept`] or [`AgentUpdate::FileRefused`] before the core sees it**, so the
    /// id (a capability for its minutes, not a secret of the log) never reaches the log. A core that
    /// is handed one anyway has checked nothing: it logs the file as refused
    /// ([`FileRefusal::NotKept`]).
    FileUploaded {
        /// The artifact's name.
        name: String,
        /// The media type the agent declared on the part, if it did.
        media_type: Option<String>,
        /// The file's name, if the agent gave one.
        filename: Option<String>,
        /// The upload id, as `request_upload` gave it.
        upload_id: String,
    },
    /// A file the worker put into the artifact store (ADR 0032): logged as an artifact that holds
    /// the reference.
    FileKept {
        /// The artifact's name.
        name: String,
        /// The media type the worker sniffed.
        mime_type: String,
        /// Where the file is.
        file: FileRef,
    },
    /// A file the worker did not keep: logged as an artifact without a file, and an error that says
    /// why. The turn goes on.
    FileRefused {
        /// The artifact's name.
        name: String,
        /// The media type the agent declared, if it did.
        mime_type: Option<String>,
        /// Why.
        reason: FileRefusal,
    },
    /// A message from the agent.
    Message {
        /// Stable id; a later message with the same id replaces a partial one.
        message_id: String,
        /// Message text.
        text: String,
        /// `false` for a streamed partial.
        is_final: bool,
        /// What the words are for in the turn, when the agent's protocol says (ADR 0031): from
        /// the status they were stated on. `None` for a plain A2A `Message`.
        purpose: Option<MessagePurpose>,
    },
    /// The beginning of a reply the agent was still writing (`text-stream/v1`) when its task was
    /// cancelled: it never states the whole text, so the dispatcher that read the pieces hands the
    /// words over right before the `canceled` status. The core logs them as an `agent_message` marked
    /// [`stopped`](crate::AgentMessageData::stopped). No adapter sends it.
    Stopped {
        /// The stream's id: the id of the live message the screen showed.
        message_id: String,
        /// The words so far.
        text: String,
    },
    /// What the agent's model thought before one of its turns (ADR 0044, a `text-stream/v1`
    /// stream marked `kind: "reasoning"`), whole: the adapter collected the chunks. The core logs it
    /// as an `agent_reasoning`, bounded again ([`bound_reasoning`](crate::bound_reasoning)). It is not
    /// the agent's words: it never counts as a message, an answer or a summary.
    Reasoning {
        /// The reasoning stream's id: the id of the live reasoning the screen showed.
        message_id: String,
        /// The reasoning.
        text: String,
        /// The text is not the whole of it: a piece was lost, the agent gave up, or the adapter cut it.
        truncated: bool,
    },
    /// An A2UI payload the agent sent, already through the envelope check
    /// ([`check_operations`](crate::check_operations)).
    Ui {
        /// The A2UI messages, as sent.
        operations: Vec<serde_json::Value>,
    },
    /// An A2UI payload the agent sent that failed the envelope check. It is recorded as an
    /// error and never passed on; the rest of the turn goes on.
    UiRejected {
        /// The rule it broke, worded for the people who see the thread.
        reason: String,
    },
    /// A step of the agent's work (`steps/v1`, ADR 0025). The adapter has made its ids unique
    /// within the thread; the core sanitizes it again and coalesces it
    /// ([`record_step`](crate::record_step)).
    Step(StepReport),
    /// The tokens of one model call, or a task's totals (`usage/v1`, ADR 0056), through the
    /// adapter's check ([`UsageCall::parse`](crate::UsageCall::parse)). The core checks it again and
    /// logs it as a `model_usage` or a `model_usage_total`; it moves no state.
    Usage(UsageUpdate),
    /// A `usage/v1` report that broke the contract: never logged and never a task failure. The
    /// application counts it (the dispatcher does not hand it to the core; a core that is handed
    /// one changes nothing).
    UsageRejected(UsageInvalid),
    /// An `access-tier/v1` echo that is not one of the four words: never logged and never a task
    /// failure. The application counts it (the dispatcher does not hand it to the core; a core
    /// that is handed one changes nothing).
    TierRejected,
    /// A `network-tier/v1` echo that is not one of the three words (ADR 0062), as for
    /// [`AgentUpdate::TierRejected`].
    NetworkTierRejected,
    /// What the agent said about its sessions (`child-sessions/v1`, ADR 0072): the sessions object
    /// of a parent task, a status event, or the session a round task belongs to. The dispatcher
    /// intercepts it and the application acts on it; a core that is handed one changes nothing.
    ChildSessions(SessionNews),
    /// A `child-sessions/v1` report that broke the contract: never logged and never a task
    /// failure. The application counts it (the dispatcher does not hand it to the core; a core
    /// that is handed one changes nothing). The text says why, with no value from the report.
    ChildSessionsRejected(String),
    /// An agent asked the client to draw a trusted component (`trusted-components/v1`, ADR 0083),
    /// through the adapter's strict read. The core checks it again and logs it as a
    /// `trusted_request`; it moves nothing. An adapter drops a request for a component the card
    /// did not offer.
    TrustedRequest(TrustedRequestData),
    /// An agent paused with a question set (`questions/v1`, ADR 0129), through the adapter's read
    /// ([`QuestionsAskedData::from_value`]). The core checks it again and logs it as
    /// `questions_asked`; it moves nothing (the status that follows blocks the thread).
    QuestionsAsked(QuestionsAskedData),
    /// An agent holds a tool call until the person decides (`approvals/v1`, ADR 0135), through the
    /// adapter's read ([`ToolApprovalAsked::from_value`]). The core checks it again and logs it as
    /// `tool_approval_asked`; it moves nothing (the status that follows blocks the thread). The
    /// adapter's key is `a2a:<run>:approval:<call_id>`, so a resubscribe logs the ask once.
    ToolApprovalAsked(ToolApprovalAsked),
}
