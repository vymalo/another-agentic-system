//! Deleting an account erases what a person owns and keeps only counts, for a set time (ADR 0098).
//!
//! There is no account row: a person is the key their credential gives, so an account is every record
//! whose owner is that key. [`App::erase_account`] erases them in the order below. Each step is the proven
//! path of the record it erases, and each is **idempotent**, so a call that failed part-way is simply made
//! again and goes on where it stopped.
//!
//! | # | Step | Why here |
//! |---|---|---|
//! | 0 | the permission, the account, the confirmation, whether a job works | nothing is touched before the person has been told no |
//! | 1 | the person's cloud agents: deleted at the platform, then here (ADR 0131) | the same; first, so that a platform that fails stops the erase before anything is gone |
//! | 2 | the GitHub link: revoked at GitHub, then removed | what lives elsewhere goes first, so no credential is left that nobody can name (ADR 0064) |
//! | 3a | the person's own MCP servers: revoked at the broker, then deleted | the same (ADR 0046) |
//! | 3b | the person's schedules: deleted at the agent that keeps them, then here | nothing fires into a thread that is about to go (ADR 0074) |
//! | 4 | every thread, in **batches** of one transaction each, a thread with its edits and children in one batch, then its files | ADR 0043's erase |
//! | 5 | the person's files of the account, prompts and their shares, memory notes and grants, team presets, devices and settings | rows keyed by the person |
//! | 6 | the counts of the usage ledger: owner replaced by a pseudonym, `keep_until` set | the only thing kept (decision 4) |
//!
//! Memory notes and grants, sign-up invitations, proofs before a first run, limit profiles and seen roles go whether or not their section
//! is on now ([`EraseStores`]). Kill-switch blocks go only with the switch on. They stay with it off, as does
//! what needs a service that is not configured, own model keys that were once held among it: see
//! `account-erase.md`.
//!
//! **A failure before step 4 touches no content.** A provider, a broker or an agent that cannot be reached
//! stops the erase with a 503 before any thread is deleted; what was revoked stays revoked (a credential
//! that is revoked is of no use to anybody), and the call is made again. A failure from step 4 on leaves a
//! person with less than they had, never with something somebody else can read, and the retry finishes.
//!
//! **A job in progress refuses it**, before step 1: [`AccountRefusal::Busy`], naming how many threads
//! work. The check is made again by the store in step 4 (each thread is deleted at the version that was
//! read), so a thread that starts work in between fails the erase with the same refusal.
//!
//! **A person erases only their own account**: the account named is compared with the caller's key, and
//! any other is [`AppError::NotFound`], an administrator's included (ADR 0039). The one other way in is
//! [`App::erase_account_for_service`], for the service that runs a person's deletion: who may call it is
//! decided at the internal listener, never by a role.
//!
//! Nothing here reads a secret, and nothing names a key, a thread or a title in a log line: the log holds
//! counts only, and no record keeps that a person was erased (decision 7).

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use hmac::{Hmac, Mac};
use jiff::{SignedDuration, Timestamp};
use orch_core::{AccountId, ForkKind, ThreadId, ThreadRecord, UserId, deletable};
use orch_ports::{
    Clock, LinkProvider, MemoryNoteStore, ModelKeyStore, NotificationStore, PersonRoles, Ports,
    Principal, ProfileAssignments, ScheduleStore, ScheduleStoreError, SignupInvites, SignupProofs,
    SkillLibrary, StoreError, ThreadListing, ThreadStore, Topic, UsageLedger,
};
use orch_user_tools::OwnServers;
use sha2::Sha256;

use super::App;
use super::limits::ProfileStore;
use super::memory::PersonMemoryStore;
use super::person_roles::PersonRolesStore;
use super::proof::ProofStore;
use super::signup::SignupStore;
use super::skill_library::SkillLibraryStore;
use crate::cloud_agent_sharing::KombiSharing;
use crate::cloud_agents::CloudAgentRefusal;
use crate::model_keys::ModelKeyTraces;
use crate::projects::Projects;
use crate::{AppError, Permission, Requester};

/// The most days `account.erase.keepDays` may be (the configuration refuses more): a hundred years.
pub const MAX_KEEP_DAYS: u32 = 36_500;

