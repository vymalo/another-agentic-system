//! Configuration: command-line flags with environment fallback, and the `AGENTS_FILE`.
//!
//! [`Args`] is the clap layer: every setting is a flag whose value falls back to the
//! environment variable the service has always read (`--listen-addr` / `LISTEN_ADDR`, and so
//! on), so deployments do not change. Clap only *collects* the raw strings. Everything is then
//! validated by [`Config::load`], which is pure: the file system and the variables named by an
//! agent's `tokenEnv` are read through closures, and the tests build [`Args`] by hand, so they
//! never touch the process environment. Keeping the validation out of clap keeps one error
//! type: every problem is a [`ConfigError`] that names the variable, file or agent at fault,
//! carries no secret value, and exits with the configuration code (78) rather than clap's
//! usage code (2). Startup fails fast and fails closed.

mod agents;
mod args;
mod auth;
mod defaults;
mod error;
mod file;
mod gate;
mod hosts;
mod mcp;
mod models;
mod person;
mod registry;
mod root;
mod settings;
mod surface;
#[cfg(test)]
mod tests;
mod thread_tools;
mod values;
mod webhook;

#[cfg(all(feature = "artifacts-fs", feature = "artifacts-s3"))]
pub use file::load_store;
pub use file::{FlagSecrets, Loaded, load_database, secret_flags};
#[cfg(feature = "secrets-pg")]
pub use file::{UserSecretsOnly, load_user_secrets};
pub use orch_config::AuthMode;

#[cfg(feature = "agent-local")]
pub use agents::LocalAgentKind;
pub use args::Args;
pub use error::ConfigError;
pub use models::{EndpointSettings, ModelsSettings};
pub use person::{RateLimitRedisSettings, RateLimitStoreSettings};
pub use registry::RunBindingSettings;
pub use root::Config;
pub use settings::{AgentTlsFiles, AgentVerifySettings, InternalSettings, LogFormat};
pub use surface::Surface;
