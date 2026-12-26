# orch-ports

One trait per infrastructure boundary, plus a conformance testkit and in-memory implementations. These are the ports of the ports-and-adapters split ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md), [`docs/orchestrator.md`](../../../docs/orchestrator.md)). `orch-app` and `orch-api` are written against them. No implementation type appears in a signature; swapping is at build time, not through plugins. Depends on `orch-core`.

| Port | Adapter crate |
|---|---|
| `ThreadStore`, `Wakeup` | `orch-store-postgres` |
| `AgentClient` | `orch-agent-a2a`, `orch-agent-adam` |
| `AgentRegistry` | `orch-registry-platform` |
| `AgentProvisioner` | `orch-provisioner-platform`, `orch-provisioner-dac-plane` |
| `ArtifactStore` | `orch-artifacts-fs`, `orch-artifacts-s3` |
| `ToolServerClient` | `orch-tools-mcp` |
| `ModelKeyGateway`, `ProjectPayer` | `orch-model-keys-gateway` |

Each port ships `*_conformance!` testkit macros and `Memory*` doubles. A new method on a trait is **provided** (a default that answers `Unsupported`) unless a page says required.

- [Store and artifacts](docs/store-model.md), [models](docs/model.md)
- [Schedules](docs/schedules.md) and [pause](schedules-pause.md)
- [Sending: parts, files, approvals](docs/sending.md), [`PersonFiles`](docs/person-files.md)
- [Push notifications](docs/notifications.md)
- [Account links and the link flow](docs/links.md)
- [Usage and limits](docs/usage-limits.md)
- [Teams, sign-up, blocks](docs/team-signup-blocks.md)
- [API keys and seen roles](api-keys.md), [a person's cloud agents](cloud-agents.md), [a person's own model key](model-keys.md)

**GitHub App webhooks (ADR 0136).** `GithubAppRegistry` finds an App from its `{hook}`. `GithubDeliveryLedger` records a delivery, answers a duplicate, applies the hourly limits from stored rows and writes the inbox row in one step. `MemoryGithubApps` and `MemoryGithubLedger` are the memory adapters. `InboxPayload::GithubEvent` carries a typed part and, apart, the untrusted text. `GithubAppDirectory` is the platform's registry read by hook (it holds ids and a secret path, never a secret), and `GithubTargets` says which Kombi, or which team's lead, an event of an App's owner goes to.
