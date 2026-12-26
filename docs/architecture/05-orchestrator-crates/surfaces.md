# Surfaces, authentication and the binary

Back to [Orchestrator crates](../05-orchestrator-crates.md). A surface is an inbound adapter; `ORCH_SURFACES` names the mounted ones.

| Crate | What it is |
|---|---|
| `orch-api` | The HTTP edge over `App`: RFC 9457 problems, resource API, health, the mount point. |
| `orch-rpc` | The chat API as CrateStack RPC, under `/rpc/` and `/public/rpc/`. |
| `orch-surface-agui` | AG-UI: run, connect stream, capabilities. |
| `orch-surface-mcp` | The MCP server at `/mcp`: `list_agents`, `start_job`, `get_job`, `wait_for_job`, `answer`, `cancel_job`, `search_threads`, `list_threads`, `get_thread`, `memory_scopes`, `memory_search`. |
| `orch-surface-thread-tools` | The per-thread MCP endpoint, opened by the thread token. Uses `Window`, `ToolServerClient`. |
| `orch-surface-model-relay` | A model endpoint per thread, opened by its own token. Off without a `modelRelay` section. |
| `orch-surface-webhook` | Signed CI reports (`/webhooks/ci`, `/webhooks/github`) that become inbox rows. |
| `orch-auth-header` | `auth.mode: proxy_header`. |
| `orch-auth-jwt` | `auth.mode: jwt`: OAuth2 bearer and DPoP tokens. |
| `orch-auth-edge` | `auth.mode: edge`, `jwt_or_edge`: the identity the edge stamps. |
| `orch-agent-verify` | An `axum` layer that checks an agent's `Request-Signature`. |
| `orchestrator` (`bin/`) | The composition root: reads configuration, picks one implementation per port, runs the roles of `ORCH_ROLE`. |

The three auth crates implement `Authenticator`. Cargo features switch optional crates on. Defaults: the surfaces, tool relay, platform registry and provisioner, both artifact stores, both secret stores, the three auth modes and `push-webpush`. Off: `agent-local`, `provisioner-dac-plane`, `window-fake`.
