//! Local agents for the orchestrator: [`AgentClient`](orch_ports::AgentClient) over adam-rs agents
//! that run in the orchestrator's own process, in two builds.
//!
//! A remote agent stays a plain A2A agent behind `orch-agent-a2a`. This crate is the other way to
//! reach an agent: no card URL, no network hop.
//!
//! **The server build** (feature `server`, ADR 0015). The orchestrator's binary links it only behind
//! its off-by-default Cargo feature `agent-local`.
//!
//! * [`LocalAgents`] owns one adam-rs runtime per process, with every configured
//!   [`LocalKind`] registered, a journal in the orchestrator's own Postgres (tables and
//!   `NOTIFY` channels prefixed [`TABLE_PREFIX`]) and a worker.
//! * [`LocalAgentClient`] is the [`AgentClient`](orch_ports::AgentClient) the dispatcher
//!   calls. It drives the runtime through the A2A `TaskBackend` seam and maps the results with
//!   `orch-a2a-mapping`, so its idempotency keys are the HTTP adapter's.
//!
//! Everything durable is in the store: a process that dies loses nothing, and another one
//! resumes each run from its last commit once the lease has expired.
//!
//! **The embedded build** (feature `embedded`, ADR 0076 decision 5). [`EngineAgentClient`] is the
//! [`AgentClient`](orch_ports::AgentClient) over an [`adam_engine::Engine`] the application builds
//! and owns: its agent, its model client, its store (adam's SQLite store, re-exported as
//! [`adam_store_sqlite`]) and its own tools ([`host_tools`]). No Postgres driver, no HTTP server and
//! no runtime of this crate's own are linked. See the crate README and `docs/orchestrator.md`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[cfg(feature = "server")]
mod agents;
#[cfg(feature = "server")]
mod client;
#[cfg(feature = "server")]
mod echo;
#[cfg(feature = "embedded")]
mod engine;
#[cfg(feature = "server")]
mod error;
#[cfg(feature = "server")]
mod sweep;

#[cfg(feature = "testkit")]
pub mod testkit;

#[cfg(feature = "server")]
pub use agents::{DIRECT_CONNECTIONS, LocalAgents, LocalKind, LocalOptions, PoolTuning};
#[cfg(feature = "server")]
pub use client::LocalAgentClient;
#[cfg(feature = "server")]
pub use error::LocalAgentsError;
#[cfg(feature = "server")]
pub use sweep::JournalSweep;

#[cfg(feature = "embedded")]
pub use adam_engine;
#[cfg(feature = "embedded")]
pub use adam_store_sqlite;
#[cfg(feature = "embedded")]
pub use engine::{
    EngineAgentClient, HostToolCall, HostToolOutcome, HostToolSpec, HostTools, PromptSigner,
    RunFollower, host_tools,
};

/// The prefix of every table and every `NOTIFY` channel of the local agents' journal
/// (`orch_agent_runs`, `orch_agent_journal`, `orch_agent_meta`, `orch_agent_push`,
/// `orch_agent_blob`, `orch_agent_run_blob`, `orch_agent_body`; `orch_agent_events`,
/// `orch_agent_signals`). It keeps them apart from the orchestrator's own (`threads`, `events`,
/// `a2a_bindings`, `outbox`; `orch_thread`, `orch_outbox`, `orch_resync`) in the shared database.
#[cfg(feature = "server")]
pub const TABLE_PREFIX: &str = "orch_agent_";
