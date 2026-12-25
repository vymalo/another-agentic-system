//! The proof before a first run (issue #295; `signup.mode: verify` of the configuration). **Off unless the
//! mode is written**: without it nothing here runs, no store is read and no hook is asked.
//!
//! Sign-up stays open: everybody who signed in may talk to an agent that runs no commands. Before a person's
//! **first run on an agent that needs a proof** the orchestrator asks the operator's hook
//! ([`FirstRunHook`]) once, and keeps an `allow` for good.
//!
//! # Which agents need a proof
//!
//! - An agent of the person's own: a cloud agent they made, or one the deployment makes for each person.
//! - Every agent whose live card (or, for a card that says nothing, the operator's `agents[].sandbox`) does
//!   not declare the environment `none`. An agent that declares nothing needs one: the operator states
//!   `none` for the agents that only talk.
//!
//! # Who is asked, and when
//!
//! A person whose roles hold `admin` is never asked about. Anybody else is looked up in the store first
//! ([`ProofStore`]), then the hook decides: `allow` is recorded and the work goes on; `deny` is 403
//! `verification_required`, recorded nowhere, so the next attempt asks again; no valid answer is 503
//! `signup_hook_unavailable`. A store that cannot answer is 503 `signup_unavailable`. Nothing is written and
//! no agent is asked before the answer, and an agent of the person's own is not made or woken for them.
//!
//! The kill switch comes before all of this: a person who is blocked is refused, proven or not.
//!
//! # The agents a job starts later
//!
//! A job of a person who is not proven says so ([`Unproven`]), and the dispatcher holds every agent the job
//! starts to the same question (an asked agent, a team member, the verifier), so that no agent that only talks
//! is a way around it.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use jiff::Timestamp;
use orch_core::{AgentId, CloudAgentId, SandboxDeclaration, ThreadRecord, Unproven, UserId};
use orch_ports::{AgentEndpoint, Clock as _, Ports, SignupError, SignupProofs};
use orch_signup_hook::{FirstRun, FirstRunHook, Verdict};

use super::App;
use super::signup::{SignupRefusal, store_error};
use crate::{Access, AppError, CloudAgentRefusal, Permission, Requester};

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The store of proven people, object safe, so that the application does not carry the adapter's type. Every
/// [`SignupProofs`] is one.
pub trait ProofStore: Send + Sync + 'static {
    /// See [`SignupProofs::is_proven`].
    fn is_proven<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<bool, SignupError>>;
    /// See [`SignupProofs::record`].
    fn record<'a>(
        &'a self,
        person: &'a UserId,
        at: Timestamp,
    ) -> Boxed<'a, Result<(), SignupError>>;
    /// See [`SignupProofs::erase_person`].
    fn erase_person<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<u64, SignupError>>;
}

impl<S: SignupProofs> ProofStore for S {
    fn is_proven<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<bool, SignupError>> {
        Box::pin(SignupProofs::is_proven(self, person))
    }
    fn record<'a>(
        &'a self,
        person: &'a UserId,
        at: Timestamp,
    ) -> Boxed<'a, Result<(), SignupError>> {
        Box::pin(SignupProofs::record(self, person, at))
    }
    fn erase_person<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<u64, SignupError>> {
        Box::pin(SignupProofs::erase_person(self, person))
    }
}

/// The proof before a first run: where the proven people are kept and whom to ask. `None` in
/// [`AppConfig`](crate::AppConfig) (the default): nobody needs a proof. There is no such thing as settings
/// without a hook: the mode means nothing without one.
#[derive(Clone)]
pub struct ProofSettings {
    store: Arc<dyn ProofStore>,
    hook: Arc<dyn FirstRunHook>,
}

impl ProofSettings {
    /// Asks `hook`, and keeps whom it allowed in `store`.
    pub fn new(store: impl SignupProofs, hook: Arc<dyn FirstRunHook>) -> Self {
        ProofSettings {
            store: Arc::new(store),
            hook,
        }
    }
}

impl fmt::Debug for ProofSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProofSettings").finish_non_exhaustive()
    }
}

impl<P: Ports> App<P> {
    /// Whether the person still has to prove who they are: `None` when the mode is off, for an `admin` and for
    /// a person who is recorded, and else what the hook is told of them later.
    ///
    /// # Errors
    /// [`AppError::Signup`] with [`SignupRefusal::Unavailable`] when the store cannot answer.
    pub(super) async fn unproven(
        &self,
        access: &Access<'_>,
        who: &impl Requester,
    ) -> Result<Option<Unproven>, AppError> {
        let Some(settings) = self.cfg.proof.as_ref() else {
            return Ok(None);
        };
        if access.has(Permission::Admin)
            || settings
                .store
                .is_proven(who.user())
                .await
                .map_err(store_error)?
        {
            return Ok(None);
        }
        Ok(Some(Unproven {
            subject: who.subject().map(str::to_owned),
        }))
    }

