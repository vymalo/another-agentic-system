//! The job ledger and the verification gate: the types (pure data, no I/O).
//!
//! One thread holds one job (ADR 0016). The [`Job`] is stored beside the thread state and
//! changes in the same commit; it says what the gate asks for ([`GatePolicy`], copied in when
//! the thread is created, so a configuration change never touches a running job), which attempt
//! the agent is on, what it pushed and what every check has said so far. The decisions are in
//! [`transition`](crate::transition); this module only holds the shapes, the recognition of the
//! two artifacts an agent reports and the rules that keep findings bounded (ADR 0018).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use jiff::SignedDuration;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::access_tier::AccessTier;
use crate::answer::AnswerLedger;
use crate::approvals::ApprovalLedger;
use crate::ask::Ask;
use crate::child_sessions::{ChildLedger, ObservedRound, PendingStart, SessionLedger};
use crate::description::DescriptionLedger;
use crate::edge_client::EdgeClient;
use crate::ids::{AgentId, ThreadId};
use crate::locale::LocaleHint;
use crate::mention::Mention;
use crate::pick::ModelPick;
use crate::prompt_signature::SignedPrompt;
use crate::step::StepLedger;
use crate::suggestions::SuggestionsLedger;
use crate::thread::ThreadState;
use crate::title::TitleLedger;
use crate::ui_catalog::UiCatalogLedger;
use crate::usage::UsageLedger;

/// Most findings a source keeps, and so most the rework prompt quotes (ADR 0018).
pub const MAX_FINDINGS: usize = 20;
/// Most bytes of findings a source keeps (ADR 0018).
pub const MAX_FINDINGS_BYTES: usize = 16 * 1024;
/// Most bytes of the person's messages (`Job::task`) the ledger keeps, for the rework and the
/// verifier's prompts: the first message and the newest ones (see [`add_task_message`]).
pub const MAX_TASK_BYTES: usize = 8 * 1024;
/// Most bytes of the agent's own summary of its work the ledger keeps, for the verifier's prompt.
pub const MAX_SUMMARY_BYTES: usize = 4 * 1024;
/// Attempts when nothing else is configured.
pub const DEFAULT_MAX_ATTEMPTS: u32 = 3;
/// Seconds CI may take before the thread blocks, when nothing else is configured.
pub const DEFAULT_CI_TIMEOUT_SECS: i64 = 3600;
/// Seconds the verifier may take before the thread blocks, when nothing else is configured.
pub const DEFAULT_VERIFIER_TIMEOUT_SECS: i64 = 1800;

/// Where a verdict on the agent's work comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckSource {
    /// Continuous integration on the pushed commit (reported by webhook).
    Ci,
    /// The checks the agent ran itself (its `checks` artifact).
    AgentChecks,
    /// A second agent that reviews the pushed commit.
    Verifier,
}

impl CheckSource {
    /// Every source, in the order of the enum.
    pub const ALL: [CheckSource; 3] = [
        CheckSource::Ci,
        CheckSource::AgentChecks,
        CheckSource::Verifier,
    ];

    /// The spelling configuration uses (`ORCH_GATE`, `AGENTS_FILE`, `forwardedProps`): the wire
    /// spelling of [`as_str`](Self::as_str) with dashes. Input accepts both
    /// ([`from_config_name`](Self::from_config_name)); the API only emits the wire spelling.
    pub fn config_name(self) -> &'static str {
        match self {
            CheckSource::Ci => "ci",
            CheckSource::AgentChecks => "agent-checks",
            CheckSource::Verifier => "verifier",
        }
    }

    /// The source a spelling names: the configuration spelling (`agent-checks`) or the wire
    /// spelling the API emits (`agent_checks`), so a `gate` read from `Thread.job` or a
    /// `check_result` can be sent back as a request.
    pub fn from_config_name(name: &str) -> Option<CheckSource> {
        CheckSource::ALL
            .into_iter()
            .find(|source| source.config_name() == name || source.as_str() == name)
    }

    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            CheckSource::Ci => "ci",
            CheckSource::AgentChecks => "agent_checks",
            CheckSource::Verifier => "verifier",
        }
    }

    /// A name for people, used in prompts and messages.
    pub fn label(self) -> &'static str {
        match self {
            CheckSource::Ci => "CI",
            CheckSource::AgentChecks => "the agent's own checks",
            CheckSource::Verifier => "the verifier",
        }
    }
}

/// What CI must say. `required` names the checks that count. A gate that requires CI must name at
/// least one (configuration refuses it otherwise); with none, nothing counts and the job ends
/// `Blocked` by the CI deadline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CiPolicy {
    /// The names of the checks that must pass.
    pub required: BTreeSet<String>,
    /// How long CI may take before the thread blocks (`ci_timeout`). It does not use an attempt.
    pub timeout: SignedDuration,
}

impl Default for CiPolicy {
    fn default() -> Self {
        CiPolicy {
            required: BTreeSet::new(),
            timeout: SignedDuration::from_secs(DEFAULT_CI_TIMEOUT_SECS),
        }
    }
}

/// What has to be true before a thread may be `done`. An empty `require` is no gate: the agent
/// completing is enough, exactly as before the gate existed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GatePolicy {
    /// The sources that must all pass.
    pub require: BTreeSet<CheckSource>,
    /// Attempts the agent gets, the first included (at least 1).
    pub max_attempts: u32,
    /// The rules for [`CheckSource::Ci`].
    pub ci: CiPolicy,
    /// The agent that verifies, when [`CheckSource::Verifier`] is required.
    pub verifier: Option<AgentId>,
    /// How long the verifier may take before the thread blocks.
    pub verifier_timeout: SignedDuration,
}

impl Default for GatePolicy {
    /// No gate.
    fn default() -> Self {
        GatePolicy {
            require: BTreeSet::new(),
            max_attempts: DEFAULT_MAX_ATTEMPTS,
            ci: CiPolicy::default(),
            verifier: None,
            verifier_timeout: SignedDuration::from_secs(DEFAULT_VERIFIER_TIMEOUT_SECS),
        }
    }
}

impl GatePolicy {
    /// A gate that requires `sources`, with the default attempts and timeouts.
    pub fn requiring(sources: impl IntoIterator<Item = CheckSource>) -> Self {
        GatePolicy {
            require: sources.into_iter().collect(),
            ..GatePolicy::default()
        }
    }

    /// Sets how long the verifier may take, in whole seconds (clamped to at least one).
    pub fn set_verifier_timeout_secs(&mut self, secs: i64) {
        self.verifier_timeout = SignedDuration::from_secs(secs.max(1));
    }

    /// Whether any source is required. When not, the job is never touched.
    pub fn is_active(&self) -> bool {
        !self.require.is_empty()
    }

    /// Whether `source` must pass.
    pub fn requires(&self, source: CheckSource) -> bool {
        self.require.contains(&source)
    }

    /// The attempts the agent gets: `max_attempts`, but never fewer than one.
    pub fn max(&self) -> u32 {
        self.max_attempts.max(1)
    }
}

/// The commit an agent pushed: what CI runs on and the verifier reviews.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushedRef {
    /// The repository as [`repo_key`] normalises it: `host/owner/name`, lower case.
    pub repository: String,
    /// The branch.
    pub branch: String,
    /// The full commit hash, lower case.
    pub commit: String,
}

/// Whether an agent that finished gave an answer rather than work to verify, so that the
/// gate does not apply (ADR 0018, 2026-10-04 and 2026-10-07: only pushed work is verified).
///
/// `pushed`: the job holds a usable `branch` artifact in this attempt. `branch_refused`: the
/// agent sent one the gate could not use ([`Job::branch_problem`]), which is a failed push.
/// `earlier_push`: an earlier attempt of the job pushed a usable commit ([`Job::earlier_push`]),
/// which the rework exists for: the pushed branch is still the work, so finishing the rework with
/// nothing new pushed is no answer. Whatever else the agent reported, its own checks included,
/// does not matter: with no pushed commit they are about a tree nobody pushed.
///
/// The one rule of the core (`verify`) and of the AG-UI projection, which must not say a job is
/// being verified when it is not.
#[must_use]
pub const fn is_answer(pushed: bool, branch_refused: bool, earlier_push: bool) -> bool {
    !pushed && !branch_refused && !earlier_push
}

