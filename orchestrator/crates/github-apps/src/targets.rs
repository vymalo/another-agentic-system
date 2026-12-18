//! [`KombiTargets`]: which Kombi an App's event is for (ADR 0135, `routing.md`).

use futures::future::BoxFuture;
use orch_core::{AgentId, is_valid_agent_id};
use orch_ports::{GithubAppsError, GithubEvent, GithubTarget, GithubTargets};

/// An App for one Kombi is for that Kombi, whatever the label says. An App for the person is for the Kombi the label `kombi:<name>` names,
/// else for the person's default agent. The name goes through the agent rules of the thread (the person must be
/// allowed to use the agent), so a label cannot reach an agent the person could not.
#[derive(Debug, Clone)]
pub struct KombiTargets {
    label: String,
    default_agent: Option<AgentId>,
}

impl KombiTargets {
    /// `label` is the start label (`kombi`), whose `<label>:<name>` form picks a Kombi; `default_agent` is where
    /// an App of a person goes when no label picks one (`None`: such an event starts nothing).
    pub fn new(label: impl Into<String>, default_agent: Option<AgentId>) -> Self {
        Self {
            label: label.into().to_lowercase(),
            default_agent,
        }
    }

    fn named(&self, event: &GithubEvent) -> Option<AgentId> {
        let label = event.label.as_deref()?.to_lowercase();
        let name = label.strip_prefix(&format!("{}:", self.label))?;
        is_valid_agent_id(name).then(|| AgentId::new(name))
    }
}

impl GithubTargets for KombiTargets {
    fn target<'a>(
        &'a self,
        event: &'a GithubEvent,
    ) -> BoxFuture<'a, Result<Option<GithubTarget>, GithubAppsError>> {
        Box::pin(async move {
            // An App made for one Kombi is that Kombi's, whatever the label says; the label picks among the
            // Kombis of an App made for the person.
            let agent = event
                .kombi
                .as_deref()
                .filter(|k| is_valid_agent_id(k))
                .map(AgentId::new)
                .or_else(|| self.named(event))
                .or_else(|| self.default_agent.clone());
            Ok(agent.map(|agent| GithubTarget { agent, team: None }))
        })
    }
}
