//! The adapters behind the App webhook surface (ADR 0135, ADR 0009).
//!
//! | Port | Adapter | Does |
//! |---|---|---|
//! | [`GithubAppRegistry`](orch_ports::GithubAppRegistry) | [`PlatformGithubApps`] | finds the App of a hook in the platform's registry, reads its webhook secrets, keeps both a minute |
//! | [`WebhookSecretSource`] | [`OpenBaoWebhookSecrets`] | a **read** of `<mount>/data/<path>` in OpenBao KV v2, over the pod's Kubernetes login |
//! | [`GithubTargets`](orch_ports::GithubTargets) | [`KombiTargets`] | the Kombi an event is for: the label's, the App's, else the default |
//!
//! Nothing here writes a secret, and nothing puts one in a log or an error.

mod openbao;
mod registry;
mod targets;

pub use openbao::{BuildError, OpenBaoAuth, OpenBaoWebhookConfig, OpenBaoWebhookSecrets};
pub use registry::{PlatformGithubApps, RegistryConfig, WebhookSecretSource};
pub use targets::KombiTargets;