/// What a check said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    /// Not answered yet.
    Pending,
    /// Passed.
    Passed,
    /// Failed.
    Failed,
}

/// One answer of one source, for one attempt. It is the payload of a `check_result` event and
/// the entry the ledger keeps; the ledger may hold several entries per source (one per CI check
/// name), the log carries the source's verdict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    /// Who answered.
    pub source: CheckSource,
    /// The CI check this is, for a CI entry of the ledger.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The attempt it belongs to (from 1).
    pub attempt: u32,
    /// The commit it was about, when the source named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// The answer.
    pub status: CheckStatus,
    /// A one-line summary from the source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Set on a `check_result` event that arrived for a verification that is no longer the
    /// current one (or a second time): it is in the log for the record and decided nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stale: bool,
    /// What is wrong, at most [`MAX_FINDINGS`] items and [`MAX_FINDINGS_BYTES`] bytes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<String>,
}

/// Why a thread that was being verified waits for the user. A user message clears it and
/// re-delegates without using an attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hold {
    /// CI did not report within [`CiPolicy::timeout`].
    CiTimeout,
    /// The verifier did not answer within [`GatePolicy::verifier_timeout`].
    VerifierTimeout,
    /// The verifier could not be reached (its delivery was dead-lettered).
    VerifierFailed,
}

impl Hold {
    /// The wire spelling; `ci_timeout` is the interrupt reason of the projection.
    pub fn as_str(self) -> &'static str {
        match self {
            Hold::CiTimeout => "ci_timeout",
            Hold::VerifierTimeout => "verifier_timeout",
            Hold::VerifierFailed => "verifier_failed",
        }
    }
}

