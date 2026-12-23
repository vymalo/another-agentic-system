//! The `CloudAgentStore` port: the orchestrator's own row of each cloud agent, and the lock that
//! makes one person's creates and deletes run one at a time (ADR 0131, decisions 3 and 5).
//!
//! **A row is the orchestrator's record; the platform keeps the running agent.** The row holds the
//! owner, the id, the form and the time of the create. A row with no agent on the platform is listed
//! as `failed`, so the person can delete it.
//!
//! **The lock is held only around the platform's write.** [`lock`](CloudAgentStore::lock) answers a
//! guard that frees the lock when it is dropped. A caller that cannot take it within `wait` gets
//! [`CloudAgentStoreError::Busy`]. The lock is the person's, so two people never wait for each other.
//! It holds across replicas where the store is shared (Postgres: an advisory lock on the owner key);
//! a store of one process (SQLite, memory) holds it in that process.
//!
//! Nothing in an error, a log line or a `Debug` holds the form's text.

use std::future::Future;
use std::time::Duration;

use orch_core::{BoxError, Classify, CloudAgentForm, CloudAgentId, ErrorClass, Timestamp, UserId};

/// How long a create or a delete waits for the person's other one (ADR 0131, decision 5).
pub const CLOUD_AGENT_LOCK_WAIT: Duration = Duration::from_secs(30);

/// A row: an agent of one person.
#[derive(Clone, PartialEq, Eq)]
pub struct StoredCloudAgent {
    /// The agent's id, which is its name on the platform.
    pub id: CloudAgentId,
    /// The form it was made from.
    pub form: CloudAgentForm,
    /// When the row was made.
    pub created_at: Timestamp,
}

impl std::fmt::Debug for StoredCloudAgent {
    /// The id and the time; never the person's text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredCloudAgent")
            .field("id", &self.id)
            .field("created_at", &self.created_at)
            .finish_non_exhaustive()
    }
}

/// Why the store did not do what was asked.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CloudAgentStoreError {
    /// The person's other create or delete held the lock for the whole wait.
    #[error("the person's other create or delete holds the lock")]
    Busy,
    /// A row of that id exists already.
    #[error("a cloud agent row of that id exists")]
    Exists,
    /// The store could not be reached, or failed in a way that may pass.
    #[error("the cloud agent store is unavailable")]
    Unavailable {
        /// The driver's error.
        #[source]
        source: BoxError,
    },
    /// A row does not read back, or the store failed in a way retrying cannot fix.
    #[error("the cloud agent store failed")]
    Internal {
        /// The driver's error.
        #[source]
        source: BoxError,
    },
}

impl CloudAgentStoreError {
    /// The store is down or timed out.
    pub fn unavailable(source: impl Into<BoxError>) -> Self {
        CloudAgentStoreError::Unavailable {
            source: source.into(),
        }
    }

    /// A bug or a broken deployment.
    pub fn internal(source: impl Into<BoxError>) -> Self {
        CloudAgentStoreError::Internal {
            source: source.into(),
        }
    }
}

impl Classify for CloudAgentStoreError {
    fn class(&self) -> ErrorClass {
        match self {
            CloudAgentStoreError::Busy | CloudAgentStoreError::Exists => ErrorClass::Conflict,
            CloudAgentStoreError::Unavailable { .. } => ErrorClass::Transient,
            CloudAgentStoreError::Internal { .. } => ErrorClass::Internal,
        }
    }
}

/// The rows of people's cloud agents, and the lock of one person's writes. Every method names the
/// owner: another person's row is never reached.
pub trait CloudAgentStore: Send + Sync + 'static {
    /// What holds the person's lock. Dropping it frees the lock.
    type Lock: Send + 'static;

    /// Takes the lock of `owner`, waiting at most `wait` for it.
    ///
    /// # Errors
    /// [`CloudAgentStoreError::Busy`] when it was not free within `wait`, and the store's failures.
    fn lock(
        &self,
        owner: &UserId,
        wait: Duration,
    ) -> impl Future<Output = Result<Self::Lock, CloudAgentStoreError>> + Send;

    /// Keeps the row of agent `id` of `owner`, made at `at`.
    ///
    /// # Errors
    /// [`CloudAgentStoreError::Exists`] when a row of that id exists, and nothing changes.
    fn insert(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
        at: Timestamp,
    ) -> impl Future<Output = Result<(), CloudAgentStoreError>> + Send;

    /// Replaces the form of the owner's row `id`, keeping its id and its time; `false` when the owner
    /// has none.
    ///
    /// # Errors
    /// The store's failures.
    fn update(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
    ) -> impl Future<Output = Result<bool, CloudAgentStoreError>> + Send;

    /// The owner's rows, oldest first, then by id.
    ///
    /// # Errors
    /// The store's failures.
    fn list(
        &self,
        owner: &UserId,
    ) -> impl Future<Output = Result<Vec<StoredCloudAgent>, CloudAgentStoreError>> + Send;

    /// The owner and the form of the agent `id`, whoever it belongs to: what a run reads to know whose Kombi it
    /// is. `None` when no row has that id.
    ///
    /// # Errors
    /// The store's failures.
    fn find(
        &self,
        id: &CloudAgentId,
    ) -> impl Future<Output = Result<Option<(UserId, CloudAgentForm)>, CloudAgentStoreError>> + Send;

    /// Everybody this store knows who may have a cloud agent, each once, by id: at least the owner of every
    /// row. A store that shares its database with the threads adds their owners, so that the report of agents
    /// with no row also asks for a person who has none. It is never an answer about one person's agents.
    ///
    /// # Errors
    /// The store's failures.
    fn people(&self) -> impl Future<Output = Result<Vec<UserId>, CloudAgentStoreError>> + Send;

    /// Deletes the owner's row `id`; `false` when the owner has none.
    ///
    /// # Errors
    /// The store's failures.
    fn delete(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
    ) -> impl Future<Output = Result<bool, CloudAgentStoreError>> + Send;
}
