# Where it sits

The only crate that depends on every adapter and the only place that picks implementations ([ADR 0009](../../../../docs/architecture/09-architecture-decisions.md)). It has no logic of its own: that lives in [`orch-app`](../../../crates/app/README.md), [`orch-api`](../../../crates/api/README.md) and the surface crates (`orch-surface-agui`, `orch-surface-mcp`).

| Port | Adapter | Chosen by |
|---|---|---|
| `ThreadStore`, `Wakeup` | `orch-store-postgres` | fixed |
| `AgentClient` | `orch-agent-a2a`; with `agent-local`, `orch-agent-adam` routed by `ByTransport` | feature |
| `ArtifactStore` | `orch-artifacts-fs`, `orch-artifacts-s3` | `artifacts.store` (ADR 0032) |
| `SecretStore` | `orch-secrets-pg`, `orch-secrets-openbao` | `secrets.store` (ADR 0046) |
| `CredentialBroker` | `orch-credential-broker` | `userToolServers.enabled` plus `secrets` |

`Role` and `Host` come from `adam-host` in [adam-rs](https://github.com/vymalo/another-adam-rs), pinned to a full sha in `orchestrator/Cargo.toml` (ADR 0015); a PR bumps it. Without `agent-local` only `adam-host` and `adam-error` enter the tree: `cargo tree -p orchestrator -i adam-runtime` finds nothing.

`orch-config` validates the file; this binary reads it, the environment and the secret files into its own `Config` ([ADR 0034](../../../../docs/architecture/09-architecture-decisions.md)).
