//! The network tier of a message (ADR 0062, `docs/api/network-tier-v1.md`): how much network what
//! the agent runs may reach for **one** message, one of three words.
//!
//! The sibling of the access tier (`crate::access_tier`), on another axis: neither implies nor
//! widens the other. The tier is a closed list (ADR 0004), `offline` < `allow-list` < `open`. The
//! orchestrator enforces none of it: it checks the shape, the person's cap and what the live card
//! honours, keeps the choice on the `user_message` and sends it with that message. A card lists the
//! extension with `params: {tiers, default}`, read here as a [`NetworkOffer`].

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

/// The URI of `network-tier/v1`: how much network the agent may use, per message (ADR 0062).
pub const NETWORK_TIER_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/network-tier/v1";

/// How much network what an agent runs may reach for one message. Later is more: `Offline <
/// AllowList < Open`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NetworkTier {
    /// Only the agent's own channels: no registry, no forge, no web.
    Offline,
    /// The hosts of the agent's deployment's list too (package registries, the forge). The list is
    /// never the person's and never the orchestrator's.
    AllowList,
    /// The public internet as the agent's deployment allows it.
    Open,
}

impl NetworkTier {
    /// Every tier, lowest first.
    pub const ALL: [NetworkTier; 3] = [
        NetworkTier::Offline,
        NetworkTier::AllowList,
        NetworkTier::Open,
    ];

    /// The wire spelling: lower case.
    pub const fn as_str(self) -> &'static str {
        match self {
            NetworkTier::Offline => "offline",
            NetworkTier::AllowList => "allow-list",
            NetworkTier::Open => "open",
        }
    }

    /// The tier spelled exactly `word`; anything else, a near miss included, is none.
    pub fn parse(word: &str) -> Option<NetworkTier> {
        NetworkTier::ALL.into_iter().find(|t| t.as_str() == word)
    }
}

impl fmt::Display for NetworkTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a message is written and sent under: a network tier, or the cap of the person's role.
///
/// At most one of the two is set. `tier` is what the message is sent with, if the live card still
/// honours it then. `cap` is set **instead** when the person's role caps the tier and none could be
/// decided, because the agent's card offered none: it travels with the message and with everything
/// the job sends on its behalf, and the dispatcher turns it into a tier when the live card offers
/// some by then. Neither: the plain message, and the agent works under its own default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct NetworkPin {
    /// The network tier the message is sent under.
    #[serde(
        rename = "networkTier",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub tier: Option<NetworkTier>,
    /// The most the person's role allows, when no tier could be decided.
    #[serde(
        rename = "networkTierCap",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub cap: Option<NetworkTier>,
}

impl NetworkPin {
    /// The pin of a decided tier.
    pub const fn tier(tier: NetworkTier) -> NetworkPin {
        NetworkPin {
            tier: Some(tier),
            cap: None,
        }
    }

    /// The pin of a cap no tier could be decided for.
    pub const fn cap(cap: NetworkTier) -> NetworkPin {
        NetworkPin {
            tier: None,
            cap: Some(cap),
        }
    }

    /// Whether there is nothing to keep: no tier and no cap.
    pub const fn is_empty(&self) -> bool {
        self.tier.is_none() && self.cap.is_none()
    }
}

/// What a live card says under `network-tier/v1` (`params`): the tiers the agent enforces, lowest
/// first and each once, and the one it works under when a message names none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NetworkOffer {
    tiers: Vec<NetworkTier>,
    default: NetworkTier,
}

impl NetworkOffer {
    /// Reads the `params` of the card's entry: `tiers`, a non-empty array of the three words, each
    /// at most once, and `default`, one of them. Unknown members are ignored. `None` for anything
    /// else (fail closed, ADR 0008).
    pub fn from_params(params: &Value) -> Option<NetworkOffer> {
        let listed = params.get("tiers")?.as_array()?;
        let mut tiers = Vec::with_capacity(NetworkTier::ALL.len());
        for word in listed {
            let tier = NetworkTier::parse(word.as_str()?)?;
            if tiers.contains(&tier) {
                return None;
            }
            tiers.push(tier);
        }
        tiers.sort();
        let default = NetworkTier::parse(params.get("default")?.as_str()?)?;
        tiers
            .contains(&default)
            .then_some(NetworkOffer { tiers, default })
    }

    /// The tiers the agent enforces, lowest first.
    pub fn tiers(&self) -> &[NetworkTier] {
        &self.tiers
    }

    /// What the agent works under when a message names no tier.
    pub fn default_tier(&self) -> NetworkTier {
        self.default
    }

    /// Whether the agent honours `tier`.
    pub fn honours(&self, tier: NetworkTier) -> bool {
        self.tiers.contains(&tier)
    }

    /// The highest tier the agent honours that is not above `limit`; `None` when it has none that
    /// low.
    pub fn highest_within(&self, limit: NetworkTier) -> Option<NetworkTier> {
        self.tiers.iter().copied().rfind(|tier| *tier <= limit)
    }
}

/// What a live card says about `network-tier/v1`, read for the call it is read for and never kept
/// (ADR 0008).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum NetworkListing {
    /// The card does not list the extension: a message to the agent carries no network tier.
    #[default]
    Absent,
    /// The card lists the extension with `params` the contract does not have. A message that names a
    /// tier, or that has a cap to keep, is refused; any other is plain.
    Malformed,
    /// The card lists the extension, well formed.
    Offered(NetworkOffer),
}

impl NetworkListing {
    /// The offer, when the card has a well-formed one.
    pub fn offer(&self) -> Option<&NetworkOffer> {
        match self {
            NetworkListing::Offered(offer) => Some(offer),
            NetworkListing::Absent | NetworkListing::Malformed => None,
        }
    }