/// The fewest bytes of the key the pseudonym is made with.
pub const MIN_PSEUDONYM_KEY_BYTES: usize = 32;

/// What deleting an account is in this deployment (`account.erase` of the configuration). `None` in the
/// configuration of the application: the account cannot be erased, and the procedure answers 404.
#[derive(Clone)]
pub struct AccountEraseSettings {
    keep_days: u32,
    identity_note: String,
    key: Vec<u8>,
}

/// The stores an account erase clears beside the thread store, whether or not the feature that writes them is
/// on now (ADR 0098): a section an operator turned off leaves its rows, and they still name the person. Only
/// the erase reads these. A feature that keeps rows naming a person takes a place here: [`EraseStores::new`]
/// takes them all, so the composition root cannot leave one out.
///
/// An application with no `EraseStores` ([`AppConfig::erase_stores`](crate::AppConfig)) erases from the stores
/// of the features that are on.
#[derive(Clone)]
pub struct EraseStores {
    pub(super) memory: Arc<dyn PersonMemoryStore>,
    pub(super) signup: Arc<dyn SignupStore>,
    pub(super) proofs: Arc<dyn ProofStore>,
    pub(super) profiles: Arc<dyn ProfileStore>,
    pub(super) person_roles: Arc<dyn PersonRolesStore>,
    pub(super) model_keys: ModelKeyTraces,
    pub(super) sharing: KombiSharing,
    pub(super) projects: Projects,
    pub(super) skills: Arc<dyn SkillLibraryStore>,
}

impl EraseStores {
    /// The stores of memory notes and grants, sign-up invitations, limit profiles, seen roles and own model keys
    /// (their rows, trail and vault id: what holds nothing at a vault or a gateway goes when `ownKeys` is off), the person's memberships of
    /// other people's cloud agents and of shared projects, and their own skills. API keys
    /// are not here: [`AppConfig::api_keys`](crate::AppConfig) is not a section an operator turns off.
    /// Kill-switch blocks are not here on purpose: a block that stands must hold when the switch is on again.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        memory: impl MemoryNoteStore,
        signup: impl SignupInvites,
        proofs: impl SignupProofs,
        profiles: impl ProfileAssignments,
        person_roles: impl PersonRoles,
        model_keys: impl ModelKeyStore,
        sharing: KombiSharing,
        projects: Projects,
        skills: impl SkillLibrary,
    ) -> Self {
        EraseStores {
            memory: Arc::new(memory),
            signup: Arc::new(signup),
            proofs: Arc::new(proofs),
            profiles: Arc::new(profiles),
            person_roles: Arc::new(person_roles),
            model_keys: ModelKeyTraces::new(model_keys),
            sharing,
            projects,
            skills: Arc::new(skills),
        }
    }
}

impl fmt::Debug for EraseStores {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EraseStores")
    }
}

/// Why [`AccountEraseSettings::new`] refused its arguments. None holds the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AccountEraseSettingsError {
    /// `keep_days` was `0` or more than [`MAX_KEEP_DAYS`].
    #[error("the keep period must be 1 to {MAX_KEEP_DAYS} days")]
    KeepDays,
    /// The key was shorter than [`MIN_PSEUDONYM_KEY_BYTES`].
    #[error("the pseudonym key must be at least {MIN_PSEUDONYM_KEY_BYTES} bytes")]
    Key,
}

impl AccountEraseSettings {
    /// Settings that keep counts `keep_days` days, say `identity_note` about the identity provider (empty:
    /// nothing is said but that the account there is the operator's), and make pseudonyms under `key`.
    ///
    /// # Errors
    /// [`AccountEraseSettingsError`] for a `keep_days` of `0` or past the maximum, or a short key.
    pub fn new(
        keep_days: u32,
        identity_note: impl Into<String>,
        key: &[u8],
    ) -> Result<Self, AccountEraseSettingsError> {
        if keep_days == 0 || keep_days > MAX_KEEP_DAYS {
            return Err(AccountEraseSettingsError::KeepDays);
        }
        if key.len() < MIN_PSEUDONYM_KEY_BYTES {
            return Err(AccountEraseSettingsError::Key);
        }
        Ok(AccountEraseSettings {
            keep_days,
            identity_note: identity_note.into(),
            key: key.to_vec(),
        })
    }