/// The ledger of a thread's job. `Job::default()` (and the database default `{}`) is a job with
/// no gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Job {
    /// Which job of the thread this is, from 1 (ADR 0020: a thread is a conversation, and a
    /// message on a finished thread starts the next job). A ledger stored before the field
    /// existed is job 1. Only the current job is stored; the log keeps the rest, marked by
    /// `job_started` events.
    pub number: u32,
    /// The policy this job runs under. The thread's: every job of a thread runs under the gate
    /// it was created with.
    pub gate: GatePolicy,
    /// The attempt the agent is on, from 1; never above `gate.max()`.
    pub attempt: u32,
    /// How many verifications have started **on the thread**, never reset by a new job
    /// ([`Job::next`]). A report or timer of an earlier one is stale even when the attempt is
    /// the same (a user message abandons a verification without using an attempt, and the
    /// attempt of a new job starts again at 1).
    pub verification: u32,
    /// The person's messages of this job, in the order they wrote them, for the prompts the core
    /// writes (the rework and the verifier's): the first message, then each later one after a
    /// line `[next message]`, the newest last. Capped at [`MAX_TASK_BYTES`] by keeping the first
    /// message and the newest ones (the middle goes behind a line `[… earlier messages omitted
    /// …]`, and a message that had to be cut ends in `[cut]`); see [`add_task_message`]. Only
    /// kept under an active gate (a job with no gate never has one).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// Why the last `branch` artifact of the agent could not be used, when it could not and no
    /// earlier one had been: a source with no pushed commit reports this instead of "no pushed
    /// commit". Cleared by a usable `branch` artifact and by a rework.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch_problem: Option<String>,
    /// What the agent said about its work in this attempt (its last final message, or the text
    /// of its `completed`), kept (capped) for the verifier's prompt as untrusted data. Only kept
    /// under a gate that requires the verifier; a rework forgets it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// The commit the agent pushed, once it said so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pushed: Option<PushedRef>,
    /// The last commit an **earlier attempt** of this job pushed (a usable `branch` artifact): kept
    /// when a rework forgets [`Job::pushed`]. While it is set, the job's work is on a pushed
    /// branch, so a rework that reports no new push still fails with "no pushed commit" (ADR 0018,
    /// 2026-10-07). A job that never pushed a usable commit (an attempt whose `branch` artifact
    /// could not be used, and was reworked for it) has none: once told, the agent may conclude it
    /// has nothing to push, which is an answer. A ledger stored before the field existed has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earlier_push: Option<PushedRef>,
    /// What the sources said in this attempt.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub results: Vec<CheckResult>,
    /// Why the thread waits, when verification could not finish.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold: Option<Hold>,
    /// The UI catalogs the thread's screens sent, and which is current (ADR 0023). Belongs to the
    /// conversation, not to a job: a new job keeps it ([`Job::next`]). A ledger stored before the
    /// field existed has none.
    #[serde(skip_serializing_if = "UiCatalogLedger::is_empty")]
    pub catalog: UiCatalogLedger,
    /// The steps the agent reported in this job (ADR 0025): which are open and how many were
    /// logged, so that the log stays bounded. Belongs to the job: [`Job::next`] forgets it. A
    /// ledger stored before the field existed has none.
    #[serde(skip_serializing_if = "StepLedger::is_empty")]
    pub steps: StepLedger,
    /// The answer the agent's current turn announced with `turn_output`, if it did (ADR 0031):
    /// from then on nothing else it says in the turn is the answer. A turn is over when the
    /// person writes or acts again, or the gate sends the agent back; [`Job::next`] forgets it.
    /// A ledger stored before the field existed has none.
    #[serde(skip_serializing_if = "AnswerLedger::is_empty")]
    pub answer: AnswerLedger,
    /// Whose words the thread's title is (a person's rename is never replaced). Belongs to the
    /// conversation, not to a job: a new job keeps it ([`Job::next`]). A ledger stored before the
    /// field existed has the first message's words, which is what its thread has.
    #[serde(skip_serializing_if = "TitleLedger::is_empty")]
    pub title: TitleLedger,
    /// Whose words the thread's description is, and which job asked for it last (ADR 0035): a
    /// person's edit is never replaced, and a job asks at most once. Belongs to the conversation,
    /// not to a job: a new job keeps it ([`Job::next`]). A ledger stored before the field existed
    /// has no description, which is what its thread has.
    #[serde(skip_serializing_if = "DescriptionLedger::is_empty")]
    pub description: DescriptionLedger,
    /// Which job last asked the model for suggestions (ADR 0035, amended 2026-11-28): a job asks
    /// at most once, and the next job asks again. Belongs to the conversation in the ledger, but
    /// is per job in what it means; a fork starts with none ([`SuggestionsLedger::inherited`]).
    /// A ledger stored before the field existed has none.
    #[serde(skip_serializing_if = "SuggestionsLedger::is_empty")]
    pub suggestions: SuggestionsLedger,
    /// The MCP servers attached to the thread (ADR 0024): their ids, sorted and unique, at most
    /// [`MAX_ATTACHED_SERVERS`](crate::MAX_ATTACHED_SERVERS). Belongs to the conversation, not to
    /// a job: a new job keeps it ([`Job::next`]) until a person detaches a server. A ledger stored
    /// before the field existed has none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<String>,
    /// The thread's memory switch (ADR 0091): whether the thread's main agent may use the notes of the person, when
    /// the person's grant allows it too. Off by default, and belongs to the conversation, not to a job: a new job keeps
    /// it ([`Job::next`]). A ledger stored before the field existed says off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub memory: bool,
    /// Whether somebody other than the person has written in the conversation: a delivery of a GitHub App (a review
    /// that woke the person's own thread too), or the thread this one was forked or opened from had one. Never
    /// unset: the words stay in the agent's context. The person's stamp is not sent from such a thread. Belongs to the
    /// conversation, not to a job: a new job keeps it ([`Job::next`]). A ledger stored before the field existed says no.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outside_words: bool,
    /// The builds of the agents this thread's jobs worked with, as their live cards said when the
    /// orchestrator was about to give them work (ADR 0053): one entry per agent and per change of
    /// what its card says, in the order seen, at most [`MAX_BUILDS`](crate::MAX_BUILDS). Belongs
    /// to the conversation, not to a job: a new job keeps it ([`Job::next`]). A ledger stored
    /// before the field existed has none, and a thread export says `unknown` for it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub builds: Vec<crate::AgentBuild>,
    /// The person's signed prompt of the thread's **latest message** (ADR 0087, the owner's decision
    /// of 2026-12-03), byte for byte: what a send the orchestrator starts itself (an ask, a
    /// verification) forwards, so that the model gateway can attribute its model calls to the
    /// person who wrote the message. Every message replaces it, with `None` when it carried none, so
    /// that an old envelope is never forwarded for a newer unsigned message. A new job starts with
    /// none and takes its first message's ([`Job::next`]). Like
    /// [`Job::after_stop_signed_prompt`] it is **not** conversation content: the thread export takes
    /// it out, and `Debug` shows its length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_prompt: Option<SignedPrompt>,
    /// The text the thread's **next** job starts with, once a person has sent a message with
    /// "Stop & send" while this job ran (ADR 0036). A job that has it is **stopping**: the cancel
    /// of its task is on its way, it is still `queued` or `working` (stopping is not a state),
    /// and when its task ends the next job starts with this text, with no gate, no verification
    /// and no rework for this one. Messages sent meanwhile are joined to it after a blank line
    /// (at most [`MAX_AFTER_STOP_BYTES`] bytes). [`Job::next`] clears it; a ledger stored before
    /// the field existed has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_stop: Option<String>,
    /// The person's prompt signature of the text [`Job::after_stop`] holds (ADR 0087, ADR 0036),
    /// byte for byte: set only while the held text is **one** signed message, because a signature
    /// covers one message and never a joined text (a second message is refused while either is
    /// signed, [`TransitionError::StopPending`](crate::TransitionError::StopPending)). It goes to
    /// the next job's delegation, or to the steer of a stop the agent refuses, and is cleared with
    /// the text. It is here, and not only in an outbox row, so that it is saved with the text under
    /// the same version check and survives a restart with it. It is **not** conversation content:
    /// the thread export takes it out, and `Debug` shows its length. A ledger stored before the
    /// field existed has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_stop_signed_prompt: Option<SignedPrompt>,
    /// The client the token of the message [`Job::after_stop`] holds was issued to (`azp`, ADR
    /// 0087), held with it exactly as the envelope is and for the same reason: the next job's
    /// statement must name the same client. **Not conversation content**: the thread export takes
    /// it out, and `Debug` is the derived one (a client id is not a secret). A ledger stored before
    /// the field existed has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_stop_client: Option<String>,
    /// The credential's token subject of the message [`Job::after_stop`] holds (`sub`, ADR 0087,
    /// ANR-1429), held with it exactly as the envelope is and for the same reason: the next job's
    /// statement must name the same subject, and never the owner key. **Not conversation content**:
    /// the thread export takes it out, and `Debug` shows its length. A ledger stored before the
    /// field existed has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_stop_subject: Option<String>,
    /// The client the edge stamped on the request of the message that started this job, or that
    /// this job last delegated (an answer to a blocked job, a message during verification): its
    /// kind and its device ([`EdgeClient`]). `None` for a message that did not come through the
    /// edge. The job's usage is counted under its kind (the `clientKind` of the usage events).
    /// The device is personal data: it is kept here and nowhere else ([`crate::EdgeClient`]), and
    /// the thread export takes it out. Belongs to the job: [`Job::next`] forgets it. A ledger stored
    /// before the field existed has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge_client: Option<EdgeClient>,
    /// The client the edge stamped on the request that created the thread (its first message),
    /// as for [`Job::edge_client`]. Belongs to the conversation: [`Job::next`] keeps it, and a fork
    /// has the one of the request that made it. A ledger stored before the field existed has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_edge_client: Option<EdgeClient>,
    /// The client of the message [`Job::after_stop`] holds (the newest one held), which becomes
    /// the next job's [`Job::edge_client`]. Cleared with the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_stop_edge_client: Option<EdgeClient>,
    /// The agents the person's messages of **this job** mentioned (ADR 0026, `mentions/v1`): the
    /// agents the addressed agent may ask in this job. The union of the mentions of every message
    /// that reached the job (the first, those sent while it ran, an answer to a blocked job);
    /// [`Job::next`] starts the next job with the mentions of its own first message only. A ledger
    /// stored before the field existed has none.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub mentioned: BTreeSet<AgentId>,
    /// The cap of the person's role on each agent of [`Job::mentioned`] that has one (ADR 0061,
    /// `max_tier`): what an ask of that agent is sent under at most. The lowest cap any message
    /// that mentioned the agent pinned on the mention ([`Mention::tier_cap`](crate::Mention)); an
    /// agent with no entry has no cap. A ledger stored before the field existed has none: a job
    /// begun before the upgrade that still runs sends its asks uncapped (a known limit of the
    /// upgrade, for the length of that job).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mentioned_caps: BTreeMap<AgentId, AccessTier>,
    /// The mentions of the text [`Job::after_stop`] holds, as they stand **in that text** (each
    /// message of it is joined behind the earlier ones, so its offsets are moved by the length of
    /// what is in front of it): at most [`MAX_MENTIONS`](crate::MAX_MENTIONS), the first ones, so
    /// that what the next job's agent is sent stays bounded. Cleared with it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub after_stop_mentions: Vec<Mention>,
    /// The access tier the next job starts with (ADR 0061): the tier of the newest message that
    /// named one among those [`Job::after_stop`] holds, as for a task (the newest message wins, a
    /// message that names none leaves it). Cleared with it. A ledger stored before the field
    /// existed has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_stop_tier: Option<AccessTier>,
    /// The cap of the person's role that goes with [`Job::after_stop_tier`] when no tier could be
    /// decided for the newest message that held (see [`Job::tier_cap`]). Cleared with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_stop_tier_cap: Option<AccessTier>,
    /// The network tier the next job starts with, or the cap to keep (ADR 0062), as for
    /// [`Job::after_stop_tier`]. Cleared with it.
    #[serde(default, skip_serializing_if = "crate::NetworkPin::is_empty")]
    pub after_stop_network: crate::NetworkPin,
    /// The interface locale of the newest message that named one among those [`Job::after_stop`]
    /// holds (ADR 0085): the next job's first delegation is sent with it. A message that names none
    /// leaves it, as a tier does. Cleared with the text. A ledger stored before the field existed
    /// has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_stop_locale: Option<LocaleHint>,
    /// The model and reasoning effort of the newest message that named one among those
    /// [`Job::after_stop`] holds (ADR 0086), as for the locale. Cleared with the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_stop_pick: Option<ModelPick>,
    /// The access tier the newest message of the person was sent under (ADR 0061), named or not:
    /// what the job is working under. The orchestrator's own messages on the thread's behalf, a
    /// gate's rework and the delegation of an A2UI action, are sent under it, so that an agent
    /// never works on them at its own default when the person chose something narrower. Belongs
    /// to the job: [`Job::next`] forgets it, and the message that starts the next job sets it. A
    /// ledger stored before the field existed has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<AccessTier>,
    /// The cap of the person's role (`max_tier`, ADR 0061) on the agent, kept **when the newest
    /// message could not be given a tier** because the agent's card offered none at the time
    /// ([`Job::tier`] is `None`). It is what the orchestrator's own messages on the thread's behalf
    /// (a rework, a held Stop & send text, a steer that became a delegation, the action of a
    /// surface) are sent under at most: the dispatcher reads the live card when it sends, and an
    /// agent that has since started to offer tiers is given the highest one within the cap, never
    /// its own default. `None` for a person with no cap and in a ledger stored before the field
    /// existed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier_cap: Option<AccessTier>,
    /// The network tier, or the cap to keep (ADR 0062), as for the access tier.
    #[serde(default, skip_serializing_if = "crate::NetworkPin::is_empty")]
    pub network: crate::NetworkPin,
    /// The model and reasoning effort of the newest message of this job that named one (ADR 0086), as resolved with the
    /// thread's default. What the orchestrator sends on the person's behalf is sent with it, so that a rework does not
    /// run on another model. An own model (`own.`) is paid with the person's key and only their message carries the
    /// signature for that, so such a send stops instead (ADR 0137). Belongs to the job: [`Job::next`] forgets it. A
    /// ledger stored before the field existed has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<ModelPick>,
    /// The agents the job's agents asked (ADR 0026, `ask_agent`): who asked whom, and how each ask
    /// stands, in the order they were accepted. Belongs to the job: [`Job::next`] forgets it, and no
    /// ask runs once the job's task has ended (see [`crate::ask`]). A ledger stored before the
    /// field existed has none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<Ask>,
    /// How many model calls this job logged (`usage/v1`, ADR 0056) and how many it dropped past
    /// [`MAX_USAGE_CALLS_PER_JOB`](crate::MAX_USAGE_CALLS_PER_JOB). Belongs to the job:
    /// [`Job::next`] forgets it. A ledger stored before the field existed has none.
    #[serde(skip_serializing_if = "UsageLedger::is_empty")]
    pub usage: UsageLedger,
    /// The child sessions this thread has noted (`child-sessions/v1`, ADR 0072): what makes the
    /// parent's `child_session_*` events once each. Belongs to the conversation: [`Job::next`]
    /// keeps it. A ledger stored before the field existed has none.
    #[serde(skip_serializing_if = "SessionLedger::is_empty")]
    pub sessions: SessionLedger,
    /// The sessions a person asked this thread to start whose outcome is not known yet (ADR 0072,
    /// S3), at most [`MAX_PENDING_STARTS`](crate::MAX_PENDING_STARTS). Belongs to the
    /// conversation: [`Job::next`] keeps it. A ledger stored before the field existed has none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub session_starts: Vec<PendingStart>,
    /// What this thread knows of its session when it is a child thread (ADR 0072); `None` for any
    /// other. Belongs to the conversation: [`Job::next`] keeps it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub child: Option<ChildLedger>,
    /// The agent the thread's messages are **sent to**, when it is not the agent the thread is
    /// aimed at: the person's own agent the platform made for them (ANR-1061, ADR 0103), recorded
    /// when the thread's first message provisioned it. `None` is the thread's own agent, so a
    /// thread that began before provisioning was on keeps the agent (and the A2A context) it has.
    /// Belongs to the conversation: [`Job::next`] keeps it. A ledger stored before the field
    /// existed has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route: Option<AgentId>,
    /// The round of its session that this job follows without having sent it (ADR 0072). Belongs
    /// to the job: [`Job::next`] forgets it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observed: Option<ObservedRound>,
    /// The tool call the agent holds for the person's yes, and the last one answered
    /// (`approvals/v1`, ADR 0135). Belongs to the job: [`Job::next`] forgets it. A ledger stored
    /// before the field existed has none.
    #[serde(skip_serializing_if = "ApprovalLedger::is_empty")]
    pub approval: ApprovalLedger,
    /// When the job starts, if a limit deferred it (`onExceed: pause`, `docs/api/limits.md`): the dispatcher
    /// holds the job's delegation until then. Belongs to the job: [`Job::next`] forgets it. A ledger stored
    /// before the field existed has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deferred_until: Option<jiff::Timestamp>,
    /// The token allowance of the month this job is held to, read when the person's last message was accepted:
    /// the dispatcher stops the job at a safe point once the person's use reaches it. Belongs to the
    /// conversation: [`Job::next`] keeps it, so a job a Stop & send starts is held to it too, and every
    /// message the application accepts under a `limits` section sets it again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_cap: Option<crate::TokenCap>,
    /// The caps on the sandboxes of the agents this job starts later (asked agents, team members, the verifier),
    /// from the rules that held when its message was accepted (sys#1077). Belongs to the conversation, as
    /// [`token_cap`](Self::token_cap) does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sandbox_caps: Option<crate::SandboxCaps>,
    /// Set while the person has not proved who they are (`signup.mode: verify`, issue #295): the agents this job
    /// starts later are checked against it. Read when the message was accepted. Belongs to the conversation, as
    /// [`sandbox_caps`](Self::sandbox_caps) does. A ledger stored before the field existed has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unproven: Option<crate::Unproven>,
    /// Whether a limit stopped this job mid-run: the stop is asked once, however many safe points follow.
    /// Belongs to the job: [`Job::next`] forgets it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub limit_stopped: bool,
    /// Whether the gate of this job ends at `idle` when it passes, and not at `done` (the owner's
    /// decision of 2026-12-18, Q186): set when an idle team pushed work and the gate started, cleared
    /// by an agent's own completion. Belongs to the job: [`Job::next`] forgets it. A ledger stored
    /// before the field existed has it off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rests_idle: bool,
    /// Who the agent answers and who waits, in a chat of a shared project (ADR 0139); `None` in any other thread.
    /// Belongs to the conversation: [`Job::next`] keeps it. A ledger stored before the field existed has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<Box<crate::ProjectChat>>,
}

