//! Who the person is, for the assertion of `identity/v1` (ADR 0064): what the dispatcher reads when it
//! sends, and what it refuses to guess.
//!
//! The dispatcher gives the A2A adapter a non-secret [`IdentityGrant`]: the thread's owner and, only
//! for an agent the deployment names, the person's link to a GitHub account, **read now**, at the
//! send. A store that cannot be read fails the send ([`AgentError::Unavailable`], retried), and a
//! failure is never turned into "unlinked": an agent told the person never linked would refuse them
//! with a step they cannot follow, or, in a mode that lets unlinked people read, act for them
//! (ADR 0064, "When something fails"). Nothing here records a link in the log (invariant 3, amended
//! by ADR 0064).

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use orch_core::{
    AgentId, Caller, IdentityClaim, IdentityGrant, IdentityPolicy, LinkClaim, ThreadId, UserId,
};
use orch_ports::{AccountLinks, AgentError, LinkProvider, LinkState, Ports};

use super::App;

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The person's link to a GitHub account as the assertion says it: what [`IdentitySettings`] reads
/// through. Object safe, so that the application does not carry the store's type; every
/// [`AccountLinks`] store is one.
pub trait LinkSource: Send + Sync + 'static {
    /// The person's GitHub link: `None` when they never linked or unlinked. An `Err` is a store that
    /// could not answer, which is **not** `None`; the text holds no owner, id or login.
    fn github<'a>(&'a self, owner: &'a UserId) -> Boxed<'a, Result<Option<LinkClaim>, String>>;
}

impl<L: AccountLinks> LinkSource for L {
    fn github<'a>(&'a self, owner: &'a UserId) -> Boxed<'a, Result<Option<LinkClaim>, String>> {
        Box::pin(async move {
            let link = self
                .get(owner, LinkProvider::GitHub)
                .await
                .map_err(|e| e.to_string())?;
            Ok(link.map(|link| match link.state() {
                LinkState::Linked => LinkClaim::Linked {
                    id: link.id().get(),
                    login: link.login().as_str().to_owned(),
                },
                LinkState::NeedsRelink => LinkClaim::NeedsRelink,
                // a state this build does not know is read as the safe one: the person links again
                _ => LinkClaim::NeedsRelink,
            }))
        })
    }
}

/// What the dispatcher tells each agent of the person (`person` of the configuration): the deployment's
/// rule, and the store the link is read from when linking is configured.
#[derive(Clone, Default)]
pub struct IdentitySettings {
    policy: IdentityPolicy,
    links: Option<Arc<dyn LinkSource>>,
}

impl IdentitySettings {
    /// Settings with a policy and no store of links: no person can have linked an account, so none is
    /// said to have.
    pub fn new(policy: IdentityPolicy) -> Self {
        IdentitySettings {
            policy,
            links: None,
        }
    }

    /// Reads the person's link from `store` when the policy names the agent.
    #[must_use]
    pub fn with_links(mut self, store: impl AccountLinks) -> Self {
        self.links = Some(Arc::new(store));
        self
    }

    /// Reads the person's link from `source`: the same, for a source that is already shared.
    #[must_use]
    pub fn with_link_source(mut self, source: Arc<dyn LinkSource>) -> Self {
        self.links = Some(source);
        self
    }
}

impl fmt::Debug for IdentitySettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IdentitySettings")
            .field("policy", &self.policy)
            .field("links", &self.links.is_some())
            .finish()
    }
}

impl<P: Ports> App<P> {
    /// The grant of the assertion for a message to `agent` on `thread`, or `None` when the deployment
    /// configures no assertion (`person` is absent).
    ///
    /// # Errors
    /// [`AgentError::Unavailable`] when the person's link must be told to the agent and the store
    /// cannot answer: the send waits and is retried, and nothing says "unlinked".
    pub(crate) async fn identity_grant(
        &self,
        thread: ThreadId,
        job: u32,
        agent: &AgentId,
        owner: &UserId,
        caller: Caller,
        depth: u8,
    ) -> Result<Option<IdentityGrant>, AgentError> {
        let Some(settings) = &self.cfg.identity else {
            return Ok(None);
        };
        let mut grant = IdentityGrant {
            thread,
            job,
            agent: agent.clone(),
            caller,
            depth,
            owner: owner.clone(),
            github: None,
        };
        if let (true, Some(links)) = (
            settings.policy.wants(agent, IdentityClaim::Github),
            &settings.links,
        ) {
            grant.github = links.github(owner).await.map_err(|detail| {
                tracing::warn!(%thread, %agent, detail, "the person's link could not be read; the send waits");
                AgentError::Unavailable {
                    detail: "the store of account links could not be read".to_owned(),
                }
            })?;
        }
        Ok(Some(grant))
    }
}