    /// The question for an agent of the person's own, asked **before** that agent is made or woken. For any
    /// other agent it does nothing: its card is read by [`check_sandbox`](Self::check_sandbox).
    ///
    /// # Errors
    /// As [`prove`](Self::prove).
    pub(super) async fn check_own_agent_proof(
        &self,
        access: &Access<'_>,
        who: &impl Requester,
        agent: &AgentId,
    ) -> Result<(), AppError> {
        if self.cfg.proof.is_none() || !self.is_persons_own(agent) {
            return Ok(());
        }
        match self.unproven(access, who).await? {
            Some(unproven) => self.prove(who.user(), &unproven, who.email()).await,
            None => Ok(()),
        }
    }

    /// The question for `agent`, whose place is `endpoint`: asked only when the agent needs a proof. `true` when
    /// the person is proven now.
    ///
    /// # Errors
    /// [`AppError::CardUnavailable`] when the card cannot be read, and as [`prove`](Self::prove).
    pub(super) async fn prove_for(
        &self,
        person: &UserId,
        unproven: &Unproven,
        email: Option<&str>,
        agent: &AgentId,
        endpoint: &AgentEndpoint,
    ) -> Result<bool, AppError> {
        if !self.is_persons_own(agent) {
            let declared =
                self.declared_sandbox(endpoint)
                    .await
                    .ok_or_else(|| AppError::CardUnavailable {
                        agent: agent.clone(),
                    })?;
            if declared == Some(SandboxDeclaration::None) {
                return Ok(false);
            }
        }
        self.prove(person, unproven, email).await?;
        Ok(true)
    }

    /// Whether `agent` is one of the person's own: a cloud agent, or a kind the deployment makes for each
    /// person.
    fn is_persons_own(&self, agent: &AgentId) -> bool {
        CloudAgentId::parse(agent.as_str()).is_ok() || self.provisioned_per_person(agent)
    }

    /// Asks the hook about `person` and records an `allow`.
    ///
    /// # Errors
    /// [`AppError::Signup`]: [`SignupRefusal::Unproven`] for a `deny`, [`SignupRefusal::HookUnavailable`] for no
    /// valid answer, [`SignupRefusal::Unavailable`] when the allow cannot be recorded.
    async fn prove(
        &self,
        person: &UserId,
        unproven: &Unproven,
        email: Option<&str>,
    ) -> Result<(), AppError> {
        let Some(settings) = self.cfg.proof.as_ref() else {
            return Ok(());
        };
        let who = FirstRun {
            person: person.as_str().to_owned(),
            subject: unproven.subject.clone(),
            email: email.map(str::to_owned),
        };
        match settings.hook.check_first_run(&who).await {
            Ok(Verdict::Allow) => settings
                .store
                .record(person, self.ports().clock().now())
                .await
                .map_err(store_error),
            Ok(Verdict::Deny { reason }) => {
                tracing::info!(
                    reason = reason.as_deref().unwrap_or("none"),
                    "the sign-up hook denied a first run"
                );
                Err(AppError::Signup(SignupRefusal::Unproven))
            }
            Err(error) => {
                tracing::warn!(kind = error.kind(), "the sign-up hook gave no verdict");
                Err(AppError::Signup(SignupRefusal::HookUnavailable))
            }
        }
    }

    /// Holds an agent that the job of `thread` starts (an asked agent, a team member, the verifier) to what the
    /// job knows of its person: that they may still use a cloud agent, the sandbox caps of their limits (sys#1077) and the proof before a first run.
    /// The dispatcher has no requester, so both were read when the message was accepted; a person who proved
    /// themselves since is looked up again.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::NotFound`], [`AppError::LimitReached`] and [`AppError::Signup`] with
    /// [`SignupRefusal::Unproven`] are refusals: see
    /// [`refuses_started_agent`]. Any other error may pass.
    pub(crate) async fn check_started_agent(
        &self,
        thread: &ThreadRecord,
        agent: &AgentId,
        endpoint: &AgentEndpoint,
    ) -> Result<(), AppError> {
        self.check_still_invited(&thread.owner, agent).await?;
        if let Some(caps) = self.job_sandbox_caps(&thread.job) {
            self.check_sandbox_of(&caps, &thread.owner, endpoint)
                .await?;
        }
        let (Some(settings), Some(unproven)) = (&self.cfg.proof, &thread.job.unproven) else {
            return Ok(());
        };
        if settings
            .store
            .is_proven(&thread.owner)
            .await
            .map_err(store_error)?
        {
            return Ok(());
        }
        self.prove_for(&thread.owner, unproven, None, agent, endpoint)
            .await
            .map(drop)
    }

    /// Deletes that `owner` proved who they are, for the erasure of an account. How many rows.
    pub(super) async fn erase_proof_of(&self, owner: &UserId) -> Result<u64, AppError> {
        let kept = self.cfg.erase_stores.as_ref().map(|s| &s.proofs);
        let Some(store) = kept.or_else(|| self.cfg.proof.as_ref().map(|s| &s.store)) else {
            return Ok(0);
        };
        store.erase_person(owner).await.map_err(store_error)
    }
}

/// Whether an error of [`App::check_started_agent`] is a refusal that trying again does not change.
pub(crate) fn refuses_started_agent(error: &AppError) -> bool {
    matches!(
        error,
        AppError::LimitReached { .. }
            | AppError::Signup(SignupRefusal::Unproven)
            | AppError::CloudAgent(CloudAgentRefusal::NotFound)
    )
}
