//! The GitHub App webhook ledger and registry (ADR 0135).
//!
//! A GitHub App posts its events to `POST /github/apps/{hook}/webhook`. Two seams stand behind that route:
//!
//! | Seam | Does |
//! |---|---|
//! | [`GithubAppRegistry`] | The hook to the App: its id, its owner, its bot's login and its webhook secrets. |
//! | [`GithubDeliveryLedger`] | Dedupe, the hourly limits and the inbox row, in one step. |
//!
//! The ledger is where the limits live because they are **counted from stored rows when a delivery arrives**: no
//! timer, and every replica sees the same count. A delivery is a duplicate when its `(hook, delivery id)` or its
//! `(hook, body digest)` was seen: the delivery id catches GitHub's redelivery (which keeps the id), the digest
//! catches a captured body replayed under a new id (the header is not signed). Rows older than the retention are
//! deleted in the same step.
//!
//! What the ledger decides is the **effective decision**. A route asks for [`Decision::Start`] or
//! [`Decision::Continue`]; past a limit the ledger answers [`Decision::Notify`] instead, and the row it writes says
//! so. A start over a limit waits as a notification, never silently dropped.

use std::time::Duration;

use futures::future::BoxFuture;
use jiff::Timestamp;
use secrecy::SecretString;
use serde::{Deserialize, Serialize};

use orch_core::{AgentId, TeamPresetId};

use crate::NewInbox;

/// The `source` of the inbox rows an App delivery makes.
pub const GITHUB_APP_SOURCE: &str = "github-app";

/// The most bytes of issue, comment or review text a [`GithubEvent`] carries.
pub const MAX_UNTRUSTED_BYTES: usize = 8 * 1024;

/// The ledger or the registry failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the GitHub App store failed: {0}")]
pub struct GithubAppsError(pub String);

/// An App, as the orchestrator needs it to check a delivery. The secrets are never logged: `Debug` of a
/// [`SecretString`] shows nothing.
#[derive(Debug, Clone)]
pub struct GithubAppEntry {
    /// The App's `{hook}` id.
    pub hook: String,
    /// The App's id, which `X-GitHub-Hook-Installation-Target-ID` must carry.
    pub app_id: u64,
    /// The person the App belongs to (their `sub`): the run is theirs.
    pub owner: String,
    /// The login of the App's bot, `<slug>[bot]`. Its own events never start or continue a run.
    pub bot_login: String,
    /// The webhook secrets: the current one, and the previous one during a rotation.
    pub secrets: Vec<SecretString>,
    /// The Kombi the App is for (`scope: kombi` on the platform): its name. `None` for the App of a person,
    /// which every Kombi of theirs acts as.
    pub kombi: Option<String>,
}

/// An App as the platform's registry records it: ids and a path, never a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubAppRecord {
    /// The App's `{hook}` id.
    pub hook: String,
    /// The App's id.
    pub app_id: u64,
    /// The person the App belongs to (their `sub`).
    pub person: String,
    /// The Kombi the App is for; `None` for a person's App.
    pub kombi: Option<String>,
    /// The App's slug: its bot is `<slug>[bot]`.
    pub slug: String,
    /// Where the platform wrote the App's secrets in the secret store (`github-apps/<app id>`).
    pub secret_path: String,
}

/// The platform's registry of Apps, read by hook.
pub trait GithubAppDirectory: Send + Sync {
    /// The App whose hook is `hook`, or `None` for a hook that is not one.
    fn find_by_hook<'a>(
        &'a self,
        hook: &'a str,
    ) -> BoxFuture<'a, Result<Option<GithubAppRecord>, GithubAppsError>>;
}

/// The Kombi, or the team, a GitHub event is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubTarget {
    /// The agent a thread started for the event is aimed at.
    pub agent: AgentId,
    /// The team preset the thread starts as, whose lead the event then goes to (ADR 0074).
    pub team: Option<TeamPresetId>,
}

