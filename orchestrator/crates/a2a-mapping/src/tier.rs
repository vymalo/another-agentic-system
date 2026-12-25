//! The access tier (`access-tier/v1`, ADR 0061) and the network tier (`network-tier/v1`, ADR 0062)
//! an agent echoes, and the revision it reports.

use orch_core::{
    ACCESS_TIER_EXTENSION, AccessTier, AgentUpdate, NETWORK_TIER_EXTENSION, NetworkTier,
};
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

/// What a task or a status update says of one tier the agent works under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Echo<T> {
    /// It says nothing of it.
    None,
    /// One of the extension's words.
    Tier(T),
    /// An entry under the extension's URI that is not `{tier: <one of its words>}`.
    Invalid,
}

/// The echo of the extension `uri` in a metadata map: the member `tier`, read by `parse` as exactly
/// one of its words. An entry that is not an object, or whose `tier` is anything else, is [`Echo::Invalid`];
/// an object with no `tier` echoes nothing (unknown members are ignored).
fn echo_of<T>(metadata: &Metadata, uri: &str, parse: fn(&str) -> Option<T>) -> Echo<T> {
    let Some(entry) = metadata.as_ref().and_then(|metadata| metadata.get(uri)) else {
        return Echo::None;
    };
    let Some(entry) = entry.as_object() else {
        return Echo::Invalid;
    };
    match entry.get("tier") {
        None => Echo::None,
        Some(word) => word
            .as_str()
            .and_then(parse)
            .map_or(Echo::Invalid, Echo::Tier),
    }
}

/// Both echoes of a metadata map.
#[derive(Debug, Clone, Copy)]
pub(super) struct Echoes {
    pub(super) access: Echo<AccessTier>,
    pub(super) network: Echo<NetworkTier>,
}

impl Echoes {
    pub(super) fn of(metadata: &Metadata) -> Self {
        Self {
            access: echo_of(metadata, ACCESS_TIER_EXTENSION, AccessTier::parse),
            network: echo_of(metadata, NETWORK_TIER_EXTENSION, NetworkTier::parse),
        }
    }

    /// The updates that say which echoes were refused: counted, never applied.
    pub(super) fn refused(&self) -> impl Iterator<Item = AgentUpdate> {
        let access = matches!(self.access, Echo::Invalid).then_some(AgentUpdate::TierRejected);
        let network =
            matches!(self.network, Echo::Invalid).then_some(AgentUpdate::NetworkTierRejected);
        access.into_iter().chain(network)
    }
}

impl<T> Echo<T> {
    /// The tier, when it says one.
    pub(super) fn tier(self) -> Option<T> {
        match self {
            Echo::Tier(tier) => Some(tier),
            Echo::None | Echo::Invalid => None,
        }
    }
}

/// The tiers a status says, with how many times the stream has said one: the first report keeps the
/// bare key a poll gives, so a poll and the stream's first report collapse, and each later one has
/// the count in its key, so a change back to an earlier tier is news too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TierNews {
    pub(super) tier: Option<AccessTier>,
    pub(super) network: Option<NetworkTier>,
    pub(super) report: u32,
}

impl TierNews {
    /// What the first report of `echoes` says; `None` when they say no tier.
    pub(super) fn first(echoes: &Echoes) -> Option<Self> {
        Self::new(echoes.access.tier(), echoes.network.tier(), 1)
    }

    pub(super) fn new(
        tier: Option<AccessTier>,
        network: Option<NetworkTier>,
        report: u32,
    ) -> Option<Self> {
        (tier.is_some() || network.is_some()).then_some(Self {
            tier,
            network,
            report,
        })
    }

    /// The end of the status's idempotency key: `tier:<tier>`, `network:<tier>` or both, and the
    /// count from the second report on.
    pub(super) fn key(self) -> String {
        let mut words = Vec::with_capacity(3);
        words.extend(self.tier.map(|tier| format!("tier:{tier}")));
        words.extend(self.network.map(|tier| format!("network:{tier}")));
        words.extend((self.report > 1).then(|| self.report.to_string()));
        words.join(":")
    }
}

/// The envelope of a refused echo ([`Echoes::refused`]): counted, never applied.
pub(super) fn tier_rejected_envelope(
    task_id: &str,
    context_id: &str,
    revision: Option<String>,
    refused: AgentUpdate,
) -> AgentEnvelope {
    let which = match refused {
        AgentUpdate::NetworkTierRejected => "network-tier-rejected",
        _ => "tier-rejected",
    };
    AgentEnvelope {
        task_id: task_id.to_owned(),
        context_id: context_id.to_owned(),
        task_state: None,
        revision,
        key: IdemKey::Turn(format!("{task_id}:{which}")),
        update: Some(refused),
        live: None,
    }
}