    /// How many days the counts are kept.
    pub fn keep_days(&self) -> u32 {
        self.keep_days
    }

    /// What the operator says about the account at the identity provider; empty when nothing.
    pub fn identity_note(&self) -> &str {
        &self.identity_note
    }

    /// The owner the kept counts of `person` are put under: a keyed hash (HMAC-SHA256) of their key, so
    /// it is not the key, does not contain it, and cannot be turned back into it without the deployment's
    /// secret.
    pub fn pseudonym(&self, person: &UserId) -> String {
        // `new_from_slice` takes a key of any length, so this never fails.
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.key)
            .unwrap_or_else(|_| unreachable!("an HMAC takes a key of any length"));
        mac.update(b"adam-account-erase/v1\0");
        mac.update(person.as_str().as_bytes());
        let digest = mac.finalize().into_bytes();
        let mut text = String::from("erased:");
        for byte in digest {
            text.push_str(&format!("{byte:02x}"));
        }
        text
    }
}

impl fmt::Debug for AccountEraseSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountEraseSettings")
            .field("keep_days", &self.keep_days)
            .field("identity_note", &self.identity_note)
            .field("key", &"<redacted>")
            .finish()
    }
}

/// Why an account was not erased, beyond what every request can be refused for. Nothing here holds a key,
/// a thread or a title.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum AccountRefusal {
    /// The confirmation is not the caller's own key. Nothing was touched.
    #[error("the confirmation is not the key of your account; nothing was erased")]
    ConfirmationMismatch,
    /// A thread of the caller, or an edit of one, is queued, working or verifying, or has a running ask.
    #[error("{running} of your threads are working; stop them, wait for them to end and ask again")]
    Busy {
        /// How many threads work.
        running: usize,
    },
}

impl From<AccountRefusal> for AppError {
    fn from(refusal: AccountRefusal) -> Self {
        AppError::Account(refusal)
    }
}

/// What an erase did (decision 6). It holds no key and no content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountErased {
    /// Threads erased, edits and child sessions included.
    pub threads_erased: u64,
    /// Erased threads whose files the purge sweep still has to erase.
    pub files_pending: u64,
    /// When the kept counts are deleted; `None` when the person had none.
    pub kept_until: Option<Timestamp>,
    /// What the operator says about the account at the identity provider (empty: nothing).
    pub identity_note: String,
}

/// The counter of erased accounts in this process (`accounts_erased_total`, decision 7). It names nobody.
#[derive(Debug, Default)]
pub(crate) struct AccountCounters {
    erased: AtomicU64,
}

impl AccountCounters {
    pub(crate) fn erased(&self) -> u64 {
        self.erased.load(Ordering::Relaxed)
    }
}

/// How many records a step found, so that an erase that found none at all is the second call (404).
#[derive(Default)]
struct Found {
    agents: u64,
    link: u64,
    servers: u64,
    schedules: u64,
    threads: u64,
    files: u64,
    prompts: u64,
    memory: u64,
    presets: u64,
    devices: u64,
    keys: u64,
    counts: u64,
}

impl Found {
    fn nothing(&self) -> bool {
        self.agents == 0
            && self.link == 0
            && self.servers == 0
            && self.schedules == 0
            && self.threads == 0
            && self.files == 0
            && self.prompts == 0
            && self.memory == 0
            && self.presets == 0
            && self.devices == 0
            && self.keys == 0
            && self.counts == 0
    }
}

/// Threads read in one page of the walk over a person's threads.
const PAGE: u32 = 500;

/// The most threads one transaction of the erase deletes, a family (a thread, its edits and its
/// children, which the store deletes together) never split: a family larger than this is one batch.
const ERASE_BATCH: usize = 100;

/// Every way the platform or the person's lock can stop the delete of an agent is one answer to an erase:
/// try again (503). A refusal is the deployment's fault, so it is logged for the operator.
fn platform_failed(error: AppError) -> AppError {
    let AppError::CloudAgent(refusal) = &error else {
        return error;
    };
    if matches!(refusal, CloudAgentRefusal::PlatformRefused) {
        tracing::error!("the platform refused to delete the agents of an account being erased");
    }
    CloudAgentRefusal::Unavailable.into()
}