/// Which Kombi, or which team's lead, an event of an App's owner goes to (ADR 0135, `routing.md`).
pub trait GithubTargets: Send + Sync + std::fmt::Debug {
    /// The target of `event` for its owner, or `None` when the owner has none for it (nothing is started).
    fn target<'a>(
        &'a self,
        event: &'a GithubEvent,
    ) -> BoxFuture<'a, Result<Option<GithubTarget>, GithubAppsError>>;
}

/// The hook to the App.
pub trait GithubAppRegistry: Send + Sync {
    /// The App whose hook is `hook`, or `None` for a hook that is not one.
    fn find<'a>(
        &'a self,
        hook: &'a str,
    ) -> BoxFuture<'a, Result<Option<GithubAppEntry>, GithubAppsError>>;
}

/// What the orchestrator does with a delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    /// Start a run (or steer a running one).
    Start,
    /// Continue the run that owns the thread: the agent answers.
    Continue,
    /// Tell the person; start nothing.
    Notify,
    /// A CI result, applied through the existing gate.
    Ci,
    /// Recorded for dedupe only.
    Ignored,
}

impl Decision {
    /// The value of the `decision` column.
    pub fn as_str(self) -> &'static str {
        match self {
            Decision::Start => "start",
            Decision::Continue => "continue",
            Decision::Notify => "notify",
            Decision::Ci => "ci",
            Decision::Ignored => "ignored",
        }
    }

    /// Whether a limit can lower it to [`Notify`](Decision::Notify).
    pub fn is_work(self) -> bool {
        matches!(self, Decision::Start | Decision::Continue)
    }
}

/// Text a person on GitHub wrote. It is data: the agent is told so, and it cannot change instructions, tools,
/// model, tier or repositories.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UntrustedText {
    /// What it is: `issue`, `comment`, `review` or `review_comment`.
    pub kind: String,
    /// The text, at most [`MAX_UNTRUSTED_BYTES`] bytes, cut at a character.
    pub text: String,
    /// Whether it was cut.
    pub truncated: bool,
}

/// What an App delivery says, normalised: the typed part, and the untrusted text apart from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GithubEvent {
    /// The App's `{hook}`.
    pub hook: String,
    /// `X-GitHub-Delivery`.
    pub delivery: String,
    /// `X-GitHub-Event`.
    pub event: String,
    /// The payload's `action`, when it has one.
    pub action: Option<String>,
    /// What the orchestrator decided, limits applied.
    pub decision: Decision,
    /// The thread key: `gh-issue:{repo_id}#{n}`, `gh-pr:{repo_id}#{n}`, `gh-app:{hook}` or `gh-branch:{repo_id}:{ref}`.
    pub key: String,
    /// `owner/name`.
    pub repository: String,
    /// The issue or pull request number.
    pub number: Option<u64>,
    /// The login of whoever caused the event.
    pub sender: Option<String>,
    /// The sender's `author_association` where the payload has it.
    pub association: Option<String>,
    /// A link to the thing.
    pub url: Option<String>,
    /// The App's owner: the run is theirs.
    pub owner: String,
    /// What a person wrote, as data.
    pub untrusted: Option<UntrustedText>,
    /// The head commit of the pull request, when the payload has one: how a review finds the run that pushed it.
    #[serde(default)]
    pub head_sha: Option<String>,
    /// The label that was added (`issues.labeled`): `kombi`, or `kombi:<name>` to pick one of the person's Kombis.
    #[serde(default)]
    pub label: Option<String>,
    /// The Kombi the App is for; `None` for a person's App.
    #[serde(default)]
    pub kombi: Option<String>,
}

/// The limits per App, counted over the last hour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GithubLimits {
    /// Runs started by one App.
    pub starts_per_hour: u32,
    /// Runs started by one sender, on one App.
    pub starts_per_sender_per_hour: u32,
    /// Deliveries acted on, by one App; past it, work is kept as notify only.
    pub deliveries_per_hour: u32,
}

impl Default for GithubLimits {
    /// ADR 0135's defaults: 10, 3 and 600.
    fn default() -> Self {
        Self {
            starts_per_hour: 10,
            starts_per_sender_per_hour: 3,
            deliveries_per_hour: 600,
        }
    }
}

