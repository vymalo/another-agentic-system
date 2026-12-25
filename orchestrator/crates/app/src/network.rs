//! The network tier of a message (ADR 0062, `network-tier/v1`,
//! [`docs/api/network-tier-v1.md`](../../../../docs/api/network-tier-v1.md)): what is checked about
//! it **before anything is written**, and what the dispatcher asks of the live card when it sends.
//!
//! It follows the access tier (`crate::tier`) step by step, on another axis. The orchestrator
//! enforces no tier: the agent does. A named tier is one of three words ([`parse`], **400**), within
//! the cap of the person's roles (`auth.roles.<role>.maxNetworkTier`, **422**) and honoured by the
//! live card of the thread's agent (**422**; **503** when it cannot be read). It is never silently
//! dropped: that would give the network to an agent a person asked to work without. An agent another
//! agent asks is sent none (decision 6).

use orch_core::{AgentId, NetworkListing, NetworkPin, NetworkTier};
use orch_ports::{AgentEndpoint, AgentError, Ports};
use serde_json::Value;

use crate::{Access, App, AppError};

/// The key of a run's `forwardedProps` that carries the message's network tier
/// (`network-tier/v1`): one of `offline`, `allow-list`, `open`.
pub const THREAD_NETWORK_KEY: &str = "vymalo.networkTier";

/// Why a network tier was refused before it could be checked against anything: **400**.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct NetworkTierError(String);

impl From<NetworkTierError> for AppError {
    fn from(error: NetworkTierError) -> Self {
        AppError::Invalid(error.0)
    }
}

/// Reads `forwardedProps["vymalo.networkTier"]`: one of the three words, spelled exactly, or `null`
/// for none.
///
/// # Errors
/// [`NetworkTierError`] for anything else.
pub fn parse(value: &Value) -> Result<Option<NetworkTier>, NetworkTierError> {
    match value {
        Value::Null => Some(None),
        Value::String(word) => NetworkTier::parse(word).map(Some),
        _ => None,
    }
    .ok_or_else(|| {
        NetworkTierError(format!(
            "{THREAD_NETWORK_KEY} must be one of {}",
            NetworkTier::ALL.map(NetworkTier::as_str).join(", ")
        ))
    })
}

impl<P: Ports> App<P> {
    /// The network tier a message is written and sent under (ADR 0062): the **one** place that
    /// decides it. `named` is the tier the person named; `inherited` is the tier of the job (or of
    /// the message an edit replaces) that a message which cannot name one continues.
    ///
    /// * A **named** tier must be within the person's cap for this agent and honoured by the live
    ///   card. It is returned as it is.
    /// * An **inherited** tier is lowered to the cap and to the highest tier the card still honours,
    ///   never raised; with none that low nothing is written.
    /// * **Neither**: with no cap the answer is none and no card is read. With a cap the message is
    ///   given the highest tier the card offers within the lower of its default and the cap, or the
    ///   cap itself when the card offers none (see [`NetworkPin`]).
    ///
    /// # Errors
    /// [`AppError::Unprocessable`] as above, [`AppError::CardUnavailable`] when a card that is
    /// needed cannot be read, and [`AppError::RegistryUnavailable`].
    pub(crate) async fn resolve_network(
        &self,
        access: &Access<'_>,
        agent: &AgentId,
        named: Option<NetworkTier>,
        inherited: Option<NetworkTier>,
    ) -> Result<NetworkPin, AppError> {
        let id = self.canonical_agent(agent);
        let cap = access.max_network_tier_for(&id);
        if let Some(tier) = named {
            if cap.is_some_and(|cap| tier > cap) {
                return Err(AppError::Unprocessable(format!(
                    "the network tier '{tier}' is above what your role allows"
                )));
            }
        } else if inherited.is_none() && cap.is_none() {
            return Ok(NetworkPin::default());
        }
        let lowered = inherited.map(|chosen| cap.map_or(chosen, |cap| chosen.min(cap)));
        let Some(entry) = self.resolve_agent(&id).await? else {
            // an agent that is not there is refused when the message is sent: what the person's
            // last choice or their cap asks for is kept for that send, never dropped
            return match (named, lowered) {
                (Some(tier), _) => Err(not_taken(tier)),
                (None, Some(tier)) => Ok(NetworkPin::tier(tier)),
                (None, None) => Ok(NetworkPin { tier: None, cap }),
            };
        };
        let listing = match self.card_network_listing(&entry.endpoint).await {
            Ok(listing) => listing,
            Err(error) => {
                tracing::warn!(agent = %id, error = %orch_core::report(&error), "the agent card could not be read to decide the network tier");
                return Err(AppError::CardUnavailable { agent: id });
            }
        };
        if let Some(tier) = named {
            return if listing.honours(tier) {
                Ok(NetworkPin::tier(tier))
            } else {
                Err(not_taken(tier))
            };
        }
        if let Some(limit) = lowered {
            return listing
                .offer()
                .and_then(|offer| offer.highest_within(limit))
                .map(NetworkPin::tier)
                .ok_or_else(|| {
                    AppError::Unprocessable(format!(
                        "this agent has no network tier at or below '{limit}' any more, so the \
                         choice of this chat cannot be kept: start a new chat"
                    ))
                });
        }
        let Some(cap) = cap else {
            return Ok(NetworkPin::default());
        };
        match listing.under_cap(cap) {
            Ok(Some(tier)) => Ok(NetworkPin::tier(tier)),
            Ok(None) => Ok(NetworkPin::cap(cap)),
            Err(refusal) => Err(AppError::Unprocessable(refusal.to_string())),
        }
    }