/// Why a job on a person's own model stops where the orchestrator would have had to send the next step itself: the
/// gateway spends a person's key only on a run that carries their signature, which only their message has (ADR 0137).
pub const OWN_MODEL_NEEDS_MESSAGE: &str = "your own model needs a new message from you to continue";

/// Why a schedule or a GitHub comment does not run on a person's own model: nothing of theirs signs it (ADR 0137).
pub const OWN_MODEL_UNATTENDED: &str = "own models work only in messages you send yourself; choose another model for this schedule or thread";

/// The most bytes of text a stopping job holds for the next one ([`Job::after_stop`]): the
/// messages sent after Stop & send, joined. A message that would take it over is refused
/// ([`TransitionError::TextTooLong`](crate::TransitionError::TextTooLong)).
pub const MAX_AFTER_STOP_BYTES: usize = 64 * 1024;

fn is_first_job(number: &u32) -> bool {
    *number == 1
}

impl Default for Job {
    fn default() -> Self {
        Job {
            number: 1,
            outside_words: false,
            gate: GatePolicy::default(),
            attempt: 1,
            verification: 0,
            task: None,
            branch_problem: None,
            summary: None,
            pushed: None,
            earlier_push: None,
            results: Vec::new(),
            hold: None,
            catalog: UiCatalogLedger::default(),
            steps: StepLedger::default(),
            answer: AnswerLedger::default(),
            title: TitleLedger::default(),
            description: DescriptionLedger::default(),
            suggestions: SuggestionsLedger::default(),
            tools: Vec::new(),
            memory: false,
            builds: Vec::new(),
            signed_prompt: None,
            after_stop: None,
            after_stop_signed_prompt: None,
            after_stop_client: None,
            after_stop_subject: None,
            edge_client: None,
            thread_edge_client: None,
            after_stop_edge_client: None,
            mentioned: BTreeSet::new(),
            mentioned_caps: BTreeMap::new(),
            after_stop_mentions: Vec::new(),
            after_stop_tier: None,
            after_stop_tier_cap: None,
            after_stop_network: crate::NetworkPin::default(),
            after_stop_locale: None,
            after_stop_pick: None,
            tier: None,
            tier_cap: None,
            network: crate::NetworkPin::default(),
            pick: None,
            asks: Vec::new(),
            usage: UsageLedger::default(),
            sessions: SessionLedger::default(),
            session_starts: Vec::new(),
            child: None,
            route: None,
            observed: None,
            approval: ApprovalLedger::default(),
            deferred_until: None,
            token_cap: None,
            sandbox_caps: None,
            unproven: None,
            limit_stopped: false,
            rests_idle: false,
            project: None,
        }
    }
}

impl Job {
    /// A job under `gate`.
    pub fn with_gate(gate: GatePolicy) -> Self {
        Job {
            gate,
            ..Job::default()
        }
    }

    /// Whether the job runs on a person's own model ([`Job::pick`]).
    pub fn on_own_model(&self) -> bool {
        self.pick
            .as_ref()
            .and_then(|pick| pick.model.as_ref())
            .is_some_and(|model| crate::model_key::is_own_model(model.as_str()))
    }

    /// Records that a message of the job mentioned `mentions` (ADR 0026): the agents may be asked
    /// from now on ([`Job::mentioned`]), each under the lowest cap that any message pinned for it
    /// ([`Job::mentioned_caps`], ADR 0061).
    pub fn note_mentions(&mut self, mentions: &[crate::Mention]) {
        for mention in mentions {
            self.mentioned.insert(mention.agent_id.clone());
            if let Some(cap) = mention.tier_cap {
                self.mentioned_caps
                    .entry(mention.agent_id.clone())
                    .and_modify(|held| *held = (*held).min(cap))
                    .or_insert(cap);
            }
        }
    }