/// The thread `thread` was made from by an edit, or is the child of: the one the store demands go in
/// the same transaction. A fork stands alone and has none.
fn made_from(thread: &ThreadRecord) -> Option<ThreadId> {
    thread
        .forked_from
        .filter(|from| from.kind == ForkKind::Edit)
        .and_then(|from| from.thread_id)
        .or_else(|| thread.child_of.as_ref().map(|of| of.thread))
}

/// Cuts `(thread, version, made from)` into batches of about `size` threads, each family whole.
/// A family is a thread with every thread made from it, transitively, among `nodes`; a parent that is
/// not among them (gone already) makes its child the root of a family. Order is the order of `nodes`
/// by the first member of each family.
fn erase_batches(
    nodes: &[(ThreadId, i64, Option<ThreadId>)],
    size: usize,
) -> Vec<Vec<(ThreadId, i64)>> {
    let index: HashMap<ThreadId, usize> = nodes.iter().enumerate().map(|(i, n)| (n.0, i)).collect();
    // the root of each node: follow the parents that are present (a cycle cannot be: ids are made
    // in time order; the step bound is a guard all the same)
    let root = |start: usize| {
        let mut at = start;
        for _ in 0..nodes.len() {
            match nodes[at].2.and_then(|parent| index.get(&parent)) {
                Some(&parent) if parent != at => at = parent,
                _ => break,
            }
        }
        at
    };
    let mut families: Vec<Vec<(ThreadId, i64)>> = Vec::new();
    let mut slot: HashMap<usize, usize> = HashMap::new();
    for (i, node) in nodes.iter().enumerate() {
        let family = *slot.entry(root(i)).or_insert_with(|| {
            families.push(Vec::new());
            families.len() - 1
        });
        families[family].push((node.0, node.1));
    }
    let mut batches: Vec<Vec<(ThreadId, i64)>> = Vec::new();
    let mut open: Vec<(ThreadId, i64)> = Vec::new();
    for family in families {
        if !open.is_empty() && open.len() + family.len() > size {
            batches.push(std::mem::take(&mut open));
        }
        open.extend(family);
    }
    if !open.is_empty() {
        batches.push(open);
    }
    batches
}

impl<P: Ports> App<P> {
    /// Whether this deployment lets a person erase their account (`account.erase` is configured).
    pub fn account_erase_enabled(&self) -> bool {
        self.cfg.account_erase.is_some()
    }

    /// The accounts this process erased (`accounts_erased_total`).
    pub fn accounts_erased(&self) -> u64 {
        self.account_counters.erased()
    }

    /// Erases the caller's account (ADR 0098). See the module's docs for the order and what a failure
    /// leaves. Needs `account.delete`, which no role holds by default.
    ///
    /// `account` is the key of the account to erase, as `getMe` answers it, and `confirm` is the same key
    /// sent a second time.
    ///
    /// # Errors
    /// - [`AppError::Forbidden`] without `account.delete`. It is asked first, so that what is refused for
    ///   a missing permission is refused for every account alike.
    /// - [`AppError::NotFound`] when the deployment does not erase accounts, when `account` is not the
    ///   caller's key (an administrator's included), and for a person with nothing left: the answer to a
    ///   second call.
    /// - [`AccountRefusal::ConfirmationMismatch`], with nothing touched.
    /// - [`AppError::Block`] with `Blocked` while the kill switch holds a block for the caller: 403
    ///   `person_blocked`, with nothing touched.
    /// - [`AccountRefusal::Busy`] while a thread of the caller works.
    /// - [`AppError::CloudAgent`] with `Unavailable` when the platform cannot be reached or refuses to
    ///   delete one of the person's cloud agents: no record of the person has been erased (an agent already
    ///   deleted stays deleted).
    /// - [`AppError::Link`] with `ProviderUnavailable` when GitHub cannot be asked to revoke the link,
    ///   and [`AppError::UserTool`] with `CredentialsUnavailable` when the broker cannot revoke a
    ///   server's credential: nothing of the person's content has been erased.
    /// - [`AppError::Store`], [`AppError::Artifacts`] when a store cannot be reached: the call is made
    ///   again.
    pub async fn erase_account(
        &self,
        who: &impl Requester,
        account: &str,
        confirm: &str,
    ) -> Result<AccountErased, AppError> {
        if !self.access(who).has(Permission::AccountDelete) {
            return Err(AppError::missing_permission(Permission::AccountDelete));
        }
        let Some(settings) = self.cfg.account_erase.as_ref() else {
            return Err(AppError::NotFound);
        };
        let user = who.user();
        // Only the person's own account exists for them: another's is none at all (ADR 0039).
        if &UserId::new(account) != user {
            return Err(AppError::NotFound);
        }
        if confirm != user.as_str() {
            return Err(AccountRefusal::ConfirmationMismatch.into());
        }
        self.erase_person(who, settings)
            .await?
            .ok_or(AppError::NotFound)
    }

