//! A person's own cloud agents, as the application serves them (ADR 0131): the service behind
//! `createCloudAgent`, `listMyCloudAgents` and `deleteCloudAgent`.
//!
//! # What it does
//!
//! - **Off by default.** An application with no [`CloudAgentService`] answers
//!   [`CloudAgentRefusal::Off`] (`cloud_agents_off`) to every call.
//! - **The form is checked once, in the core** ([`orch_core::check_form`]); a refusal names the field and
//!   the rule ([`CloudAgentRefusal::Invalid`]).
//! - **The person's own, and no one else's.** Every call takes the caller; another person's id is
//!   [`CloudAgentRefusal::NotFound`], the answer for an id that never existed (ADR 0039).
//! - **The platform counts, the orchestrator never does.** A create carries a limit when the deployment
//!   has one (the table of `cloudAgents.limit`, read for the caller's tier through [`TierSource`]) and
//!   nothing otherwise. The platform's refusal is [`CloudAgentRefusal::Limit`].
//! - **One create or delete at a time per person**, across replicas ([`CloudAgentStore::lock`], bounded at
//!   30 seconds, then [`CloudAgentRefusal::Busy`]). The lock is held only around the platform's write.
//! - **A row of the orchestrator's own** ([`CloudAgentStore`]) is kept for every agent, so a row with no
//!   agent on the platform is listed as `failed` and the person can delete it.
//!
//! The ports are erased once, at the composition root, as [`Provisioning`](crate::Provisioning)
//! erases the provisioner, and the application holds the service in
//! [`AppConfig`](crate::AppConfig).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use orch_core::{
    AccountId, CloudAgentErrorCode, CloudAgentForm, CloudAgentId, CloudAgentKind, CloudAgentOffer,
    CloudAgentState, ErrorClass, FormIssue, FormRule, ID_SUFFIX_CHARS, TierLimits, Timestamp,
    check_form, report,
};
use orch_ports::{
    CLOUD_AGENT_LOCK_WAIT, CloudAgentRecord, CloudAgentStore, CloudAgentStoreError, CloudAgents,
    CloudAgentsError, Principal, ProvisionError, StoreError, TierQuery, TierSource,
};

use crate::error::AppError;
use crate::provisioning::Provisioning;

/// What a deployment sets for its people's cloud agents.
#[derive(Debug, Clone)]
pub struct CloudAgentSettings {
    /// What a form may name: the kinds, the models and the tool servers of the deployment.
    pub offer: CloudAgentOffer,
    /// The optional limit by tier. **`None` sends no limit**, and the platform's own setting applies.
    pub limits: Option<TierLimits>,
    /// How long a create or a delete waits for the person's other one.
    pub lock_wait: Duration,
    /// The label of each model, by id; a model with none is shown by its id.
    pub model_labels: BTreeMap<String, String>,
    /// The name of each tool server, by id; one with none is shown by its id.
    pub tool_server_names: BTreeMap<String, String>,
}

/// A model of the offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedModel {
    /// The id a form names.
    pub id: String,
    /// What the app shows.
    pub label: String,
}

/// A tool server of the offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedToolServer {
    /// The id a form names.
    pub id: String,
    /// What the app shows.
    pub name: String,
}

/// What the deployment offers a form (`getCloudAgentOffer`, ADR 0131 decision 11): a read of the
/// configuration, no call to the platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudAgentOfferView {
    /// The kinds a person may make.
    pub kinds: Vec<CloudAgentKind>,
    /// The models, by id.
    pub models: Vec<OfferedModel>,
    /// The tool servers, by id.
    pub tool_servers: Vec<OfferedToolServer>,
}

impl CloudAgentSettings {
    /// Settings with the usual wait ([`CLOUD_AGENT_LOCK_WAIT`], 30 seconds).
    pub fn new(offer: CloudAgentOffer, limits: Option<TierLimits>) -> Self {
        CloudAgentSettings {
            offer,
            limits,
            lock_wait: CLOUD_AGENT_LOCK_WAIT,
            model_labels: BTreeMap::new(),
            tool_server_names: BTreeMap::new(),
        }
    }
}

