//! What the tests of the lease route share: a flow that answers as a script says, the issuer that signs the
//! assertions, and the lease keys of two agents. Every key and token here is made up and marked `test-only`.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_app::{AppConfig, LinkSettings};
use orch_cell::Cell;
use orch_core::{AgentId, IdentityGrant, ThreadId, UserId};
use orch_identity::{IdentityIssuer, IdentityKeys, SigningKey, SubjectKey};
use orch_ports::{
    AccountLink, LinkFlow, LinkFlowError, LinkProvider, LinkRemoved, LinkStart, TokenLease,
    ToolSecret,
};
use orch_surface_thread_tools::GithubLease;
use secrecy::SecretString;

pub const ISSUER: &str = "http://orchestrator.test:8080";
/// The token the double hands out: found in no log, and in no answer but the lease's.
pub const TOKEN: &str = "test-only-github-token-0123456789";
pub const CODER_KEY: &str = "test-only-coder-lease-key-0123456789abcdef";
pub const REVIEWER_KEY: &str = "test-only-reviewer-lease-key-0123456789ab";
pub const LEASE_SECS: u64 = 600;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Token,
    NotLinked,
    NeedsRelink,
    Down,
    StoreDown,
}

#[derive(Clone)]
pub struct Double(Arc<Cell<(Answer, Vec<UserId>)>>);

impl Double {
    pub fn new(answer: Answer) -> Self {
        Double(Arc::new(Cell::new((answer, Vec::new()))))
    }
    pub fn answer(&self, answer: Answer) {
        self.0.with(|s| s.0 = answer);
    }
    /// The owners the flow was asked a lease of.
    pub fn asked(&self) -> Vec<UserId> {
        self.0.with(|s| s.1.clone())
    }
}

impl LinkFlow for Double {
    fn providers(&self) -> Vec<LinkProvider> {
        vec![LinkProvider::GitHub]
    }
    async fn status(
        &self,
        _: &UserId,
        _: LinkProvider,
    ) -> Result<Option<AccountLink>, LinkFlowError> {
        Ok(None)
    }
    async fn begin(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: &str,
        _: Timestamp,
    ) -> Result<LinkStart, LinkFlowError> {
        Err(LinkFlowError::NotConfigured)
    }
    async fn complete(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: &str,
        _: &str,
        _: Timestamp,
    ) -> Result<AccountLink, LinkFlowError> {
        Err(LinkFlowError::NotConfigured)
    }
    async fn unlink(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: bool,
        _: Timestamp,
    ) -> Result<LinkRemoved, LinkFlowError> {
        Err(LinkFlowError::NotConfigured)
    }
    async fn lease(
        &self,
        owner: &UserId,
        _: LinkProvider,
        ttl: SignedDuration,
        now: Timestamp,
    ) -> Result<TokenLease, LinkFlowError> {
        self.0.with(|s| {
            s.1.push(owner.clone());
            match s.0 {
                Answer::Token => Ok(TokenLease::new(ToolSecret::new(TOKEN), now + ttl)),
                Answer::NotLinked => Err(LinkFlowError::NotLinked),
                Answer::NeedsRelink => Err(LinkFlowError::NeedsRelink),
                Answer::Down => Err(LinkFlowError::ProviderUnavailable),
                Answer::StoreDown => Err(LinkFlowError::Unavailable {
                    detail: "the store of account links is unavailable",
                }),
            }
        })
    }
}

/// The issuer of the deployment: its keys sign, and the pseudonym key makes `sub`.
pub fn issuer_with(seed: u8) -> Arc<IdentityIssuer> {
    let keys =
        IdentityKeys::new(SigningKey::from_seed("k1", &[seed; 32]).unwrap(), vec![]).unwrap();
    let subject = SubjectKey::new(SecretString::from(
        "test-only-subject-key-0123456789abcdef0123".to_owned(),
    ))
    .unwrap();
    Arc::new(IdentityIssuer::new(keys, subject, ISSUER, Duration::from_secs(300)).unwrap())
}

pub fn issuer() -> Arc<IdentityIssuer> {
    issuer_with(9)
}

/// The route's configuration: the coder and the reviewer each hold a key.
pub fn lease() -> GithubLease {
    GithubLease::new(
        issuer(),
        [
            (AgentId::new("coder"), CODER_KEY),
            (AgentId::new("reviewer"), REVIEWER_KEY),
        ],
        Duration::from_secs(LEASE_SECS),
    )
    .unwrap()
}

pub fn app_config(double: &Double) -> AppConfig {
    AppConfig {
        links: Some(LinkSettings::new(Arc::new(double.clone()))),
        ..AppConfig::default()
    }
}

/// The assertion the orchestrator would send `agent` for `owner`'s job `job` of `thread`, signed by `issuer`
/// at `now`.
pub fn assertion(
    issuer: &IdentityIssuer,
    thread: ThreadId,
    job: u32,
    agent: &str,
    owner: &str,
    now: Timestamp,
) -> String {
    let grant = IdentityGrant::main(thread, job, AgentId::new(agent), UserId::new(owner));
    issuer
        .assertion(
            &grant,
            &format!("https://{agent}.example.com/.well-known/agent-card.json"),
            "message-1",
            false,
            now,
        )
        .unwrap()
        .expose()
        .to_owned()
}

/// A renewal handle the orchestrator would have made for `agent` and `owner`, at `iat`, for a lease that ends at
/// `exp`, in a chain that began at `ori`.
pub fn handle(
    issuer: &IdentityIssuer,
    thread: ThreadId,
    job: u32,
    agent: &str,
    owner: &str,
    (ori, iat, exp): (i64, i64, i64),
) -> String {
    use secrecy::ExposeSecret as _;
    issuer
        .renewal(&orch_identity::RenewalClaims {
            iss: ISSUER.to_owned(),
            sub: issuer.subject(&AgentId::new(agent), &UserId::new(owner)),
            thr: thread.to_string(),
            job,
            caller: orch_core::Caller::Main,
            depth: 0,
            ori,
            iat,
            exp,
        })
        .unwrap()
        .expose_secret()
        .to_owned()
}
