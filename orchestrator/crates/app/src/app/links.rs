//! A person's own links to external accounts, as `App` offers them to the routes (ADR 0064, decision 4):
//! list, start, complete, unlink. The flow itself (the provider's OAuth, the sealed tokens) is one adapter
//! crate behind [`LinkFlow`]; this file holds what is the application's: who may, what is said of a
//! deployment that links nothing, and the mapping of the flow's errors.
//!
//! | Call | Needs | When linking is not configured |
//! |---|---|---|
//! | [`my_links`](App::my_links) | any signed-in person | `available: false`, no store read |
//! | [`start_link`](App::start_link) | `account.link` | 404 |
//! | [`complete_link`](App::complete_link) | the person who started | 404 |
//! | [`unlink`](App::unlink) | any signed-in person (**never** `account.link`: what a person linked, they can remove) | 404 |
//!
//! Nothing here reads a token: the flow never hands one out.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use orch_core::{Timestamp, UserId};
use orch_ports::{
    AccountLink, Clock, LinkFlow, LinkFlowError, LinkProvider, LinkRemoved, LinkStart, Ports,
};

use super::App;
use crate::{AppError, Permission, Requester};

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// [`LinkFlow`], object safe, so that the application does not carry the adapter's type: every
/// [`LinkFlow`] is one.
pub trait LinkFlows: Send + Sync + 'static {
    /// See [`LinkFlow::providers`].
    fn providers(&self) -> Vec<LinkProvider>;
    /// See [`LinkFlow::status`].
    fn status<'a>(
        &'a self,
        owner: &'a UserId,
        provider: LinkProvider,
    ) -> Boxed<'a, Result<Option<AccountLink>, LinkFlowError>>;
    /// See [`LinkFlow::begin`].
    fn begin<'a>(
        &'a self,
        owner: &'a UserId,
        provider: LinkProvider,
        redirect_uri: &'a str,
        now: Timestamp,
    ) -> Boxed<'a, Result<LinkStart, LinkFlowError>>;
    /// See [`LinkFlow::complete`].
    fn complete<'a>(
        &'a self,
        owner: &'a UserId,
        provider: LinkProvider,
        code: &'a str,
        state: &'a str,
        now: Timestamp,
    ) -> Boxed<'a, Result<AccountLink, LinkFlowError>>;
    /// See [`LinkFlow::unlink`].
    fn unlink<'a>(
        &'a self,
        owner: &'a UserId,
        provider: LinkProvider,
        force: bool,
        now: Timestamp,
    ) -> Boxed<'a, Result<LinkRemoved, LinkFlowError>>;
}

impl<F: LinkFlow> LinkFlows for F {
    fn providers(&self) -> Vec<LinkProvider> {
        LinkFlow::providers(self)
    }

    fn status<'a>(
        &'a self,
        owner: &'a UserId,
        provider: LinkProvider,
    ) -> Boxed<'a, Result<Option<AccountLink>, LinkFlowError>> {
        Box::pin(LinkFlow::status(self, owner, provider))
    }

    fn begin<'a>(
        &'a self,
        owner: &'a UserId,
        provider: LinkProvider,
        redirect_uri: &'a str,
        now: Timestamp,
    ) -> Boxed<'a, Result<LinkStart, LinkFlowError>> {
        Box::pin(LinkFlow::begin(self, owner, provider, redirect_uri, now))
    }

    fn complete<'a>(
        &'a self,
        owner: &'a UserId,
        provider: LinkProvider,
        code: &'a str,
        state: &'a str,
        now: Timestamp,
    ) -> Boxed<'a, Result<AccountLink, LinkFlowError>> {
        Box::pin(LinkFlow::complete(self, owner, provider, code, state, now))
    }

    fn unlink<'a>(
        &'a self,
        owner: &'a UserId,
        provider: LinkProvider,
        force: bool,
        now: Timestamp,
    ) -> Boxed<'a, Result<LinkRemoved, LinkFlowError>> {
        Box::pin(LinkFlow::unlink(self, owner, provider, force, now))
    }
}

/// The accounts this deployment links (`links` of the configuration): the flow that does it. `None` in
/// the configuration of the application: nothing is linked.
#[derive(Clone)]
pub struct LinkSettings {
    flow: Arc<dyn LinkFlows>,
}