    /// Whether the card honours `tier`.
    pub fn honours(&self, tier: NetworkTier) -> bool {
        self.offer().is_some_and(|offer| offer.honours(tier))
    }

    /// What a message that names no tier is sent under when the person's role goes no higher than
    /// `cap`: the highest tier the agent honours within the lower of its default and `cap`, or none
    /// when the card does not list the extension (the cap cannot be said to such an agent).
    ///
    /// # Errors
    /// [`NetworkCapRefusal`] when the agent has no tier that low, or lists the extension badly.
    pub fn under_cap(&self, cap: NetworkTier) -> Result<Option<NetworkTier>, NetworkCapRefusal> {
        match self {
            NetworkListing::Absent => Ok(None),
            NetworkListing::Malformed => Err(NetworkCapRefusal::Malformed(cap)),
            NetworkListing::Offered(offer) => offer
                .highest_within(offer.default.min(cap))
                .map(Some)
                .ok_or(NetworkCapRefusal::NoneWithin(cap)),
        }
    }
}

/// Why a message under a cap cannot be sent to an agent: nothing is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NetworkCapRefusal {
    /// The card lists `network-tier/v1` with parameters that cannot be read.
    #[error(
        "the agent lists network-tier/v1 with parameters that cannot be read, so the network tier \
         your role allows ('{0}' at most) cannot be given to it"
    )]
    Malformed(NetworkTier),
    /// Every tier the agent honours is above the cap.
    #[error("this agent has no network tier at or below '{0}', the most your role allows")]
    NoneWithin(NetworkTier),
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use serde_json::json;

    use super::*;

    fn offered(tiers: &[&str], default: &str) -> NetworkListing {
        NetworkListing::Offered(
            NetworkOffer::from_params(&json!({"tiers": tiers, "default": default})).unwrap(),
        )
    }

    #[test]
    fn a_tier_is_its_word_and_nothing_near_it_and_the_words_are_ordered() {
        for tier in NetworkTier::ALL {
            assert_eq!(NetworkTier::parse(tier.as_str()), Some(tier));
            assert_eq!(serde_json::to_value(tier).unwrap(), json!(tier.as_str()));
        }
        for near in ["Open", "allowlist", "allow_list", " open", "none", ""] {
            assert_eq!(NetworkTier::parse(near), None, "{near:?}");
            assert!(serde_json::from_value::<NetworkTier>(json!(near)).is_err());
        }
        assert!(NetworkTier::ALL.is_sorted());
    }

    #[test]
    fn an_offer_is_read_from_well_formed_params_and_from_nothing_else() {
        let offer = NetworkOffer::from_params(
            &json!({"tiers": ["open", "offline"], "default": "open", "x": 1}),
        )
        .unwrap();
        assert_eq!(offer.tiers(), [NetworkTier::Offline, NetworkTier::Open]);
        assert_eq!(offer.default_tier(), NetworkTier::Open);
        assert!(!offer.honours(NetworkTier::AllowList));
        for bad in [
            json!(null),
            json!({}),
            json!({"tiers": ["open"]}),
            json!({"tiers": [], "default": "open"}),
            json!({"tiers": "open", "default": "open"}),
            json!({"tiers": ["open", "open"], "default": "open"}),
            json!({"tiers": ["open", "wide"], "default": "open"}),
            json!({"tiers": ["open", 3], "default": "open"}),
            json!({"tiers": ["offline"], "default": "open"}),
        ] {
            assert_eq!(NetworkOffer::from_params(&bad), None, "{bad}");
        }
    }

    #[test]
    fn a_cap_gives_the_highest_tier_within_the_default_and_the_cap_and_fails_closed() {
        let all = offered(&["offline", "allow-list", "open"], "allow-list");
        assert_eq!(
            all.under_cap(NetworkTier::Offline),
            Ok(Some(NetworkTier::Offline))
        );
        // a cap above the default does not lift the agent past its default
        assert_eq!(
            all.under_cap(NetworkTier::Open),
            Ok(Some(NetworkTier::AllowList))
        );
        // the highest it honours, not the cap itself
        assert_eq!(
            offered(&["offline", "open"], "open").under_cap(NetworkTier::AllowList),
            Ok(Some(NetworkTier::Offline))
        );
        assert_eq!(
            offered(&["open"], "open").under_cap(NetworkTier::Offline),
            Err(NetworkCapRefusal::NoneWithin(NetworkTier::Offline))
        );
        assert_eq!(
            NetworkListing::Malformed.under_cap(NetworkTier::Offline),
            Err(NetworkCapRefusal::Malformed(NetworkTier::Offline))
        );
        assert_eq!(
            NetworkListing::Absent.under_cap(NetworkTier::Offline),
            Ok(None)
        );
    }

    #[test]
    fn an_empty_pin_writes_nothing_and_a_row_without_one_reads_as_empty() {
        assert_eq!(
            serde_json::to_value(NetworkPin::default()).unwrap(),
            json!({})
        );
        assert_eq!(
            serde_json::to_value(NetworkPin::tier(NetworkTier::AllowList)).unwrap(),
            json!({"networkTier": "allow-list"})
        );
        assert_eq!(
            serde_json::from_value::<NetworkPin>(json!({"networkTierCap": "offline"})).unwrap(),
            NetworkPin::cap(NetworkTier::Offline)
        );
        assert!(
            serde_json::from_value::<NetworkPin>(json!({}))
                .unwrap()
                .is_empty()
        );
    }
}