    /// The job that follows this one on the same thread (ADR 0020): the next number, the same
    /// gate, the same UI catalogs (`catalog`), the same attached servers (`tools`) and the same agent
    /// builds (`builds`), attempt 1
    /// and an empty ledger (`task`,
    /// `pushed`, `results`, `summary`, `hold`, `branch_problem`, `steps`).
    ///
    /// `verification` is **kept**: it counts the verifications of the thread, so a timer, a
    /// verdict or a `verify` row of an earlier job names a verification the new job has not
    /// reached and is stale by the comparison the core already makes.
    ///
    /// `after_stop` is **cleared**, and its signature with it: it is the text this job exists to
    /// start, and the job it started has it as its first message (ADR 0036).
    ///
    /// `asks` is **forgotten**: no ask outlives its job's task ([`crate::ask`]), so a new job
    /// starts with none and numbers its own from 1.
    ///
    /// `sessions` and `child` are **kept** (they belong to the conversation); `observed` is
    /// **forgotten** (it is the round this job follows, ADR 0072). `suggestions` is **kept**
    /// because it names the job that asked: the new number is not that job, so the next job asks
    /// the model again (ADR 0035, amended 2026-11-28).
    #[must_use]
    pub fn next(&self) -> Job {
        Job {
            number: self.number.saturating_add(1),
            gate: self.gate.clone(),
            verification: self.verification,
            catalog: self.catalog.clone(),
            title: self.title,
            description: self.description,
            suggestions: self.suggestions,
            tools: self.tools.clone(),
            memory: self.memory,
            outside_words: self.outside_words,
            builds: self.builds.clone(),
            sessions: self.sessions.clone(),
            session_starts: self.session_starts.clone(),
            child: self.child.clone(),
            route: self.route.clone(),
            thread_edge_client: self.thread_edge_client.clone(),
            token_cap: self.token_cap.clone(),
            sandbox_caps: self.sandbox_caps,
            unproven: self.unproven.clone(),
            project: self.project.clone(),
            ..Job::default()
        }
    }
}

/// What a client is told about a job: `Thread.job` of the resource API and `job` in the AG-UI
/// `STATE_SNAPSHOT`. Only a job under an active gate has one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobView {
    /// Which job of the thread this is; present from job 2 (a thread on its first job has none,
    /// and a view without one reads as job 1).
    #[serde(default = "first_job", skip_serializing_if = "is_first_job")]
    pub number: u32,
    /// The attempt the agent is on, from 1 (in this job).
    pub attempt: u32,
    /// The attempts there are.
    pub max_attempts: u32,
    /// The sources the gate requires, in the order of [`CheckSource`].
    pub gate: Vec<CheckSource>,
    /// The commit the agent pushed in this attempt, once it said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha: Option<String>,
}

fn first_job() -> u32 {
    1
}

impl JobView {
    /// The view of a job under `gate`, on `attempt`, that pushed `sha`.
    pub fn new(gate: &GatePolicy, attempt: u32, sha: Option<String>) -> Self {
        JobView {
            number: 1,
            attempt,
            max_attempts: gate.max(),
            gate: gate.require.iter().copied().collect(),
            sha,
        }
    }
}

impl Job {
    /// What clients are told about this job; `None` when the gate requires nothing.
    pub fn view(&self) -> Option<JobView> {
        self.gate.is_active().then(|| JobView {
            number: self.number,
            ..JobView::new(
                &self.gate,
                self.attempt,
                self.pushed.as_ref().map(|p| p.commit.clone()),
            )
        })
    }
}

/// A thread's state and job: what [`transition`](crate::transition) takes and returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// The thread state.
    pub state: ThreadState,
    /// The job ledger.
    pub job: Job,
}

impl Snapshot {
    /// `state` with a job that has no gate.
    pub fn new(state: ThreadState) -> Self {
        Snapshot {
            state,
            job: Job::default(),
        }
    }

    /// A new thread: `queued`, under `gate`.
    pub fn queued(gate: GatePolicy) -> Self {
        Snapshot {
            state: ThreadState::Queued,
            job: Job::with_gate(gate),
        }
    }
}

/// What a CI provider concluded. Closed: `success`, `neutral` and `skipped` pass, everything
/// else fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CiConclusion {
    /// Passed.
    Success,
    /// Neither passed nor failed; counts as a pass.
    Neutral,
    /// Not run; counts as a pass.
    Skipped,
    /// Failed.
    Failure,
    /// Cancelled before it finished.
    Cancelled,
    /// Ran out of time.
    TimedOut,
    /// Waits for someone to act.
    ActionRequired,
    /// Superseded.
    Stale,
    /// Could not start.
    StartupFailure,
}

impl CiConclusion {
    /// Whether this counts as a pass.
    pub fn passes(self) -> bool {
        match self {
            CiConclusion::Success | CiConclusion::Neutral | CiConclusion::Skipped => true,
            CiConclusion::Failure
            | CiConclusion::Cancelled
            | CiConclusion::TimedOut
            | CiConclusion::ActionRequired
            | CiConclusion::Stale
            | CiConclusion::StartupFailure => false,
        }
    }

    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            CiConclusion::Success => "success",
            CiConclusion::Neutral => "neutral",
            CiConclusion::Skipped => "skipped",
            CiConclusion::Failure => "failure",
            CiConclusion::Cancelled => "cancelled",
            CiConclusion::TimedOut => "timed_out",
            CiConclusion::ActionRequired => "action_required",
            CiConclusion::Stale => "stale",
            CiConclusion::StartupFailure => "startup_failure",
        }
    }
}

/// Which adapter normalised a CI report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CiProvider {
    /// A GitHub webhook.
    Github,
    /// The generic signed webhook.
    Generic,
}

/// A completed CI check on a commit, already normalised by a surface. It is the input
/// [`Input::CiReported`](crate::Input::CiReported) carries and the payload of a `ci_result`
/// event (the card the chat shows).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CiReport {
    /// Who reported.
    pub provider: CiProvider,
    /// The repository, as [`repo_key`] normalises it.
    pub repository: String,
    /// The full commit hash, lower case.
    pub sha: String,
    /// The branch, when the provider says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The name of the check, app or workflow.
    pub name: String,
    /// What it concluded.
    pub conclusion: CiConclusion,
    /// A link to the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// A summary from the provider. It is untrusted text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

/// The verifier's answer, from its `verdict` artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verdict {
    /// Whether the work is acceptable.
    pub passed: bool,
    /// What is wrong (or, when it passed, what it noted).
    #[serde(default)]
    pub findings: Vec<String>,
}

impl Verdict {
    /// The verdict of a verifier that finished without giving one: a failed check
    /// (fail closed, ADR 0018).
    pub fn missing() -> Self {
        Verdict {
            passed: false,
            findings: vec![
                "no verdict: the verifier finished without reporting a `verdict` artifact"
                    .to_owned(),
            ],
        }
    }

    /// The verdict of a verifier whose `verdict` artifact cannot be used (`reason` says why): a
    /// failed check as well.
    pub fn unusable(reason: &str) -> Self {
        Verdict {
            passed: false,
            findings: cap_findings([format!(
                "no verdict: the verifier's `verdict` artifact cannot be used: {reason}"
            )]),
        }
    }
}

/// Reads a `verdict` artifact `{passed, findings[]}` from its inline JSON text (an A2A data part
/// arrives as JSON text). Pure. The verifier is another agent and its words are untrusted, so
/// the findings are bounded here ([`cap_findings`]: at most [`MAX_FINDINGS`] items and
/// [`MAX_FINDINGS_BYTES`] bytes); a `findings` that is not a list, or a `passed` that is not a
/// boolean, makes the artifact unusable rather than guessed at.
///
/// ```
/// # use orch_core::parse_verdict;
/// let v = parse_verdict(Some(r#"{"passed": false, "findings": ["no tests"]}"#)).unwrap();
/// assert!(!v.passed);
/// assert_eq!(v.findings, ["no tests"]);
/// assert!(parse_verdict(Some(r#"{"findings": []}"#)).is_err());
/// ```
pub fn parse_verdict(text: Option<&str>) -> Result<Verdict, String> {
    let Some(text) = text else {
        return Err("it carries no data".to_owned());
    };
    let value: Value = serde_json::from_str(text).map_err(|e| format!("it is not JSON: {e}"))?;
    let Some(object) = value.as_object() else {
        return Err("it is not a JSON object".to_owned());
    };
    let Some(passed) = object.get("passed").and_then(Value::as_bool) else {
        return Err("`passed` is missing or not a boolean".to_owned());
    };
    let findings = match object.get("findings") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => cap_findings(items.iter().map(|item| match item {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })),
        Some(_) => return Err("`findings` is not a list".to_owned()),
    };
    Ok(Verdict { passed, findings })
}