    /// What a message is **sent** under, decided by the live card of `endpoint`, read now: the
    /// dispatcher's half of [`App::resolve_network`]. `pin` is what the message was written with.
    ///
    /// The answer holds the tier to send, or, for a card that lists no tier, the cap: the adapter
    /// reads the card again and refuses (retryably) a plain message to an agent that lists tiers by
    /// then. An empty pin reads no card.
    ///
    /// # Errors
    /// [`AgentError::Unsupported`] when the card no longer honours the tier, has none within the
    /// cap, or lists the extension badly: nothing is sent, and the work fails. The error of the read
    /// when the card could not be read.
    pub(crate) async fn network_for_send(
        &self,
        endpoint: &AgentEndpoint,
        pin: NetworkPin,
    ) -> Result<NetworkPin, AgentError> {
        if pin.is_empty() {
            return Ok(pin);
        }
        let listing = self.card_network_listing(endpoint).await?;
        match (pin.tier, pin.cap) {
            (Some(tier), _) if listing.honours(tier) => Ok(NetworkPin::tier(tier)),
            (Some(tier), _) => Err(AgentError::Unsupported(format!(
                "the agent no longer takes the network tier '{tier}'"
            ))),
            (None, Some(cap)) => match listing.under_cap(cap) {
                Ok(Some(tier)) => Ok(NetworkPin::tier(tier)),
                Ok(None) => Ok(pin),
                Err(refusal) => Err(AgentError::Unsupported(refusal.to_string())),
            },
            (None, None) => Ok(pin),
        }
    }

    /// What the live card of `endpoint` says about `network-tier/v1`, read **now**.
    async fn card_network_listing(
        &self,
        endpoint: &AgentEndpoint,
    ) -> Result<NetworkListing, AgentError> {
        Ok(self.read_card_in_time(endpoint).await?.network_tier)
    }
}

fn not_taken(tier: NetworkTier) -> AppError {
    AppError::Unprocessable(format!(
        "this agent does not take the network tier '{tier}'"
    ))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_network_tier_is_one_of_three_words_or_none_and_anything_else_names_the_key() {
        assert_eq!(parse(&json!(null)), Ok(None));
        for tier in NetworkTier::ALL {
            assert_eq!(parse(&json!(tier.as_str())), Ok(Some(tier)));
        }
        for bad in [
            json!(1),
            json!([]),
            json!({"tier": "open"}),
            json!("Open"),
            json!(""),
        ] {
            let error = parse(&bad).unwrap_err();
            assert!(
                error.to_string().contains(THREAD_NETWORK_KEY)
                    && error.to_string().contains("offline, allow-list, open"),
                "{bad}: {error}"
            );
            assert!(matches!(AppError::from(error), AppError::Invalid(_)));
        }
    }
}
