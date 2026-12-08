use orch_core::Tier;

use crate::{TierError, TierQuery, TierSource};

/// A [`TierSource`] that answers one tier, or none, for everybody, whatever the stamp says.
#[derive(Debug, Clone, Default)]
pub struct FixedTier(pub Option<Tier>);

impl TierSource for FixedTier {
    async fn tier(&self, _query: &TierQuery<'_>) -> Result<Option<Tier>, TierError> {
        Ok(self.0.clone())
    }
}