/// A deadline the application arms and feeds back as [`Input::TimerFired`](crate::Input::TimerFired).
/// It names the verification it belongs to, so one that fires late is recognised as stale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Timer {
    /// CI must have reported by now.
    CiDeadline {
        /// The attempt it was armed in.
        attempt: u32,
        /// The verification it was armed in.
        verification: u32,
    },
    /// The verifier must have answered by now.
    VerifierDeadline {
        /// The attempt it was armed in.
        attempt: u32,
        /// The verification it was armed in.
        verification: u32,
    },
    /// An asked agent must have answered by now (ADR 0026). It names the job and the ask it was
    /// armed for, so one that fires late, for a job that is over or an ask that has ended, is
    /// recognised as stale.
    AskDeadline {
        /// The job it was armed in.
        job: u32,
        /// The ask it was armed for.
        ask: u32,
    },
    /// A hand-off waiting for the person goes on its own (a preset's `after` N seconds, ADR 0074
    /// decision 10). It names the proposal it was armed for, so one that fires after the person
    /// answered, or after a later proposal, is stale.
    HandoffAuto {
        /// The proposal it was armed for.
        proposal: u32,
    },
    /// A hand-off waiting for the person expires (`teams.approvalExpiry`, ADR 0074 decision 10),
    /// and the floor goes back to the person. It names its proposal like [`Timer::HandoffAuto`].
    HandoffExpiry {
        /// The proposal it was armed for.
        proposal: u32,
    },
    /// Nobody answered a tool call the agent holds, and the agent is about to stop waiting
    /// (`approvals/v1`, ADR 0135): the call is refused. It names the job and the ask it was armed
    /// for, so one that fires after the answer, or after a later ask, is stale.
    ApprovalExpiry {
        /// The job it was armed in.
        job: u32,
        /// The ask it was armed for ([`ApprovalLedger::asks`](crate::ApprovalLedger::asks)).
        ask: u32,
    },
}

/// The A2A context a verification runs in: `<thread>-verify-<attempt>-<verification>`. It is the
/// verifier's own, separate from the worker's (the thread's context), and it is new for every
/// verification, so a verification that repeats within one attempt (the user answered a hold, the
/// agent finished again) never lands in the context of one that is over (ADR 0018).
pub fn verifier_context(thread: ThreadId, attempt: u32, verification: u32) -> String {
    format!("{thread}-verify-{attempt}-{verification}")
}

/// The key an inbound CI report is matched by: `ci:<repo-key>@<sha>`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WatchKey(String);

impl WatchKey {
    /// The key of CI on `sha` in `repository` (a [`repo_key`]).
    pub fn ci(repository: &str, sha: &str) -> Self {
        WatchKey(format!("ci:{repository}@{sha}"))
    }

    /// The key as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for WatchKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Findings of one source, for the `rework` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFindings {
    /// Who found them.
    pub source: CheckSource,
    /// What they found.
    pub findings: Vec<String>,
}

/// `data` of a `rework` event: the agent is sent back to work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReworkData {
    /// The attempt that starts now.
    pub attempt: u32,
    /// The attempts there are.
    pub max_attempts: u32,
    /// Why, per failed source.
    pub findings: Vec<SourceFindings>,
}

// ---- repository keys ---------------------------------------------------------------------

/// Normalises a repository address to `host/owner/name`: lower case, no scheme, credentials,
/// query, trailing slash or `.git`, the default port dropped. Accepts `https://` and `ssh://`
/// URLs and the `git@host:owner/name` form. `None` when there is no host or fewer than two path
/// segments.
///
/// ```
/// # use orch_core::repo_key;
/// assert_eq!(repo_key("https://GitHub.com/Vymalo/Repo.git").as_deref(), Some("github.com/vymalo/repo"));
/// assert_eq!(repo_key("git@github.com:vymalo/repo.git").as_deref(), Some("github.com/vymalo/repo"));
/// ```
pub fn repo_key(raw: &str) -> Option<String> {
    let lowered = raw.trim().to_lowercase();
    if lowered.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let (scheme, rest) = match lowered.split_once("://") {
        Some((scheme, rest)) => (Some(scheme.to_owned()), rest.to_owned()),
        None => (None, lowered),
    };
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    // `user@host:path` without a scheme is the scp form; `host:8080/path` is a port.
    let rest = match scheme {
        None => scp_to_path(rest),
        Some(_) => rest.to_owned(),
    };
    let mut parts = rest.split('/');
    let authority = parts.next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = drop_default_port(host, scheme.as_deref());
    if host.is_empty() {
        return None;
    }
    let mut segments: Vec<&str> = parts.filter(|s| !s.is_empty()).collect();
    if segments.iter().any(|s| *s == "." || *s == "..") {
        return None;
    }
    let last = segments.last_mut()?;
    if let Some(stripped) = last.strip_suffix(".git") {
        *last = stripped;
    }
    if segments.len() < 2 || segments.iter().any(|s| s.is_empty()) {
        return None;
    }
    Some(format!("{host}/{}", segments.join("/")))
}

/// `user@host:owner/name` becomes `user@host/owner/name`; anything that already has a port or
/// no colon in its authority is left alone.
fn scp_to_path(rest: &str) -> String {
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    match authority.split_once(':') {
        Some((host, after)) if !after.is_empty() && !after.chars().all(|c| c.is_ascii_digit()) => {
            // The scp form puts the path after the colon: `host:owner/name`.
            let joined = if path.is_empty() {
                after.to_owned()
            } else {
                format!("{after}/{path}")
            };
            format!("{host}/{joined}")
        }
        Some(_) | None => rest.to_owned(),
    }
}

fn drop_default_port<'a>(host: &'a str, scheme: Option<&str>) -> &'a str {
    let default = match scheme {
        Some("https") => ":443",
        Some("http") => ":80",
        Some("ssh") => ":22",
        Some(_) | None => "",
    };
    if default.is_empty() {
        host
    } else {
        host.strip_suffix(default).unwrap_or(host)
    }
}

/// The longest branch name taken from an artifact.
pub const MAX_BRANCH_BYTES: usize = 255;