impl LinkSettings {
    /// Links through `flow`.
    pub fn new(flow: Arc<dyn LinkFlows>) -> Self {
        LinkSettings { flow }
    }
}

impl fmt::Debug for LinkSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LinkSettings")
            .field("providers", &self.flow.providers())
            .finish()
    }
}

/// What a person's link to one provider is now, as the listing says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkView {
    /// Whether the deployment links this provider at all.
    pub available: bool,
    /// The link, or `None` for a person who never linked or unlinked.
    pub link: Option<AccountLink>,
}

/// The person's links, for every provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MyLinks {
    /// GitHub.
    pub github: LinkView,
}

impl<P: Ports> App<P> {
    /// The settings of the links, when the deployment links accounts of `provider`.
    pub(super) fn link_flow(
        &self,
        provider: LinkProvider,
    ) -> Result<&Arc<dyn LinkFlows>, AppError> {
        self.cfg
            .links
            .as_ref()
            .filter(|links| links.flow.providers().contains(&provider))
            .map(|links| &links.flow)
            .ok_or(AppError::Link(LinkFlowError::NotConfigured))
    }

    /// Whether the deployment links accounts of `provider`.
    pub fn links_available(&self, provider: LinkProvider) -> bool {
        self.link_flow(provider).is_ok()
    }

    /// The caller's own links (`GET /api/me/links`). Nobody lists another person's: the call is
    /// keyed by the caller. It needs nothing beyond the access every route needs.
    ///
    /// # Errors
    /// [`AppError::Link`] with `Unavailable` when the store of links cannot be read now.
    pub async fn my_links(&self, who: &impl Requester) -> Result<MyLinks, AppError> {
        let github = match self.link_flow(LinkProvider::GitHub) {
            Ok(flow) => LinkView {
                available: true,
                link: flow
                    .status(who.user(), LinkProvider::GitHub)
                    .await
                    .map_err(AppError::Link)?,
            },
            Err(_) => LinkView {
                available: false,
                link: None,
            },
        };
        Ok(MyLinks { github })
    }

    /// Begins a link of the caller's account at `provider`: where to send the person. It needs the
    /// permission `account.link`.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without it; [`AppError::Link`] for a deployment that does not link
    /// `provider`, a redirect address it does not list, or a store that fails. The permission is
    /// checked first, so a person without it learns nothing of the configuration.
    pub async fn start_link(
        &self,
        who: &impl Requester,
        provider: LinkProvider,
        redirect_uri: &str,
    ) -> Result<LinkStart, AppError> {
        if !self.access(who).has(Permission::AccountLink) {
            return Err(AppError::missing_permission(Permission::AccountLink));
        }
        let flow = self.link_flow(provider)?;
        flow.begin(
            who.user(),
            provider,
            redirect_uri,
            self.ports().clock().now(),
        )
        .await
        .map_err(AppError::Link)
    }

    /// Completes the link the caller began: `code` and `state` are what the provider sent the browser
    /// back with. A `state` that is not the caller's, or is unknown, used or ended, is one answer.
    ///
    /// # Errors
    /// [`AppError::Link`]; see [`LinkFlowError`].
    pub async fn complete_link(
        &self,
        who: &impl Requester,
        provider: LinkProvider,
        code: &str,
        state: &str,
    ) -> Result<AccountLink, AppError> {
        let flow = self.link_flow(provider)?;
        flow.complete(
            who.user(),
            provider,
            code,
            state,
            self.ports().clock().now(),
        )
        .await
        .map_err(AppError::Link)
    }

    /// Unlinks the caller's account at `provider`: revokes it at the provider, then removes it. **No
    /// permission is needed**: a person whose `account.link` was taken away can still remove what they
    /// linked. With `force`, a provider that cannot be reached does not keep the link.
    ///
    /// # Errors
    /// [`AppError::Link`]; `ProviderUnavailable` without `force` when the revocation failed.
    pub async fn unlink(
        &self,
        who: &impl Requester,
        provider: LinkProvider,
        force: bool,
    ) -> Result<LinkRemoved, AppError> {
        let flow = self.link_flow(provider)?;
        flow.unlink(who.user(), provider, force, self.ports().clock().now())
            .await
            .map_err(AppError::Link)
    }
}