    /// Erases `account` because the service that runs a person's deletion asks for it. The caller has
    /// authenticated that service: nothing here asks for a permission or a confirmation, which are the
    /// person's own ([`App::erase_account`]). Everything else is the same erase, in the same order.
    ///
    /// The service asks again until it is told the account is erased, so an account with nothing left is a
    /// success with no counts, not a refusal.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the deployment erases no accounts, and what [`App::erase_account`] answers
    /// for a blocked person, a thread that works, and a provider or a store that cannot be reached.
    pub async fn erase_account_for_service(
        &self,
        account: &AccountId,
    ) -> Result<AccountErased, AppError> {
        let Some(settings) = self.cfg.account_erase.as_ref() else {
            return Err(AppError::NotFound);
        };
        // No role is known of the person here, so an operator who is blocked is refused like anybody else.
        let person = Principal::of(UserId::new(account.as_str()));
        Ok(self
            .erase_person(&person, settings)
            .await?
            .unwrap_or_else(|| AccountErased {
                threads_erased: 0,
                files_pending: 0,
                kept_until: None,
                identity_note: settings.identity_note.clone(),
            }))
    }

    /// The erase itself, once the caller may ask for it. `None` when the person had nothing here.
    async fn erase_person(
        &self,
        who: &impl Requester,
        settings: &AccountEraseSettings,
    ) -> Result<Option<AccountErased>, AppError> {
        let user = who.user();
        // A blocked person erases nothing until the block is lifted (owner decision of 2026-12-15); an
        // `admin` is never blocked. Nothing outside has been touched yet.
        self.check_block(&self.access(who), who).await?;
        // A job refuses it before anything outside is revoked.
        let running = self.working_threads(user).await? + self.working_projects_of(user).await?;
        if running > 0 {
            return Err(AccountRefusal::Busy { running }.into());
        }
        let now = self.ports.clock().now();
        let kept_until = now
            .checked_add(SignedDuration::from_hours(
                i64::from(settings.keep_days) * 24,
            ))
            .map_err(|_| {
                AppError::internal("the keep period of an erased account is out of range")
            })?;
        // Stop-first: every schedule of the person stops before anything is erased, so a firing that is in flight
        // cannot claim, and create a thread, after the erase.
        self.stop_schedules_of_person(user).await?;
        // The first of the outside revocations: a platform that fails leaves every record of the person.
        let agents = self.erase_cloud_agents(user).await?;
        let link = self.erase_links(user).await?;
        let servers = self.erase_servers(who).await?;
        // the person's own model keys are revoked here with the other outside revocations, before anything of the
        // person's content goes: the vault, the gateway's memory, the rows and the trail
        let model_keys = self.erase_model_keys_of(user).await?;
        let schedules = self.erase_schedules(who).await?;
        let (threads, pending) = self.erase_all_threads(user).await?;
        let files = self.erase_account_files(user).await?;
        // The person's files are gone, so a purge row still waiting for its thread's files has no
        // more use for their name.
        self.ports.store().forget_purge_owner(user).await?;
        let prompts = self.erase_prompts_of(user).await?;
        let memory = self.erase_memory_of(user).await?;
        let presets = self.erase_team_presets_of(user).await?;
        let devices = self.erase_devices_of(user).await?;
        // the keys, the sign-up invitations, the memberships of other people's cloud agents and of shared projects, the kill-switch blocks, the records of safety stops the limit-profile assignment and the skills that name the person: both are rows the person's own account
        // owns, and the count is the one the "nothing to erase" check reads
        let keys = model_keys
            + self.erase_api_keys_of(user).await?
            + self.erase_signup_of(user).await?
            + self.erase_proof_of(user).await?
            + self.erase_kombi_memberships_of(user).await?
            + self.erase_projects_of(user).await?
            + self.erase_blocks_of(user).await?
            + self.erase_answer_reports_of(user).await?
            + self.erase_safety_stops_of(user).await?
            + self.erase_profile_of(user).await?
            + self.erase_skills_of(user).await?;
        // The seen roles are deleted but never counted: the request that erases wrote them itself (the identity layer
        // records a person's roles on each call), so they are no sign that an account existed.
        self.erase_person_roles_of(user).await?;
        let counts = self
            .ports
            .store()
            .pseudonymise_erased(user, &settings.pseudonym(user), kept_until)
            .await?;
        let found = Found {
            agents,
            link,
            servers,
            schedules,
            threads,
            files,
            prompts,
            memory,
            presets,
            devices,
            keys,
            counts,
        };

        if found.nothing() {
            return Ok(None);
        }
        self.account_counters.erased.fetch_add(1, Ordering::Relaxed);
        tracing::info!(
            threads = threads,
            files_pending = pending,
            agents = found.agents,
            servers = found.servers,
            prompts = found.prompts,
            kept_counts = found.counts,
            "an account was erased"
        );
        Ok(Some(AccountErased {
            threads_erased: threads,
            files_pending: pending,
            kept_until: (found.counts > 0).then_some(kept_until),
            identity_note: settings.identity_note.clone(),
        }))
    }