/// Why a cloud-agent call was refused. Each is the caller's to act on; none holds a word of a form.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CloudAgentRefusal {
    /// The deployment has no `cloudAgents` section (`cloud_agents_off`).
    #[error("this deployment does not offer cloud agents")]
    Off,
    /// The form breaks a rule (`cloud_agent_invalid`): every issue, the first of which the problem
    /// names.
    #[error("the cloud agent's form breaks a rule")]
    Invalid(Vec<FormIssue>),
    /// The platform refused at the person's limit (`cloud_agent_limit`).
    #[error("you have {in_use} cloud agents and the limit is {limit}")]
    Limit {
        /// The limit that applied.
        limit: u32,
        /// How many agents the person has.
        in_use: u32,
    },
    /// The person's other create or delete held the lock too long (`cloud_agent_busy`).
    #[error("another create or delete of yours is running")]
    Busy,
    /// No such agent of the caller (`cloud_agent_not_found`).
    #[error("no such cloud agent")]
    NotFound,
    /// The platform or the tier source could not be reached; the call may be repeated.
    #[error("the platform is unavailable")]
    Unavailable,
    /// The platform refused the orchestrator or the agent's form: the deployment's fault, not the
    /// caller's.
    #[error("the platform refused the orchestrator's request")]
    PlatformRefused,
}

impl CloudAgentRefusal {
    /// The closed code of the refusal (ADR 0131, decision 6), where it has one: a failure of the
    /// platform is no code of the person's.
    pub fn code(&self) -> Option<CloudAgentErrorCode> {
        match self {
            CloudAgentRefusal::Off => Some(CloudAgentErrorCode::CloudAgentsOff),
            CloudAgentRefusal::Invalid(_) => Some(CloudAgentErrorCode::CloudAgentInvalid),
            CloudAgentRefusal::Limit { .. } => Some(CloudAgentErrorCode::CloudAgentLimit),
            CloudAgentRefusal::Busy => Some(CloudAgentErrorCode::CloudAgentBusy),
            CloudAgentRefusal::NotFound => Some(CloudAgentErrorCode::CloudAgentNotFound),
            CloudAgentRefusal::Unavailable | CloudAgentRefusal::PlatformRefused => None,
        }
    }

    /// The class a caller decides from: the code's, and for a failure of the platform
    /// `Transient` (it may pass) or `Internal` (the deployment's fault).
    pub fn class(&self) -> ErrorClass {
        match self.code() {
            Some(code) => code.class(),
            None if matches!(self, CloudAgentRefusal::Unavailable) => ErrorClass::Transient,
            None => ErrorClass::Internal,
        }
    }
}

impl From<CloudAgentRefusal> for AppError {
    fn from(refusal: CloudAgentRefusal) -> Self {
        AppError::CloudAgent(refusal)
    }
}

/// The service behind the three procedures. Cheap to clone.
#[derive(Clone)]
pub struct CloudAgentService {
    inner: Arc<dyn Erased>,
}

impl fmt::Debug for CloudAgentService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CloudAgentService").finish_non_exhaustive()
    }
}

trait Erased: Send + Sync {
    fn create<'a>(
        &'a self,
        who: &'a Principal,
        stamp: Option<&'a str>,
        form: &'a CloudAgentForm,
        draw: CloudAgentDraw,
    ) -> BoxFuture<'a, Result<CloudAgentRecord, AppError>>;

    fn list<'a>(
        &'a self,
        who: &'a Principal,
    ) -> BoxFuture<'a, Result<Vec<CloudAgentRecord>, AppError>>;

    fn delete<'a>(&'a self, who: &'a Principal, id: &'a str)
    -> BoxFuture<'a, Result<(), AppError>>;

    fn update<'a>(
        &'a self,
        who: &'a Principal,
        id: &'a str,
        form: &'a CloudAgentForm,
    ) -> BoxFuture<'a, Result<CloudAgentRecord, AppError>>;

    fn offer(&self) -> CloudAgentOfferView;
}

/// What a create draws from outside: the time and 16 random bytes for the id's suffix.
#[derive(Debug, Clone, Copy)]
pub struct CloudAgentDraw {
    /// The time of the create.
    pub now: Timestamp,
    /// Unpredictable bytes ([`IdGen::new_token_bytes`](orch_ports::IdGen::new_token_bytes)).
    pub entropy: [u8; 16],
}

