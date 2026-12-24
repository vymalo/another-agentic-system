//! What a limit does to a run that is already accepted (`docs/api/limits.md`): a run **deferred** to the
//! turn of its window (`onExceed: pause`), and a run **stopped** mid-run because a limit was crossed.
//!
//! Both are decided here, in the pure core. The application reads the meters and tells the core what it read
//! ([`RunTerms`] with a message, [`StopFacts`] at a safe point); the core decides, records the reason in the log
//! ([`RunLimitedData`]) and asks for what follows (hold the delegation, or cancel the task).

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::SafetyCheck;

/// What the limit did to the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunLimitAction {
    /// The run was accepted and will start at [`RunLimitedData::until`], when the window turns.
    Deferred,
    /// The run crossed the limit and was stopped at the next safe point.
    Stopped,
    /// The run is working and waits in the model's queue: the model answered busy (HTTP 429, a wait
    /// asked for), and the agent tries again after it. Nothing is held and nothing stops: the run
    /// goes on by itself. [`RunLimitedData::code`] and [`RunLimitedData::limit`] are `model_busy`,
    /// the counts are 0 and [`RunLimitedData::retry_after_secs`] is the wait the agent reports.
    Waiting,
}

/// `data` of a `run_limited` event: which limit held the run, how far the person was, and when it turns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunLimitedData {
    /// What the limit did.
    pub action: RunLimitAction,
    /// The problem code a refusal of the same limit carries: `over_limit` or `allowance_spent`;
    /// [`SAFETY_STOP`] for a run a safety check stopped.
    pub code: String,
    /// The name of the limit, as `over_limit` names it (`tokens_per_month`, `messages_per_minute`).
    pub limit: String,
    /// What the person had used.
    pub in_use: u64,
    /// What the rule allows.
    pub max: u64,
    /// For `deferred`, when the run starts; for `stopped`, when the window turns, so when the person may
    /// send again. Absent when no moment is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Timestamp>,
    /// For `waiting`: the seconds the model asked the agent to wait, as the agent reported them,
    /// when it did. The log has no clock of its own, so the moment is the event's time plus these
    /// seconds, which the projection says as `until`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_secs: Option<u32>,
}

/// The code of a run that a safety check of the agent's host stopped. The limit name is the check's word.
pub const SAFETY_STOP: &str = "safety_stop";

/// The code and the limit name of a wait on a busy model.
pub const MODEL_BUSY: &str = "model_busy";

impl RunLimitedData {
    /// The wait on a busy model, with the seconds the agent said, when it said.
    pub fn model_busy(retry_after_secs: Option<u32>) -> Self {
        RunLimitedData {
            action: RunLimitAction::Waiting,
            code: MODEL_BUSY.to_owned(),
            limit: MODEL_BUSY.to_owned(),
            in_use: 0,
            max: 0,
            until: None,
            retry_after_secs,
        }
    }

    /// The stop by a safety check: nobody reached a limit, so the counts are 0 and no moment is named.
    pub fn safety_stop(check: SafetyCheck) -> Self {
        RunLimitedData {
            action: RunLimitAction::Stopped,
            code: SAFETY_STOP.to_owned(),
            limit: check.as_str().to_owned(),
            in_use: 0,
            max: 0,
            until: None,
            retry_after_secs: None,
        }
    }
}

/// A run to start at `until`, because the person is over a `pause` rule now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deferral {
    /// When the window turns: the run starts then, never before.
    pub until: Timestamp,
    /// The problem code a refusal of the limit would carry.
    pub code: String,
    /// The name of the limit.
    pub limit: String,
    /// What the person had used.
    pub in_use: u64,
    /// What the rule allows.
    pub max: u64,
}

impl Deferral {
    /// The event that records it.
    pub fn event(&self) -> RunLimitedData {
        RunLimitedData {
            action: RunLimitAction::Deferred,
            code: self.code.clone(),
            limit: self.limit.clone(),
            in_use: self.in_use,
            max: self.max,
            until: Some(self.until),
            retry_after_secs: None,
        }
    }
}

