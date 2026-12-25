//! In-memory implementations of the ports, for tests and for running the orchestrator
//! without any network dependency. Behind the `testkit` feature.

mod account_erase;
mod agent;
mod api_keys;
mod artifacts;
mod auth;
mod blocks;
mod cloud_agent_store;
mod cloud_agents;
mod comments;
mod entitlement;
mod fixtures;
mod github_apps;
mod links;
mod model;
mod model_forward;
mod model_keys;
mod notes;
mod notifications;
mod pending;
mod person_files;
mod person_roles;
mod platform_certificates;
mod profiles;
mod prompts;
mod provisioner;
mod registry;
mod run_leases;
mod schedules;
mod secrets;
mod signup;
mod signup_proofs;
mod store;
mod team_bindings;
mod teams;
mod tier;
mod tools;
mod user_tools;
mod vault;
mod wakeup;

pub use account_erase::MemoryAccountErase;
pub use agent::{
    AnswerFault, Call, STREAM_PIECES, ScriptedAgent, SendCall, VerdictScript, stream_id,
    stream_text,
};
pub use api_keys::MemoryApiKeys;
pub use artifacts::{Download, MemoryArtifacts};
pub use auth::MemoryAuth;
pub use blocks::MemoryPersonBlocks;
pub use cloud_agent_store::MemoryCloudAgentStore;
pub use cloud_agents::MemoryCloudAgents;
pub use entitlement::MemoryEntitlement;
pub use fixtures::{FixedClock, SeqIds, sample_releases};
pub use github_apps::{MemoryGithubApps, MemoryGithubLedger};
pub use links::MemoryAccountLinks;
pub use model::{ModelStep, ScriptedModel};
pub use model_forward::{ForwardStep, ScriptedForwarder};
pub use model_keys::{ChaosHook, Fault, MemoryModelKeyStore, MemoryModelKeys, OwnCallRefusal};
pub use notifications::{MemoryNotificationStore, MemoryPushSender};
pub use pending::MemoryPendingAuthorizations;
pub use person_files::MemoryPersonFiles;
pub use person_roles::MemoryPersonRoles;
pub use platform_certificates::{FAILURE_PAUSE_PASSED, MemoryPlatformClientCertificates};
pub use profiles::MemoryProfileAssignments;
pub use provisioner::MemoryProvisioner;
pub use registry::{MEMORY_SOURCE, MemoryRegistry};
pub use run_leases::{MemoryModelCredentials, MemoryRunBindingStore, MemoryRunLeases};
pub use secrets::MemorySecretStore;
pub use signup::MemorySignupInvites;
pub use signup_proofs::MemorySignupProofs;
pub use store::MemoryStore;
pub use tier::FixedTier;
pub use tools::{MemoryToolServer, MemoryToolServers, ToolScript};
pub use user_tools::MemoryUserToolServers;
pub use vault::MemoryVault;
pub use wakeup::MemoryWakeup;