struct Service<S, C, T> {
    store: S,
    platform: C,
    tiers: T,
    settings: CloudAgentSettings,
}

impl CloudAgentService {
    /// The service over a store of rows, the platform and a source of tiers.
    pub fn new<S: CloudAgentStore, C: CloudAgents, T: TierSource>(
        store: S,
        platform: C,
        tiers: T,
        settings: CloudAgentSettings,
    ) -> Self {
        CloudAgentService {
            inner: Arc::new(Service {
                store,
                platform,
                tiers,
                settings,
            }),
        }
    }

    /// Makes an agent of `who` from `form`, answering at once with the agent `Starting`.
    ///
    /// `stamp` is the value of the edge's tier header for this request, when the edge authenticated it.
    ///
    /// # Errors
    /// [`CloudAgentRefusal`] inside [`AppError::CloudAgent`], and the store's failures.
    pub async fn create(
        &self,
        who: &Principal,
        stamp: Option<&str>,
        form: &CloudAgentForm,
        draw: CloudAgentDraw,
    ) -> Result<CloudAgentRecord, AppError> {
        self.inner.create(who, stamp, form, draw).await
    }

    /// The agents of `who`, oldest first, with the platform's state of each.
    ///
    /// # Errors
    /// As [`create`](Self::create).
    pub async fn list(&self, who: &Principal) -> Result<Vec<CloudAgentRecord>, AppError> {
        self.inner.list(who).await
    }

    /// Changes the agent `id` of `who` to `form` (ADR 0131, decision 11), under the person's lock.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::NotFound`] for an id that is not the caller's,
    /// [`CloudAgentRefusal::Invalid`] for a form that breaks a rule or has another kind than the
    /// agent's, and as [`create`](Self::create).
    pub async fn update(
        &self,
        who: &Principal,
        id: &str,
        form: &CloudAgentForm,
    ) -> Result<CloudAgentRecord, AppError> {
        self.inner.update(who, id, form).await
    }

    /// What the deployment offers a form: a read of the configuration.
    pub fn offer(&self) -> CloudAgentOfferView {
        self.inner.offer()
    }

    /// Deletes the agent `id` of `who`.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::NotFound`] for an id that is not the caller's, and as
    /// [`create`](Self::create).
    pub async fn delete(&self, who: &Principal, id: &str) -> Result<(), AppError> {
        self.inner.delete(who, id).await
    }
}

/// The characters of the random part of an id.
const SUFFIX_ALPHABET: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";

/// How many times a create draws a new suffix when the id turns out to be taken: the entropy holds
/// two disjoint draws of six characters.
const ID_ATTEMPTS: usize = 2;

/// The suffix drawn from `bytes`: six characters of `a-z` and `0-9`.
fn suffix_of(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| char::from(SUFFIX_ALPHABET[usize::from(*b) % SUFFIX_ALPHABET.len()]))
        .collect()
}

fn store_error(error: CloudAgentStoreError) -> AppError {
    match error {
        CloudAgentStoreError::Busy => CloudAgentRefusal::Busy.into(),
        CloudAgentStoreError::Unavailable { .. } => AppError::Store(StoreError::unavailable(error)),
        other => AppError::Store(StoreError::internal(other)),
    }
}

fn platform_error(error: CloudAgentsError) -> AppError {
    match error {
        CloudAgentsError::Limit { limit, in_use } => {
            CloudAgentRefusal::Limit { limit, in_use }.into()
        }
        CloudAgentsError::NotFound => CloudAgentRefusal::NotFound.into(),
        CloudAgentsError::Unavailable { .. } => CloudAgentRefusal::Unavailable.into(),
        // The platform refused the orchestrator, its form, or an id we made unique: the deployment's
        // fault and never the person's. The detail is logged by the caller, never sent.
        CloudAgentsError::Refused | CloudAgentsError::Invalid | CloudAgentsError::Exists => {
            CloudAgentRefusal::PlatformRefused.into()
        }
        // an error added later is a bug until it is mapped
        _ => CloudAgentRefusal::PlatformRefused.into(),
    }
}

