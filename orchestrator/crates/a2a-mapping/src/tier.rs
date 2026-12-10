//! The access tier an agent echoes (`access-tier/v1`, ADR 0061) and the revision it reports.

use orch_core::{ACCESS_TIER_EXTENSION, AccessTier, AgentUpdate};
use orch_ports::{AgentEnvelope, IdemKey};

use crate::RELEASE_CHANNELS_URI;
use crate::common::Metadata;

/// The revision the agent echoes under the extension's key (`{requested, revision}`).
pub(super) fn revision_of(metadata: &Metadata) -> Option<String> {
    metadata
        .as_ref()?
        .get(RELEASE_CHANNELS_URI)?
        .get("revision")?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// What a task or a status update says of the access tier the agent works under (ADR 0061).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Echo {
    /// It says nothing of it.
    None,
    /// One of the four tiers.
    Tier(AccessTier),
    /// An entry under the extension's URI that is not `{tier: <one of the four>}`.
    Invalid,
}

/// The `access-tier/v1` echo of a metadata map: the member `tier`, read as exactly one of the four
/// words. An entry that is not an object, or whose `tier` is anything else, is [`Echo::Invalid`];
/// an object with no `tier` echoes nothing (unknown members are ignored).
pub(super) fn echo_of(metadata: &Metadata) -> Echo {
    let Some(entry) = metadata
        .as_ref()
        .and_then(|metadata| metadata.get(ACCESS_TIER_EXTENSION))
    else {
        return Echo::None;
    };
    let Some(entry) = entry.as_object() else {
        return Echo::Invalid;
    };
    match entry.get("tier") {
        None => Echo::None,
        Some(word) => word
            .as_str()
            .and_then(AccessTier::parse)
            .map_or(Echo::Invalid, Echo::Tier),
    }
}

/// A tier a status says, with how many times the stream has said one: the first report keeps the
/// bare key a poll gives, so a poll and the stream's first report collapse, and each later one has
/// the count in its key, so a change back to an earlier tier is news too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TierNews {
    pub(super) tier: AccessTier,
    pub(super) report: u32,
}

impl TierNews {
    pub(super) fn first(tier: AccessTier) -> Self {
        Self { tier, report: 1 }
    }

    pub(super) fn key(self) -> String {
        match self.report {
            0 | 1 => self.tier.to_string(),
            n => format!("{}:{n}", self.tier),
        }
    }
}

/// The envelope of an echo that is not one of the four tiers: counted, never applied.
pub(super) fn tier_rejected_envelope(
    task_id: &str,
    context_id: &str,
    revision: Option<String>,
) -> AgentEnvelope {
    AgentEnvelope {
        task_id: task_id.to_owned(),
        context_id: context_id.to_owned(),
        task_state: None,
        revision,
        key: IdemKey::Turn(format!("{task_id}:tier-rejected")),
        update: Some(AgentUpdate::TierRejected),
        live: None,
    }
}
