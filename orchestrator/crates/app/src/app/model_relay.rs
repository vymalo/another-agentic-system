//! The model relay (`model-relay/v1`, ADR 0063,
//! [`docs/api/model-relay-v1.md`](../../../../../docs/api/model-relay-v1.md)): what a message to an
//! agent is given of it, and what a call is held to before it is forwarded.
//!
//! The surface `orch-surface-model-relay` reads the token and carries the bytes; what a call may do
//! is decided here, from the thread's own record and its usage, on every call and never from memory.

use orch_core::{
    AgentId, Caller, Input, MAX_USAGE_CALLS_PER_JOB, ModelId, ModelPick, PickListings,
    RELAY_TASK_PREFIX, RelayCall, RelayGrant, RelayOffer, SignedPrompt, ThreadId, ThreadRecord,
};
use orch_ports::{AgentCardInfo, Ports, ThreadStore as _, UsageLedger as _};

use crate::{Access, AgentScope, App, AppError};

/// The relay of a deployment (`modelRelay` of the configuration).
#[derive(Debug, Clone)]
pub struct ModelRelaySettings {
    /// The models it offers and the default.
    pub offer: RelayOffer,
    /// The agents that are given it when their card lists the extension (`modelRelay.agents`).
    pub agents: AgentScope,
    /// Most tokens every caller of one thread may spend through it, for the thread's life
    /// (`modelRelay.threadTokenBudget`). `None`: no bound but the person's own limits.
    pub thread_tokens: Option<u64>,
}

/// Whether a call of the relay may be made now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelaySeat {
    /// It may, for the person whose signed prompt this is. `None`: the message had none, and
    /// nothing can be billed.
    Open(Option<Box<SignedPrompt>>),
    /// It may not.
    Closed(RelayClosed),
}

/// Why a call is not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayClosed {
    /// The task the token was minted for is over, or the ask is.
    TaskOver,
    /// The agent is not given the relay any more: the deployment took it off the list.
    NotGiven,
    /// The thread used the tokens its budget allows.
    BudgetSpent,
    /// The person used the tokens their limits allow: the job is stopped.
    PersonLimit,
    /// The job made as many calls as one job may.
    TooManyCalls,
}

impl<P: Ports> App<P> {
    /// The relay as `agent` is given it, when it is.
    fn relay_for(&self, agent: &AgentId) -> Option<&ModelRelaySettings> {
        self.cfg
            .model_relay
            .as_ref()
            .filter(|relay| relay.agents.admits(agent))
    }

    /// The models of the relay the person's roles leave them through `agent`: `None` when there is
    /// no relay or no role limits them. It does not ask whether `agent` is given the relay: one that is
    /// not may ask one that is, and the limit goes with the message.
    pub(crate) fn relay_models_of(
        &self,
        access: &Access<'_>,
        agent: &AgentId,
    ) -> Option<Vec<ModelId>> {
        self.cfg.model_relay.as_ref()?;
        access
            .models_for(agent)
            .map(|models| models.into_iter().collect())
    }

    /// Writes on `pick`, the pick of a message to `agent`, what the person's roles leave of the relay's
    /// models: for the agent, and for the agents that are asked while it works.
    pub(crate) fn limit_models(&self, access: &Access<'_>, agent: &AgentId, pick: &mut ModelPick) {
        let limit = orch_core::ModelLimit {
            allowed: self.relay_models_of(access, agent),
            asked: self
                .cfg
                .model_relay
                .as_ref()
                .and_then(|_| access.models_asked())
                .map(|models| models.into_iter().collect()),
        };
        pick.limit = (limit != orch_core::ModelLimit::default()).then(|| Box::new(limit));
    }

    /// The models `agent` takes from the relay for a person who may use `allowed`: `None` when its
    /// card does not list the extension, there is no relay for it, or the roles leave no model.
    pub(crate) fn relay_offer_of(
        &self,
        agent: &AgentId,
        allowed: Option<&[ModelId]>,
        card: &AgentCardInfo,
    ) -> Option<RelayOffer> {
        self.relay_for(agent)
            .filter(|_| card.offers(orch_core::KnownExtension::ModelRelay))
            .and_then(|relay| relay.offer.within(allowed))
    }

    /// The models and efforts a person may pick of `agent`: its card's own, or the relay's when it
    /// takes its models from there.
    pub(crate) fn pick_listings_of(
        &self,
        access: &Access<'_>,
        agent: &AgentId,
        card: &AgentCardInfo,
    ) -> PickListings {
        let allowed = self.relay_models_of(access, agent);
        match self.relay_offer_of(agent, allowed.as_deref(), card) {
            Some(offer) => card.pick.through_relay(&offer),
            None => card.pick.clone(),
        }
    }

