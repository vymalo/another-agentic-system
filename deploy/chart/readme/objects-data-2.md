# objects data, continued

Part of the [chart](../README.md), after [objects-data](objects-data.md).

| Object | What |
|---|---|
| `Deployment` chat + `ConfigMap` | `adam-agent` (the adam image, entrypoint replaced) over [`files/chat/`](../files/chat/) (`instructions.md`, the `subagents/` and the `modes/` a person picks from, `agent-mode/v1`), copies of `dev/agents/chat/agent/` that CI keeps equal; see the chat agent's helpers |
| `Deployment` + `Service` + `ConfigMap` oauth2-redis, `ExternalSecret`, `NetworkPolicy` | **off by default** (`oauth2Proxy.sessionStore: redis`): a small Redis for oauth2-proxy's sessions; uid 999, read-only root, no persistence unless asked; reached by oauth2-proxy only |