    /// Every thread of `owner`, edits, archived and child sessions included, newest first.
    pub(super) async fn all_threads(&self, owner: &UserId) -> Result<Vec<ThreadRecord>, AppError> {
        let store = self.ports.store();
        let mut all: Vec<ThreadRecord> = Vec::new();
        let mut before: Option<ThreadId> = None;
        loop {
            let mut listing = ThreadListing::recent(before, PAGE, true);
            listing.archived = orch_ports::ArchivedFilter::Include;
            listing.include_temporary = true;
            let page = store.list_threads(owner, listing).await?;
            let full = page.len() == PAGE as usize;
            before = page.last().map(|t| t.id);
            all.extend(page);
            if !full {
                return Ok(all);
            }
        }
    }

    /// How many threads of `owner` cannot be deleted now.
    pub(super) async fn working_threads(&self, owner: &UserId) -> Result<usize, AppError> {
        Ok(self
            .all_threads(owner)
            .await?
            .iter()
            .filter(|t| deletable(t.state, &t.job).is_err())
            .count())
    }

    /// Step 1: the person's cloud agents, each deleted as `deleteCloudAgent` deletes it (ADR 0131): at the
    /// platform, then its row. An agent the platform no longer has is deleted. Without the `cloudAgents`
    /// section the platform cannot be asked, and the rows stay. Returns how many agents went.
    async fn erase_cloud_agents(&self, owner: &UserId) -> Result<u64, AppError> {
        if !self.cloud_agents_enabled() {
            return Ok(0);
        }
        let person = Principal::of(owner.clone());
        let mut found = 0;
        // read again: an agent made while this was deleting is the person's too
        for _ in 0..self.cfg.max_commit_attempts.max(1) {
            let agents = self
                .list_my_cloud_agents(&person)
                .await
                .map_err(platform_failed)?;
            if agents.is_empty() {
                return Ok(found);
            }
            for agent in agents {
                match self.delete_cloud_agent(&person, agent.id.as_str()).await {
                    Ok(()) => found += 1,
                    // gone since it was listed: the person's own delete
                    Err(AppError::CloudAgent(CloudAgentRefusal::NotFound)) => {}
                    Err(e) => return Err(platform_failed(e)),
                }
            }
        }
        Err(AppError::Contended)
    }