impl<S: CloudAgentStore, C: CloudAgents, T: TierSource> Service<S, C, T> {
    /// The number the platform is sent: the limit of the caller's tier, and none when the deployment
    /// configured no limit (the tier is then never asked).
    async fn limit_for(
        &self,
        who: &Principal,
        stamp: Option<&str>,
    ) -> Result<Option<u32>, AppError> {
        let Some(limits) = &self.settings.limits else {
            return Ok(None);
        };
        let tier = self
            .tiers
            .tier(&TierQuery {
                user: &who.user,
                stamp,
            })
            .await
            .map_err(|_| AppError::from(CloudAgentRefusal::Unavailable))?;
        Ok(Some(limits.limit_for(tier.as_ref())))
    }

    async fn create(
        &self,
        who: &Principal,
        stamp: Option<&str>,
        form: &CloudAgentForm,
        draw: CloudAgentDraw,
    ) -> Result<CloudAgentRecord, AppError> {
        check_form(form, &self.settings.offer).map_err(CloudAgentRefusal::Invalid)?;
        let owner = Provisioning::owner_of(&who.user);
        let account = AccountId::of_user(&who.user).map_err(|_| AppError::Provisioning {
            kind: "cloud agent",
            source: ProvisionError::AccountNotOpaque,
        })?;
        let limit = self.limit_for(who, stamp).await?;
        // One create or delete of the person at a time; the lock is held to the end of this function.
        let _lock = self
            .store
            .lock(&who.user, self.settings.lock_wait)
            .await
            .map_err(store_error)?;
        let mut id = None;
        for attempt in 0..ID_ATTEMPTS {
            let from = attempt * ID_SUFFIX_CHARS;
            let candidate = CloudAgentId::new(
                owner.as_str(),
                &suffix_of(&draw.entropy[from..from + ID_SUFFIX_CHARS]),
            )
            .map_err(|_| AppError::internal("a cloud agent id was drawn that does not fit"))?;
            match self
                .store
                .insert(&who.user, &candidate, form, draw.now)
                .await
            {
                Ok(()) => {
                    id = Some(candidate);
                    break;
                }
                Err(CloudAgentStoreError::Exists) => {}
                Err(other) => return Err(store_error(other)),
            }
        }
        let id = id.ok_or_else(|| AppError::internal("every cloud agent id drawn was taken"))?;
        match self
            .platform
            .create(&owner, &account, &id, form, limit)
            .await
        {
            Ok(record) => Ok(record),
            Err(error) => {
                // Nothing is on the platform: the row goes, so the person is not left with a `failed`
                // agent they never saw.
                if let Err(gone) = self.store.delete(&who.user, &id).await {
                    tracing::warn!(error = %report(&gone), "a cloud agent's row was not removed after a failed create");
                }
                if matches!(
                    error,
                    CloudAgentsError::Refused
                        | CloudAgentsError::Invalid
                        | CloudAgentsError::Exists
                ) {
                    tracing::error!(error = %report(&error), "the platform refused a cloud agent");
                }
                Err(platform_error(error))
            }
        }
    }

    async fn list(&self, who: &Principal) -> Result<Vec<CloudAgentRecord>, AppError> {
        let owner = Provisioning::owner_of(&who.user);
        let rows = self.store.list(&who.user).await.map_err(store_error)?;
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let mut platform: BTreeMap<CloudAgentId, CloudAgentRecord> = self
            .platform
            .list(&owner)
            .await
            .map_err(platform_error)?
            .into_iter()
            .map(|record| (record.id.clone(), record))
            .collect();
        Ok(rows
            .into_iter()
            .map(|row| {
                platform.remove(&row.id).unwrap_or_else(|| {
                    // No agent on the platform for this row: the person can delete it.
                    let mut record = CloudAgentRecord::starting(row.id.clone(), &row.form);
                    record.state = CloudAgentState::Failed;
                    record
                })
            })
            .collect())
    }