/// Whether `name` is a branch name `git check-ref-format --branch` accepts (which also refuses a
/// name that starts with `-`, since a command line would read it as an option). The name comes
/// from the worker and is repeated to other agents and to users, so what git forbids is
/// forbidden here: no whitespace or control characters, none of
/// `` ` `` `~` `^` `:` `?` `*` `[` `\`, no `..` or `@{`, no empty component (`//`, a leading or
/// trailing `/`), no component that starts with `.` or ends with `.lock`, no trailing `.`, not
/// `@`, at most [`MAX_BRANCH_BYTES`] bytes.
///
/// ```
/// # use orch_core::is_branch_name;
/// assert!(is_branch_name("agent/fix-login"));
/// assert!(!is_branch_name("agent/fix login"));
/// assert!(!is_branch_name("a..b"));
/// ```
pub fn is_branch_name(name: &str) -> bool {
    if name.is_empty()
        || name.len() > MAX_BRANCH_BYTES
        || name == "@"
        || name.starts_with('-')
        || name.ends_with('.')
        || name.contains("..")
        || name.contains("@{")
        || name.contains("//")
    {
        return false;
    }
    if name.chars().any(|c| {
        c.is_control()
            || c.is_whitespace()
            || matches!(c, '`' | '~' | '^' | ':' | '?' | '*' | '[' | '\\')
    }) {
        return false;
    }
    name.split('/')
        .all(|part| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock"))
}

/// Whether `s` is a full commit hash: 40 or 64 lower-case hex digits.
pub fn is_commit_hash(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

// ---- findings ----------------------------------------------------------------------------

const OMITTED_RESERVE: usize = 48;

/// Bounds findings the way ADR 0018 says: at most [`MAX_FINDINGS`] items and
/// [`MAX_FINDINGS_BYTES`] bytes. When something is cut, the last item says how many were left
/// out. Empty items are dropped.
pub fn cap_findings<I, S>(findings: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let all: Vec<String> = findings
        .into_iter()
        .map(Into::into)
        .filter(|f| !f.trim().is_empty())
        .collect();
    let total_bytes: usize = all.iter().map(String::len).sum();
    if all.len() <= MAX_FINDINGS && total_bytes <= MAX_FINDINGS_BYTES {
        return all;
    }
    let mut kept: Vec<String> = Vec::new();
    let mut used = 0_usize;
    let budget = MAX_FINDINGS_BYTES - OMITTED_RESERVE;
    for item in &all {
        if kept.len() >= MAX_FINDINGS - 1 || used >= budget {
            break;
        }
        let piece = truncate_to(item, budget - used);
        used += piece.len();
        if piece.len() < item.len() {
            kept.push(format!("{piece} [cut]"));
            break;
        }
        kept.push(piece.to_owned());
    }
    let left = all.len() - kept.len();
    if left > 0 {
        kept.push(format!("[{left} more findings omitted]"));
    }
    kept
}

/// The longest prefix of `s` of at most `max` bytes that ends on a character boundary.
pub(crate) fn truncate_to(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

// ---- the person's messages -----------------------------------------------------------------

/// The line between two of the person's messages in [`Job::task`].
pub(crate) const MESSAGE_SEPARATOR: &str = "\n\n[next message]\n";
/// What stands for the messages between the first and the newest ones, when they did not fit.
pub(crate) const MESSAGES_OMITTED: &str = "[\u{2026} earlier messages omitted \u{2026}]";
/// What a message that had to be cut ends with.
const CUT: &str = " [cut]";
/// Room the separators and the omission line may need when the first and the newest message are
/// both at their cap.
const TASK_OVERHEAD: usize = 2 * MESSAGE_SEPARATOR.len() + MESSAGES_OMITTED.len() + 8;
/// Most bytes of one message once there is more than one.
const MESSAGE_CAP: usize = (MAX_TASK_BYTES - TASK_OVERHEAD) / 2;

fn cut_to(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_owned();
    }
    let body = s.strip_suffix(CUT).unwrap_or(s);
    format!("{}{CUT}", truncate_to(body, max.saturating_sub(CUT.len())))
}

/// `task` (the messages kept so far, see [`Job::task`]) with the person's `text` after them.
///
/// Whitespace around a message is dropped and a blank message adds nothing. The whole stays
/// within [`MAX_TASK_BYTES`]: a lone message is cut there (with `[cut]` at its end); with
/// several, each is cut to about half, and the first message and as many of the newest as fit are
/// kept, the ones between them replaced by one [`MESSAGES_OMITTED`] line. Pure: the same
/// messages give the same text.
pub(crate) fn add_task_message(task: Option<&str>, text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return task.map(str::to_owned);
    }
    let mut omitted = false;
    let mut messages: Vec<&str> = Vec::new();
    for (i, m) in task
        .into_iter()
        .flat_map(|t| t.split(MESSAGE_SEPARATOR))
        .enumerate()
    {
        if i == 1 && m == MESSAGES_OMITTED {
            omitted = true;
        } else {
            messages.push(m);
        }
    }
    messages.push(text);
    if messages.len() == 1 {
        return Some(cut_to(text, MAX_TASK_BYTES));
    }
    let cut: Vec<String> = messages.iter().map(|m| cut_to(m, MESSAGE_CAP)).collect();
    let first = &cut[0];
    // From the newest back: each one kept needs the room of the omission line unless it is the
    // oldest of those there are (nothing would be left out).
    let mut used = first.len();
    let mut kept = 0_usize;
    for (i, m) in cut.iter().enumerate().skip(1).rev() {
        let reserve = if i > 1 || omitted {
            MESSAGE_SEPARATOR.len() + MESSAGES_OMITTED.len()
        } else {
            0
        };
        if used + MESSAGE_SEPARATOR.len() + m.len() + reserve > MAX_TASK_BYTES {
            break;
        }
        used += MESSAGE_SEPARATOR.len() + m.len();
        kept += 1;
    }
    let mut out = first.clone();
    if omitted || kept < cut.len() - 1 {
        out.push_str(MESSAGE_SEPARATOR);
        out.push_str(MESSAGES_OMITTED);
    }
    for m in &cut[cut.len() - kept..] {
        out.push_str(MESSAGE_SEPARATOR);
        out.push_str(m);
    }
    Some(out)
}

// ---- artifact recognition ----------------------------------------------------------------

/// A `checks` artifact: the agent ran its own checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecksReport {
    /// Whether they passed.
    pub passed: bool,
    /// The commit they ran on.
    pub commit: String,
    /// A one-line summary.
    pub summary: Option<String>,
    /// What failed and is the agent's to fix, bounded by [`cap_findings`]: the findings the
    /// agent did not mark `preexisting`.
    pub findings: Vec<String>,
    /// The failing checks the agent marked `preexisting: true`: they fail on the base of the
    /// pushed commit too (ADR 0018, 2026-10-07). A finding is marked by itself, or all of them by
    /// the report's own `preexisting: true`, the coder's shape (2026-10-08). Only the names, at
    /// most [`MAX_PREEXISTING`].
    pub preexisting: Vec<String>,
    /// The base commit those checks were re-run on, when the report names a full commit hash
    /// (per finding `base_commit`, or the report's own).
    pub base_commit: Option<String>,
}

/// Most pre-existing failures a report names (the rest is counted, not listed).
pub const MAX_PREEXISTING: usize = 20;

impl ChecksReport {
    /// Whether the report passes the gate: the agent says `passed`, or it says it did not and
    /// **every** failing check is marked pre-existing (it fails on the base commit too), so the
    /// pushed work did not cause it. A failing report with no finding left, or with one not
    /// marked, does not pass; an older agent, which marks nothing, behaves as it always did.
    pub fn passes(&self) -> bool {
        self.passed || (self.findings.is_empty() && !self.preexisting.is_empty())
    }

    /// The sentence that says which checks fail on the base too, or `None` when none do.
    pub fn preexisting_note(&self) -> Option<String> {
        if self.preexisting.is_empty() {
            return None;
        }
        let base = self
            .base_commit
            .as_deref()
            .map(|c| format!(" {}", truncate_to(c, 12)))
            .unwrap_or_default();
        Some(format!(
            "failing on the base commit{base} too, so not caused by this work: {}",
            self.preexisting.join(", ")
        ))
    }
}

/// Most bytes of a pull request URL that is passed on.
pub const MAX_URL_BYTES: usize = 2048;

/// A pull request the agent opened. The gate has no opinion on it; a chat shows it as a card and
/// the MCP surface reports its URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestRef {
    /// Its `https` URL (see [`pull_request_url`]).
    pub url: String,
    /// Its number, read from the URL: the segment after `/pull/`, `/pulls/` or
    /// `/merge_requests/`. Never the payload's alone: a card shows it next to the link, so it must
    /// say where the link goes (a payload `number` that disagrees with the URL is ignored).
    pub number: Option<u64>,
    /// The repository as [`repo_key`] normalises it, read from the URL: the part before `/pull/`
    /// (or `/pulls/`, `/-/merge_requests/`, `/merge_requests/`). Like `number`, only from the URL;
    /// both are `None` when the URL is not of that shape.
    pub repository: Option<String>,
    /// The payload's `branch` (the head), when git accepts it as a branch name.
    pub branch: Option<String>,
}

/// What an agent's artifact means to the gate, and to a chat that shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recognised {
    /// `branch {repository, branch, commit}`: the agent pushed.
    Branch(PushedRef),
    /// `checks {passed, commit, summary?, findings?}`: the agent's own checks.
    Checks(ChecksReport),
    /// `pull_request {url, number?, repository?, branch?}` (a data part) or "Pull request" (a url
    /// part): the agent opened a pull request. Not read by the gate. A pull request artifact
    /// without a usable URL is [`Recognised::Other`].
    PullRequest(PullRequestRef),
    /// `files_changed {files}`: the files a run changed. Not read by the gate; a chat shows it. One
    /// with no usable file is [`Recognised::Other`].
    FilesChanged(crate::step_artifacts::FilesChanged),
    /// `sources {messageId, sources}`: what an answer cites. Not read by the gate; a chat shows it.
    /// One with no usable message or source is [`Recognised::Other`].
    Sources(crate::step_artifacts::MessageSources),
    /// One of the two names, but the payload cannot be used.
    Malformed {
        /// Which artifact.
        artifact: KnownArtifact,
        /// What is wrong, worded for the log.
        reason: String,
    },
    /// Any other artifact: the gate has no opinion.
    Other,
}