/// A delivery to record.
#[derive(Debug, Clone)]
pub struct NewDelivery {
    /// The App's hook.
    pub hook: String,
    /// `X-GitHub-Delivery`. A redelivery keeps it.
    pub delivery_id: String,
    /// The lower-case hex SHA-256 of the raw body.
    pub digest: String,
    /// `X-GitHub-Event`.
    pub event: String,
    /// Who caused it.
    pub sender: Option<String>,
    /// What the route wants to do; the ledger may lower it.
    pub wanted: Decision,
    /// How long dedupe rows are kept: older ones are deleted in the same step.
    pub retain: Duration,
}

/// The answer of [`GithubDeliveryLedger::ingest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ingested {
    /// Recorded, and the inbox row written when the route built one.
    Stored {
        /// The decision that stands, limits applied.
        decision: Decision,
    },
    /// Seen before: nothing was written.
    Duplicate,
}

/// Builds the inbox row for the decision that stands. `None`: the delivery needs no row (a CI result, which
/// the route hands to the gate itself).
pub type RowFor<'a> = &'a (dyn Fn(Decision) -> Option<NewInbox> + Send + Sync);

/// Dedupe, limits and the inbox row, in one step.
pub trait GithubDeliveryLedger: Send + Sync {
    /// Records `delivery` unless it is a duplicate, lowers the decision past a limit, and writes the row `row`
    /// builds for the decision that stands. All or nothing.
    fn ingest<'a>(
        &'a self,
        delivery: NewDelivery,
        limits: GithubLimits,
        now: Timestamp,
        row: RowFor<'a>,
    ) -> BoxFuture<'a, Result<Ingested, GithubAppsError>>;
}

/// The effective decision, from the counts of the last hour. The one rule, shared by the adapters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Deliveries acted on, by this App.
    pub acted: u32,
    /// Starts, by this App.
    pub starts: u32,
    /// Starts, by this sender on this App.
    pub sender_starts: u32,
}

/// Applies the limits to `wanted`.
pub fn effective(wanted: Decision, counts: Counts, limits: GithubLimits) -> Decision {
    if !wanted.is_work() {
        return wanted;
    }
    if counts.acted >= limits.deliveries_per_hour {
        return Decision::Notify;
    }
    if wanted == Decision::Start
        && (counts.starts >= limits.starts_per_hour
            || counts.sender_starts >= limits.starts_per_sender_per_hour)
    {
        return Decision::Notify;
    }
    wanted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(acted: u32, starts: u32, sender_starts: u32) -> Counts {
        Counts {
            acted,
            starts,
            sender_starts,
        }
    }

    #[test]
    fn the_defaults_are_the_conservative_ones() {
        assert_eq!(
            GithubLimits::default(),
            GithubLimits {
                starts_per_hour: 10,
                starts_per_sender_per_hour: 3,
                deliveries_per_hour: 600
            }
        );
    }

    #[test]
    fn a_start_over_a_limit_becomes_a_notification_and_a_continue_is_not_a_start() {
        let l = GithubLimits::default();
        assert_eq!(
            effective(Decision::Start, counts(0, 9, 2), l),
            Decision::Start
        );
        assert_eq!(
            effective(Decision::Start, counts(0, 10, 0), l),
            Decision::Notify
        );
        assert_eq!(
            effective(Decision::Start, counts(0, 0, 3), l),
            Decision::Notify
        );
        // The start limits do not stop a review being answered.
        assert_eq!(
            effective(Decision::Continue, counts(0, 10, 3), l),
            Decision::Continue
        );
        // The delivery limit stops all work, never a CI result or a notification.
        assert_eq!(
            effective(Decision::Continue, counts(600, 0, 0), l),
            Decision::Notify
        );
        assert_eq!(
            effective(Decision::Ci, counts(9999, 99, 99), l),
            Decision::Ci
        );
        assert_eq!(
            effective(Decision::Notify, counts(9999, 0, 0), l),
            Decision::Notify
        );
    }
}