    /// What a message to `agent` is given of the relay: the models the pick of the message was
    /// pinned with, and the pick when it is one of them. The adapter uses it only when the card it
    /// reads for the send lists the extension. An asked agent is given no pick.
    ///
    /// `pick` is the message's or, for what continues a job without naming one (a card's action, an
    /// approval, an ask), the **job's**: the ceiling of the person's roles is written on it, and a
    /// send that has none to give would give every model.
    pub(crate) fn relay_grant(
        &self,
        thread: ThreadId,
        job: u32,
        agent: &AgentId,
        caller: Caller,
        depth: u8,
        pick: Option<&ModelPick>,
    ) -> Option<RelayGrant> {
        let allowed = pick.and_then(|p| match caller {
            Caller::Main => p.allowed(),
            Caller::Ask(_) => p.allowed_asked(),
        });
        let offer = self.relay_for(agent)?.offer.within(allowed)?;
        let pick = pick
            .filter(|_| caller == Caller::Main)
            .and_then(|p| p.model.clone())
            .filter(|model| offer.offers(model));
        Some(RelayGrant {
            thread,
            job,
            agent: agent.clone(),
            caller,
            depth,
            offer,
            pick,
        })
    }

    /// Whether the caller a relay token names may call now, read from the thread as it is: its job
    /// runs, the ask is not over, the thread is under its budget and the person under their limits.
    ///
    /// A person over their limits has their job stopped, as at any other safe point
    /// ([`enforce_run_limit`](Self::enforce_run_limit)); a thread over its budget has it said in the
    /// log, once per job.
    ///
    /// # Errors
    /// [`AppError`] when the store cannot answer: no call is made then.
    pub async fn relay_seat(
        &self,
        thread: ThreadId,
        job: u32,
        agent: &AgentId,
        caller: Caller,
    ) -> Result<RelaySeat, AppError> {
        let closed = |why| Ok(RelaySeat::Closed(why));
        let Some(relay) = self.relay_for(agent) else {
            return closed(RelayClosed::NotGiven);
        };
        let Some(record) = self.ports.store().get_thread(None, thread).await? else {
            return closed(RelayClosed::TaskOver);
        };
        if !works(&record, job, agent, caller) {
            return closed(RelayClosed::TaskOver);
        }
        if record.job.limit_stopped {
            return closed(RelayClosed::PersonLimit);
        }
        if record.job.usage.calls() >= MAX_USAGE_CALLS_PER_JOB {
            return closed(RelayClosed::TooManyCalls);
        }
        if let Some(budget) = relay.thread_tokens
            && self.relay_tokens_of(&record).await? >= budget
        {
            let key = format!("relay-budget:{job}");
            self.apply(
                thread,
                Input::RelayBudgetSpent { job },
                Some(key),
                None,
                None,
            )
            .await?;
            return closed(RelayClosed::BudgetSpent);
        }
        // Asked here and not of `enforce_run_limit`, which answers whether it stopped the job: a job
        // that waits for the person is not stopped, and may spend nothing more all the same.
        if self.cap_is_spent(&record).await? {
            Box::pin(self.enforce_run_limit(thread, None)).await?;
            return closed(RelayClosed::PersonLimit);
        }
        Ok(RelaySeat::Open(
            // in a chat of a shared project with the owner's statement, and nothing while the project is paused
            self.thread_signed_prompt(thread).await?.map(Box::new),
        ))
    }

    /// Whether the caller a relay token names still works on its job: asked while an answer passes,
    /// so that a job that ended ends its calls.
    ///
    /// # Errors
    /// [`AppError`] when the store cannot answer.
    pub async fn relay_works(
        &self,
        thread: ThreadId,
        job: u32,
        agent: &AgentId,
        caller: Caller,
    ) -> Result<bool, AppError> {
        let record = self.ports.store().get_thread(None, thread).await?;
        Ok(record.is_some_and(|record| works(&record, job, agent, caller)))
    }

    /// The tokens every caller of the thread spent through the relay: the sum of the ledger's rows
    /// of its relayed calls.
    async fn relay_tokens_of(&self, thread: &ThreadRecord) -> Result<u64, AppError> {
        let rows = self
            .ports
            .store()
            .thread_rows(&thread.owner, thread.id)
            .await?;
        Ok(rows
            .iter()
            .filter(|row| row.key.task.starts_with(RELAY_TASK_PREFIX))
            .flat_map(|row| &row.tokens)
            .fold(0, |sum, model| {
                sum.saturating_add(model.tokens.total_tokens)
            }))
    }

    /// Records one call the relay forwarded, once however often it is asked to, and holds the person
    /// to their limits with it.
    ///
    /// # Errors
    /// [`AppError`] when it cannot be written; the caller tries again.
    pub async fn record_relay_call(
        &self,
        thread: ThreadId,
        call: RelayCall,
    ) -> Result<(), AppError> {
        let key = format!("relay:{}", call.call);
        match self
            .apply(
                thread,
                Input::RelayUsage(Box::new(call)),
                Some(key),
                None,
                None,
            )
            .await
        {
            Ok(_) => {}
            // the thread was erased while its agent waited for the model
            Err(AppError::NotFound) => return Ok(()),
            Err(e) => return Err(e),
        }
        Box::pin(self.enforce_run_limit(thread, None))
            .await
            .map(drop)
    }
}

/// Whether the caller still works on `job` of `thread`.
fn works(thread: &ThreadRecord, job: u32, agent: &AgentId, caller: Caller) -> bool {
    if thread.state.is_terminal() || thread.job.number != job {
        return false;
    }
    match caller {
        Caller::Main => &thread.target.agent_id == agent,
        Caller::Ask(n) => thread
            .job
            .asks
            .iter()
            .any(|ask| ask.n == n && &ask.agent == agent && ask.is_running()),
    }
}
