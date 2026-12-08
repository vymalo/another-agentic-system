//! The `TierSource` port: which tier a person is on, for the optional limit of their cloud agents
//! (ADR 0131, decision 4).
//!
//! The tier is a deployment's word. This code names none, and a deployment without a limit never
//! asks. [`StampTier`] reads it from the identity stamp of the edge in front of the orchestrator:
//! the application hands it the value of the header the configuration names, and only for a request
//! the edge authenticated. A later source (a billing service, say) is another implementation.
//!
//! **No tier is not a tier.** A source that cannot say returns `Ok(None)`, and the caller gives the
//! person the limit of an unknown tier (fail closed). A source that fails returns an error.

use std::future::Future;

use orch_core::{BoxError, Classify, ErrorClass, Tier, UserId};

/// What a source may read to answer: the person, and what the edge stamped.
#[derive(Debug, Clone, Copy)]
pub struct TierQuery<'a> {
    /// The person.
    pub user: &'a UserId,
    /// The value of the stamp's tier header, when the edge authenticated the request and stamped
    /// one. `None` for any other request.
    pub stamp: Option<&'a str>,
}

/// Why a source could not answer. It names nobody.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum TierError {
    /// The source could not be reached or failed.
    #[error("the tier source is unavailable")]
    Unavailable {
        /// The driver's error.
        #[source]
        source: BoxError,
    },
}

impl Classify for TierError {
    fn class(&self) -> ErrorClass {
        match self {
            TierError::Unavailable { .. } => ErrorClass::Transient,
        }
    }
}

/// Which tier a person is on.
pub trait TierSource: Send + Sync + 'static {
    /// The person's tier, or `None` when the source does not say. Never another person's.
    ///
    /// # Errors
    /// [`TierError::Unavailable`] when the source fails.
    fn tier(
        &self,
        query: &TierQuery<'_>,
    ) -> impl Future<Output = Result<Option<Tier>, TierError>> + Send;
}

/// The tier the edge stamped: the stamp's value when it is a [`Tier`], else none. It never fails and
/// asks nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct StampTier;

impl TierSource for StampTier {
    async fn tier(&self, query: &TierQuery<'_>) -> Result<Option<Tier>, TierError> {
        Ok(query.stamp.and_then(|value| Tier::parse(value).ok()))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_stamp_is_the_tier_when_it_has_the_shape_of_one() {
        let user = UserId::new("someone");
        let ask = |stamp| async move {
            StampTier
                .tier(&TierQuery {
                    user: &UserId::new("someone"),
                    stamp,
                })
                .await
                .unwrap()
        };
        assert_eq!(
            ask(Some("standard")).await,
            Some(Tier::parse("standard").unwrap())
        );
        assert_eq!(ask(None).await, None);
        assert_eq!(ask(Some("")).await, None);
        assert_eq!(ask(Some("Not A Tier")).await, None);
        assert_eq!(user.as_str(), "someone");
    }
}