/// What the application knows about the limits of the person when a message is accepted, put on the job the
/// message starts or continues. Only a deployment with a `limits` section or `signup.mode: verify` sends one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RunTerms {
    /// The person is over a `pause` rule: the run starts at the turn of the window, not now.
    pub defer: Option<Deferral>,
    /// The token allowance of the month the person has (the lowest `tokens` rule that holds for them), kept on
    /// the job so that the dispatcher can stop the job when the person's use crosses it. The dispatcher has no
    /// requester and so no roles: the cap is read when the person's message is accepted.
    pub token_cap: Option<TokenCap>,
    /// The caps the person's rules put on the sandboxes of the job (sys#1077); `None` when no sandbox rule holds.
    pub sandbox: Option<crate::SandboxCaps>,
    /// The person has not proved who they are (`signup.mode: verify`); `None` when they have, or when nobody asks.
    pub unproven: Option<Unproven>,
}

/// A person who has not proved who they are (`signup.mode: verify`, issue #295), kept on the job for the agents
/// it starts later (asked agents, team members, the verifier): the dispatcher has no requester, so what the
/// operator's hook is told is kept with it. `Debug` shows nothing of it.
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Unproven {
    /// The credential's token subject (`sub`), when it had one. **Not conversation content**: an export and a
    /// read never hold it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
}

impl std::fmt::Debug for Unproven {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Unproven").finish_non_exhaustive()
    }
}

/// The token allowance a job is held to, as the rule said when the job's message was accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenCap {
    /// The most tokens the person may use in the UTC month.
    pub max: u64,
    /// The problem code the rule gives: `allowance_spent` for `refuse`, `over_limit` for `pause`.
    pub code: String,
}

/// What the application read at a safe point of a running job: the person is at or over the allowance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopFacts {
    /// The name of the limit.
    pub limit: String,
    /// What the person had used.
    pub in_use: u64,
    /// What the rule allows.
    pub max: u64,
    /// The problem code.
    pub code: String,
    /// When the window turns.
    pub until: Option<Timestamp>,
}

impl StopFacts {
    /// The event that records it.
    pub fn event(&self) -> RunLimitedData {
        RunLimitedData {
            action: RunLimitAction::Stopped,
            code: self.code.clone(),
            limit: self.limit.clone(),
            in_use: self.in_use,
            max: self.max,
            until: self.until,
            retry_after_secs: None,
        }
    }
}

/// The message the person reads for a run held by a limit.
pub fn message(data: &RunLimitedData) -> String {
    match (data.action, data.until) {
        (RunLimitAction::Waiting, _) => match data.retry_after_secs {
            Some(secs) => format!(
                "Busy, you're in the queue: the model answers again in about {secs} seconds."
            ),
            None => "Busy, you're in the queue.".to_owned(),
        },
        (RunLimitAction::Deferred, Some(until)) => format!(
            "You are over a limit ({}): this message waits, and the run starts at {until}.",
            data.limit
        ),
        (RunLimitAction::Deferred, None) => format!(
            "You are over a limit ({}): this message waits for the limit to turn.",
            data.limit
        ),
        (RunLimitAction::Stopped, _) if data.code == SAFETY_STOP => {
            "A safety check stopped this run. You can send a new message. If this keeps happening, \
             contact the operator of this deployment."
                .to_owned()
        }
        (RunLimitAction::Stopped, Some(until)) => format!(
            "The run was stopped: you reached a limit ({}, {} of {}). You can send again at {until}.",
            data.limit, data.in_use, data.max
        ),
        (RunLimitAction::Stopped, None) => format!(
            "The run was stopped: you reached a limit ({}, {} of {}).",
            data.limit, data.in_use, data.max
        ),
    }
}
