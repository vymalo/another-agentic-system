# A2A extensions: trust and build

Part of [the extension index](extensions.md#the-table), which says what the columns mean.

| Extension | URI suffix | Status | Defined by, served by | Used by | What it is for | Contract, decided in |
|---|---|---|---|---|---|---|
| **Trusted components** | `trusted-components/v1` | ⚠️ partial · both halves built for `McpCredential` and `ApiKeyCreate` ([ADR 0083](../architecture/09-architecture-decisions.md)) | this system writes it; the agent asks, the client draws | agents that need a secret from a person | The agent names a component; the client draws its own interface, and the agent gets only a receipt, never a secret. | [`trusted-components-v1.md`](trusted-components-v1.md), ADR 0083 |
| **Credential request** | `credential-request/v1` | 🚧 planned · nothing written or built | the orchestrator (to be) | agents that need a credential | Reserved: ask the person for a credential without seeing it, beside `trusted-components/v1`. | none yet |
| **Build** | `build/v1` | ✅ built · adam's own; adam lists `{revision, folderDigest}` and the orchestrator reads it | adam-rs | adam agents | Which build and agent files answer, so a run records what served it. Nothing to activate. | adam-rs ADR 0028 |