/// The artifact names the gate reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnownArtifact {
    /// `branch`.
    Branch,
    /// `checks`.
    Checks,
}

/// The URL of a pull request artifact: the agents name it `pull_request` (a data part whose JSON
/// has a `url`) or "Pull request" (a url part), and the URL is in `uri` or in the JSON text (`url`
/// or `html_url`). Only an `https` URL of at most [`MAX_URL_BYTES`], without spaces, control
/// characters or backslashes, whose authority is a non-empty host without user information (no
/// `@`), is passed on: the artifact is agent output, and a client may show it as a link. Pure.
pub fn pull_request_url(name: &str, uri: Option<&str>, text: Option<&str>) -> Option<String> {
    if !is_pull_request_name(name) {
        return None;
    }
    let from_json = || {
        let value: Value = serde_json::from_str(text?).ok()?;
        ["url", "html_url"]
            .iter()
            .find_map(|key| value.get(key)?.as_str().map(str::to_owned))
    };
    let url = uri.map(str::to_owned).or_else(from_json)?;
    let authority = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split(['/', '?', '#']).next());
    let plausible = url.len() <= MAX_URL_BYTES
        && authority.is_some_and(|a| !a.is_empty() && !a.contains('@'))
        && !url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\');
    plausible.then_some(url)
}

/// The repository and number a pull request URL names: the part before `/-/merge_requests/`,
/// `/merge_requests/`, `/pulls/` or `/pull/` as [`repo_key`] reads it, and the digits after it.
/// `None` when the URL is not of that shape. Pure.
fn pull_request_location(url: &str) -> Option<(String, u64)> {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let (base, tail) = [
        "/-/merge_requests/",
        "/merge_requests/",
        "/pulls/",
        "/pull/",
    ]
    .iter()
    .find_map(|marker| path.rsplit_once(marker))?;
    let digits = tail.split('/').next()?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((repo_key(base)?, digits.parse().ok()?))
}

/// `pull_request`, "Pull request", `pull-request`: case, `_` and `-` do not matter.
fn is_pull_request_name(name: &str) -> bool {
    let name: String = name
        .chars()
        .map(|c| {
            if c == '_' || c == '-' {
                ' '
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();
    name.trim() == "pull request"
}

/// The pull request of the artifact `name` (see [`pull_request_url`]), with what else its payload
/// or its URL say.
fn recognise_pull_request(
    name: &str,
    uri: Option<&str>,
    text: Option<&str>,
) -> Option<PullRequestRef> {
    let url = pull_request_url(name, uri, text)?;
    let payload: Option<serde_json::Map<String, Value>> = text
        .and_then(|t| serde_json::from_str::<Value>(t).ok())
        .and_then(|v| match v {
            Value::Object(map) => Some(map),
            _ => None,
        });
    let field = |key: &str| payload.as_ref().and_then(|p| p.get(key));
    // Where the link goes is what the URL says: the payload's `repository` and `number` would let
    // a card read "acme/demo#12" over a link to anywhere, so they are never used on their own.
    let (repository, number) = pull_request_location(&url)
        .map_or((None, None), |(repository, number)| {
            (Some(repository), Some(number))
        });
    let branch = field("branch")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|b| is_branch_name(b))
        .map(str::to_owned);
    Some(PullRequestRef {
        url,
        number,
        repository,
        branch,
    })
}

/// Reads the artifact `name` with its `uri` and the inline JSON `text` (an A2A data part arrives
/// as JSON text). Pure: nothing is looked up.
pub fn recognise_artifact(name: &str, uri: Option<&str>, text: Option<&str>) -> Recognised {
    if let Some(pull_request) = recognise_pull_request(name, uri, text) {
        return Recognised::PullRequest(pull_request);
    }
    if let Some(changed) = crate::step_artifacts::recognise_files_changed(name, text) {
        return Recognised::FilesChanged(changed);
    }
    if let Some(sources) = crate::step_artifacts::recognise_sources(name, text) {
        return Recognised::Sources(sources);
    }
    let artifact = match name {
        "branch" => KnownArtifact::Branch,
        "checks" => KnownArtifact::Checks,
        _ => return Recognised::Other,
    };
    let malformed = |reason: String| Recognised::Malformed { artifact, reason };
    let Some(text) = text else {
        return malformed("it carries no data".to_owned());
    };
    let value: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return malformed(format!("it is not JSON: {e}")),
    };
    let Some(object) = value.as_object() else {
        return malformed("it is not a JSON object".to_owned());
    };
    let string = |key: &str| object.get(key).and_then(Value::as_str);
    match artifact {
        KnownArtifact::Branch => {
            let Some(repository) = string("repository").and_then(repo_key) else {
                return malformed("`repository` is missing or not a repository address".to_owned());
            };
            let Some(branch) = string("branch").map(str::trim).filter(|b| !b.is_empty()) else {
                return malformed("`branch` is missing".to_owned());
            };
            if !is_branch_name(branch) {
                return malformed(
                    "`branch` is not a name git accepts for a branch (git check-ref-format)"
                        .to_owned(),
                );
            }
            let Some(commit) = string("commit").map(str::to_lowercase) else {
                return malformed("`commit` is missing".to_owned());
            };
            if !is_commit_hash(&commit) {
                return malformed("`commit` is not a full commit hash".to_owned());
            }
            Recognised::Branch(PushedRef {
                repository,
                branch: branch.to_owned(),
                commit,
            })
        }
        KnownArtifact::Checks => {
            let Some(passed) = object.get("passed").and_then(Value::as_bool) else {
                return malformed("`passed` is missing or not a boolean".to_owned());
            };
            let Some(commit) = string("commit").map(str::to_lowercase) else {
                return malformed("`commit` is missing".to_owned());
            };
            if !is_commit_hash(&commit) {
                return malformed("`commit` is not a full commit hash".to_owned());
            }
            // A finding is a string or an object (`{check, message, ..}`). One marked
            // `preexisting: true` is a check that fails on the base commit of the pushed work too
            // (ADR 0018, 2026-10-07); anything else, a field of another type included, is the
            // agent's to fix.
            let items: &[Value] = match object.get("findings") {
                None | Some(Value::Null) => &[],
                Some(Value::Array(items)) => items,
                Some(_) => return malformed("`findings` is not a list".to_owned()),
            };
            let report_base = string("base_commit")
                .map(str::to_lowercase)
                .filter(|c| is_commit_hash(c));
            // The coder marks the whole report (`preexisting: true` beside `passed: false`): its
            // command fails on the base commit too, so every finding of it is the base's (ADR
            // 0018, 2026-10-08).
            let report_marked = object.get("preexisting").and_then(Value::as_bool) == Some(true);
            let mut base_commit = None;
            let mut findings = Vec::new();
            let mut preexisting = Vec::new();
            let mut more = 0_usize;
            for item in items {
                let marked =
                    report_marked || item.get("preexisting").and_then(Value::as_bool) == Some(true);
                if !marked {
                    findings.push(match item {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    });
                    continue;
                }
                if base_commit.is_none() {
                    base_commit = item
                        .get("base_commit")
                        .and_then(Value::as_str)
                        .map(str::to_lowercase)
                        .filter(|c| is_commit_hash(c));
                }
                if preexisting.len() < MAX_PREEXISTING {
                    let name = match item {
                        Value::String(s) => s.trim().to_owned(),
                        other => other
                            .get("check")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|n| !n.is_empty())
                            .map_or_else(|| other.to_string(), str::to_owned),
                    };
                    preexisting.push(format!("`{}`", truncate_to(&name, 200)));
                } else {
                    more += 1;
                }
            }
            if more > 0 {
                preexisting.push(format!("and {more} more"));
            }
            // A marked report that lists no finding still names what fails on the base.
            if report_marked && !passed && preexisting.is_empty() {
                let name = string("summary")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("the checks");
                preexisting.push(format!("`{}`", truncate_to(name, 200)));
            }
            Recognised::Checks(ChecksReport {
                passed,
                commit,
                summary: string("summary")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| truncate_to(s, 1024).to_owned()),
                findings: cap_findings(findings),
                preexisting,
                base_commit: base_commit.or(report_base),
            })
        }
    }
}