    /// Step 2: the links. GitHub's grant is revoked at GitHub and then removed (ADR 0064); a provider that
    /// cannot be reached stops the erase (503), so a grant is never left that nobody can name. A
    /// deployment that links nothing has none to revoke. Returns how many links there were.
    async fn erase_links(&self, owner: &UserId) -> Result<u64, AppError> {
        let mut found = 0;
        for provider in LinkProvider::ALL {
            let Ok(flow) = self.link_flow(provider) else {
                continue;
            };
            if flow
                .status(owner, provider)
                .await
                .map_err(AppError::Link)?
                .is_none()
            {
                continue;
            }
            // `force` is never set: the grant at the provider is revoked or the erase stops.
            flow.unlink(owner, provider, false, self.ports.clock().now())
                .await
                .map_err(AppError::Link)?;
            found += 1;
        }
        Ok(found)
    }

    /// Step 3a: the person's own MCP servers, each revoked at the broker and then deleted (ADR 0046).
    async fn erase_servers(&self, who: &impl Requester) -> Result<u64, AppError> {
        let servers = match self.list_own_tool_servers(who).await? {
            OwnServers::Listed(servers) => servers,
            OwnServers::Off => return Ok(0),
            // A definition that does not read back cannot be listed, and nothing may be left that its
            // owner cannot see: the erase stops and an operator looks.
            OwnServers::Unreadable => {
                return Err(AppError::internal(
                    "a definition of a person's own server does not read back",
                ));
            }
            // a variant added later is a bug until it is mapped
            _ => {
                return Err(AppError::internal(
                    "the person's servers could not be listed",
                ));
            }
        };
        let mut found = 0;
        for server in servers {
            match self
                .delete_user_tool_server(who, server.id().as_str(), None)
                .await
            {
                Ok(()) => found += 1,
                // gone since it was listed: another call of this one, or the person's own delete
                Err(AppError::UserTool(orch_user_tools::UserToolRefusal::NotFound)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(found)
    }

    /// Step 3b: the person's schedules, deleted at the agent that keeps them and then here.
    async fn erase_schedules(&self, who: &impl Requester) -> Result<u64, AppError> {
        let owner = who.user();
        let schedules = match self.ports.store().list_schedules(owner, None).await {
            Ok(schedules) => schedules,
            // a store that keeps none has none to erase
            Err(ScheduleStoreError::Unsupported) => return Ok(0),
            Err(e) => return Err(AppError::Store(StoreError::unavailable(e))),
        };
        let mut found = 0;
        for schedule in schedules {
            match self.delete_schedule(who, &schedule.id).await {
                Ok(()) => found += 1,
                Err(AppError::NotFound) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(found)
    }

    /// Step 4: every thread of `owner`, in **batches**, each batch in one transaction
    /// ([`ThreadStore::delete_threads`]) with each thread at the version it was read at, then its files.
    /// A thread and the threads made from it by an edit, or as its children, go in the same batch (the
    /// store demands it), so a thread is erased whole or not at all; a family larger than a batch is one
    /// batch. A batch that committed stays committed: a call that stops part-way, and the call that
    /// follows it, find the rest. A thread that changed, or one made since, is read again; one that works
    /// is [`AccountRefusal::Busy`]. Returns how many threads went and how many of them have files the
    /// purge sweep still has to erase.
    pub(super) async fn erase_all_threads(&self, owner: &UserId) -> Result<(u64, u64), AppError> {
        let store = self.ports.store();
        let mut erased = 0_u64;
        let mut pending = 0_u64;
        // only a read that lost to another writer spends an attempt: a long account takes many rounds
        let mut conflicts = 0_u32;
        while conflicts < self.cfg.max_commit_attempts.max(1) {
            let threads = self.all_threads(owner).await?;
            if threads.is_empty() {
                return Ok((erased, pending));
            }
            let running = threads
                .iter()
                .filter(|t| deletable(t.state, &t.job).is_err())
                .count();
            if running > 0 {
                return Err(AccountRefusal::Busy { running }.into());
            }
            let nodes: Vec<(ThreadId, i64, Option<ThreadId>)> = threads
                .iter()
                .map(|t| (t.id, t.version, made_from(t)))
                .collect();
            let mut lost = false;
            for versions in erase_batches(&nodes, ERASE_BATCH) {
                let now = self.ports.clock().now();
                match store.delete_threads(owner, &versions, now).await {
                    Ok(()) => {}
                    // changed since it was read, or one went meanwhile: read again and decide again
                    Err(StoreError::VersionConflict | StoreError::NotFound) => {
                        lost = true;
                        break;
                    }
                    Err(e) => return Err(e.into()),
                }
                self.note_deleted(versions.len() as u64);
                erased += versions.len() as u64;
                for (thread, _) in &versions {
                    // The files, now that nothing can reference them. A failure is the sweep's: the row stays.
                    if !self.purge_files(*thread, Some(owner)).await {
                        pending += 1;
                    }
                    self.notify(Topic::Thread(*thread)).await;
                }
            }
            if lost {
                conflicts += 1;
            }
            // read again: a thread made while this one was erasing is the person's too
        }
        Err(AppError::Contended)
    }

    /// Step 5a: the files of the account that no thread names (ADR 0128). A deployment with no store
    /// kept none.
    pub(super) async fn erase_account_files(&self, owner: &UserId) -> Result<u64, AppError> {
        match self.erase_person_files(owner).await {
            Ok(files) => Ok(files),
            Err(AppError::Attachment(crate::app::AttachmentRefusal::NoStore)) => Ok(0),
            Err(e) => Err(e),
        }
    }

    /// Step 5d: the devices, settings, levels and notifications of the person (ADR 0077). Returns how many
    /// devices there were.
    async fn erase_devices_of(&self, owner: &UserId) -> Result<u64, AppError> {
        // the sealed addresses go first: the rows are what names them
        self.erase_sealed_addresses(owner).await?;
        let store = self.ports.store();
        let devices = store
            .list_devices(owner)
            .await
            .map_err(|e| AppError::Store(StoreError::unavailable(e)))?
            .len() as u64;
        store
            .erase_owner_notifications(owner)
            .await
            .map_err(|e| AppError::Store(StoreError::unavailable(e)))?;
        Ok(devices)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn id(n: u128) -> ThreadId {
        ThreadId(uuid::Uuid::from_u128(n))
    }

    fn lens(batches: &[Vec<(ThreadId, i64)>]) -> Vec<usize> {
        batches.iter().map(Vec::len).collect()
    }

    #[test]
    fn threads_with_no_family_fill_batches_of_the_size() {
        let nodes: Vec<_> = (1..=7).map(|n| (id(n), 1, None)).collect();
        assert_eq!(lens(&erase_batches(&nodes, 3)), [3, 3, 1]);
        assert!(erase_batches(&[], 3).is_empty());
    }

    #[test]
    fn a_family_is_never_split_and_a_large_one_is_a_batch_of_its_own() {
        // 1 <- 2 <- 3 (an edit of an edit), and 4 a child of 1; 5 and 6 alone
        let nodes = vec![
            (id(1), 1, None),
            (id(5), 1, None),
            (id(2), 1, Some(id(1))),
            (id(6), 1, None),
            (id(3), 1, Some(id(2))),
            (id(4), 1, Some(id(1))),
        ];
        let batches = erase_batches(&nodes, 2);
        let family: Vec<_> = batches
            .iter()
            .filter(|b| b.iter().any(|(t, _)| *t == id(1)))
            .collect();
        assert_eq!(family.len(), 1);
        let mut named: Vec<_> = family[0].iter().map(|(t, _)| *t).collect();
        named.sort();
        assert_eq!(named, [id(1), id(2), id(3), id(4)]);
        // every thread is in exactly one batch, with its version
        assert_eq!(lens(&batches).iter().sum::<usize>(), 6);
    }

    #[test]
    fn a_parent_already_gone_makes_its_child_a_root() {
        let nodes = vec![(id(2), 7, Some(id(1))), (id(3), 8, Some(id(2)))];
        assert_eq!(erase_batches(&nodes, 1), [vec![(id(2), 7), (id(3), 8)]]);
    }
}
