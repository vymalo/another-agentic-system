//! The defaults and bounds of the settings that have one.

pub(super) const DEFAULT_LISTEN_ADDR: &str = "0.0.0.0:8080";

pub(super) const DEFAULT_DATABASE_MAX_CONNECTIONS: u32 = 10;

pub(super) const DEFAULT_DATABASE_ACQUIRE_TIMEOUT_MS: u64 = 30_000;

/// How long one statement of a request may run, unless the file or the variable says otherwise.
pub(super) const DEFAULT_DATABASE_STATEMENT_TIMEOUT_MS: u64 = 30_000;

pub(super) const DEFAULT_DISPATCHER_CONCURRENCY: usize = 32;

pub(super) const DEFAULT_OUTBOX_LEASE_SECS: u64 = 30;

pub(super) const DEFAULT_VERIFIER_WATCH_SECS: u64 = 5;

/// The ranges of `asks.*` / `ORCH_ASK_*` (`docs/api/thread-tools-v1.md`); the defaults are the
/// core's (the owner's decision 6 of plan 11).
pub(super) const ASK_DEPTH_RANGE: (u8, u8) = (1, 4);

pub(super) const ASK_PER_JOB_RANGE: (u32, u32) = (1, 64);

pub(super) const ASK_RUNNING_RANGE: (u32, u32) = (1, 16);

pub(super) const ASK_TIMEOUT_SECS_RANGE: (u64, u64) = (10, 7200);

pub(super) const DEFAULT_MODEL_TIMEOUT_SECS: u64 = 20;

/// `AGENT_REGISTRY_TIMEOUT_SECS`, when unset, and the most it may be.
pub(super) const DEFAULT_REGISTRY_TIMEOUT_SECS: u64 = 3;

pub(super) const MAX_REGISTRY_TIMEOUT_SECS: u64 = 60;

/// `AGENT_REGISTRY_MAX_AGE_SECS`, when unset, and the most it may be.
pub(super) const DEFAULT_REGISTRY_MAX_AGE_SECS: u64 = 60;

pub(super) const MAX_REGISTRY_MAX_AGE_SECS: u64 = 3600;

/// `RUN_BINDING_TIMEOUT_SECS`, when unset, and the most it may be.
pub(super) const DEFAULT_RUN_BINDING_TIMEOUT_SECS: u64 = 5;

pub(super) const MAX_RUN_BINDING_TIMEOUT_SECS: u64 = 30;

#[cfg(feature = "agent-local")]
pub(super) const DEFAULT_AGENT_LOCAL_CONCURRENCY: usize = 4;

pub(super) const DEFAULT_SHUTDOWN_GRACE_SECS: u64 = 15;

pub(super) const DEFAULT_MCP_WAIT_MAX_SECS: u64 = 3600;

/// The largest `MCP_WAIT_MAX_SECS`: a day. A wait is a request that stays open.
pub(super) const MAX_MCP_WAIT_MAX_SECS: u64 = 86_400;

pub(super) const DEFAULT_MCP_WAIT_MAX_CONCURRENT: usize = 256;

pub(super) const DEFAULT_MCP_WAIT_MAX_PER_USER: usize = 16;

/// The shortest bearer token: 32 bytes, what `openssl rand -base64 32` gives (43 characters).
/// Static tokens never expire and nothing slows a guess down.
pub(super) const MIN_MCP_TOKEN_BYTES: usize = 32;

/// `WEBHOOK_GENERIC_MAX_SKEW_SECS`, when unset (ADR 0017).
#[cfg(feature = "surface-webhook")]
pub(super) const DEFAULT_WEBHOOK_MAX_SKEW_SECS: u64 =
    orch_surface_webhook::generic::DEFAULT_MAX_SKEW_SECS;
