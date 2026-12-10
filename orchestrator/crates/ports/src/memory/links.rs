//! An in-memory store of account links: the reference implementation of the conformance suite
//! (`account_links_conformance!`), and what a test of the application or the API puts in the
//! bundle. It keeps the non-secret facts only, as the port does.

use std::collections::HashMap;
use std::sync::Arc;

use jiff::Timestamp;
use orch_cell::Cell;
use orch_core::UserId;

use crate::{
    AccountLink, AccountLinkError, AccountLinks, ExternalId, ExternalLogin, LinkProvider,
    LinkState, NoAccountLinks,
};

#[derive(Debug, Default)]
struct State {
    /// One link per person and provider.
    by_owner: HashMap<(UserId, LinkProvider), AccountLink>,
    /// Who holds an account: the unique `(provider, id)`.
    by_account: HashMap<(LinkProvider, ExternalId), UserId>,
    down: bool,
}

/// The in-memory [`AccountLinks`]. Cheap to clone: clones share the links, so a test keeps one to
/// look into while the application holds another.
#[derive(Debug, Clone, Default)]
pub struct MemoryAccountLinks {
    state: Arc<Cell<State>>,
}

impl MemoryAccountLinks {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    fn up(&self) -> Result<&Cell<State>, AccountLinkError> {
        if self.state.with(|state| state.down) {
            return Err(AccountLinkError::unavailable(
                "the in-memory store was taken down",
            ));
        }
        Ok(self.state.as_ref())
    }

    /// Makes every call fail as a store that cannot be reached would until it is set up again;
    /// nothing is lost.
    pub fn set_down(&self, down: bool) {
        self.state.with(|state| state.down = down);
    }

    /// How many links are kept, of every person.
    pub fn len(&self) -> usize {
        self.state.with(|state| state.by_owner.len())
    }

    /// Whether no link is kept.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// What a bundle of the in-memory kind puts where the deployment links no accounts: a store that is
/// down, so it refuses as [`NoAccountLinks`] does.
impl From<NoAccountLinks> for MemoryAccountLinks {
    fn from(_: NoAccountLinks) -> Self {
        let store = MemoryAccountLinks::new();
        store.set_down(true);
        store
    }
}

impl AccountLinks for MemoryAccountLinks {
    async fn get(
        &self,
        owner: &UserId,
        provider: LinkProvider,
    ) -> Result<Option<AccountLink>, AccountLinkError> {
        Ok(self
            .up()?
            .with(|kept| kept.by_owner.get(&(owner.clone(), provider)).cloned()))
    }

    async fn put(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        id: ExternalId,
        login: &ExternalLogin,
        now: Timestamp,
    ) -> Result<AccountLink, AccountLinkError> {
        self.up()?.with(|kept| {
            if kept
                .by_account
                .get(&(provider, id))
                .is_some_and(|holder| holder != owner)
            {
                return Err(AccountLinkError::AccountTaken);
            }
            // the account the person leaves is free from now on
            if let Some(earlier) = kept.by_owner.remove(&(owner.clone(), provider)) {
                kept.by_account.remove(&(provider, earlier.id()));
            }
            let link = AccountLink::from_stored(
                owner.clone(),
                provider,
                id,
                login.clone(),
                LinkState::Linked,
                now,
                now,
            );
            kept.by_account.insert((provider, id), owner.clone());
            kept.by_owner
                .insert((owner.clone(), provider), link.clone());
            Ok(link)
        })
    }

    async fn mark_needs_relink(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        id: ExternalId,
        now: Timestamp,
    ) -> Result<bool, AccountLinkError> {
        self.up()?.with(|kept| {
            let Some(link) = kept.by_owner.get(&(owner.clone(), provider)) else {
                return Ok(false);
            };
            if link.id() != id || link.state() != LinkState::Linked {
                return Ok(false);
            }
            let marked = AccountLink::from_stored(
                owner.clone(),
                provider,
                id,
                link.login().clone(),
                LinkState::NeedsRelink,
                link.linked_at(),
                now,
            );
            kept.by_owner.insert((owner.clone(), provider), marked);
            Ok(true)
        })
    }

    async fn remove(
        &self,
        owner: &UserId,
        provider: LinkProvider,
    ) -> Result<bool, AccountLinkError> {
        self.up()?.with(|kept| {
            let Some(earlier) = kept.by_owner.remove(&(owner.clone(), provider)) else {
                return Ok(false);
            };
            kept.by_account.remove(&(provider, earlier.id()));
            Ok(true)
        })
    }
}