    async fn delete(&self, who: &Principal, id: &str) -> Result<(), AppError> {
        let owner = Provisioning::owner_of(&who.user);
        // An id of another owner, or no id at all, is an id that never existed.
        let id = CloudAgentId::parse(id)
            .ok()
            .filter(|id| id.owner() == owner.as_str())
            .ok_or(CloudAgentRefusal::NotFound)?;
        let _lock = self
            .store
            .lock(&who.user, self.settings.lock_wait)
            .await
            .map_err(store_error)?;
        let rows = self.store.list(&who.user).await.map_err(store_error)?;
        if !rows.iter().any(|row| row.id == id) {
            return Err(CloudAgentRefusal::NotFound.into());
        }
        match self.platform.delete(&owner, &id).await {
            // The platform has none (the row is a `failed` one): the row goes all the same.
            Ok(()) | Err(CloudAgentsError::NotFound) => {}
            Err(error) => return Err(platform_error(error)),
        }
        self.store
            .delete(&who.user, &id)
            .await
            .map_err(store_error)?;
        Ok(())
    }
}

impl<S: CloudAgentStore, C: CloudAgents, T: TierSource> Service<S, C, T> {
    async fn update(
        &self,
        who: &Principal,
        id: &str,
        form: &CloudAgentForm,
    ) -> Result<CloudAgentRecord, AppError> {
        let owner = Provisioning::owner_of(&who.user);
        let id = CloudAgentId::parse(id)
            .ok()
            .filter(|id| id.owner() == owner.as_str())
            .ok_or(CloudAgentRefusal::NotFound)?;
        check_form(form, &self.settings.offer).map_err(CloudAgentRefusal::Invalid)?;
        let _lock = self
            .store
            .lock(&who.user, self.settings.lock_wait)
            .await
            .map_err(store_error)?;
        let rows = self.store.list(&who.user).await.map_err(store_error)?;
        let row = rows
            .iter()
            .find(|row| row.id == id)
            .ok_or(CloudAgentRefusal::NotFound)?;
        // The kind of an agent does not change.
        if row.form.kind != form.kind {
            return Err(CloudAgentRefusal::Invalid(vec![FormIssue {
                field: "kind".to_owned(),
                rule: FormRule::NotOffered,
            }])
            .into());
        }
        let record = match self.platform.update(&owner, &id, form).await {
            Ok(record) => record,
            Err(error) => return Err(platform_error(error)),
        };
        // The platform has the new form; the row follows. A row that fails to follow is repaired by the
        // person's next update, and the platform is the truth the list reads.
        self.store
            .update(&who.user, &id, form)
            .await
            .map_err(store_error)?;
        Ok(record)
    }

    fn offer(&self) -> CloudAgentOfferView {
        let settings = &self.settings;
        CloudAgentOfferView {
            kinds: settings.offer.kinds.iter().copied().collect(),
            models: settings
                .offer
                .models
                .iter()
                .map(|id| OfferedModel {
                    id: id.clone(),
                    label: settings
                        .model_labels
                        .get(id)
                        .cloned()
                        .unwrap_or_else(|| id.clone()),
                })
                .collect(),
            tool_servers: settings
                .offer
                .tool_servers
                .iter()
                .map(|id| OfferedToolServer {
                    id: id.clone(),
                    name: settings
                        .tool_server_names
                        .get(id)
                        .cloned()
                        .unwrap_or_else(|| id.clone()),
                })
                .collect(),
        }
    }
}

impl<S: CloudAgentStore, C: CloudAgents, T: TierSource> Erased for Service<S, C, T> {
    fn create<'a>(
        &'a self,
        who: &'a Principal,
        stamp: Option<&'a str>,
        form: &'a CloudAgentForm,
        draw: CloudAgentDraw,
    ) -> BoxFuture<'a, Result<CloudAgentRecord, AppError>> {
        Box::pin(Service::create(self, who, stamp, form, draw))
    }

    fn list<'a>(
        &'a self,
        who: &'a Principal,
    ) -> BoxFuture<'a, Result<Vec<CloudAgentRecord>, AppError>> {
        Box::pin(Service::list(self, who))
    }

    fn delete<'a>(
        &'a self,
        who: &'a Principal,
        id: &'a str,
    ) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(Service::delete(self, who, id))
    }

    fn update<'a>(
        &'a self,
        who: &'a Principal,
        id: &'a str,
        form: &'a CloudAgentForm,
    ) -> BoxFuture<'a, Result<CloudAgentRecord, AppError>> {
        Box::pin(Service::update(self, who, id, form))
    }

    fn offer(&self) -> CloudAgentOfferView {
        Service::offer(self)
    }
}
