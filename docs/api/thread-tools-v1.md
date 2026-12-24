# A2A extension: thread tools (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/thread-tools/v1`.
- **Status:** ✅ built · ([tools](thread-tools-v1/the-tools.md)). The `dev/` scenarios `cargo xtask dev e2e tools`, `cargo xtask dev e2e mentions`, `cargo xtask dev e2e user-tools-relay` passed on the real agent image, not rechecked on the current pin; `cargo xtask ci upload-e2e` runs `request_upload`.
- **Decided in** [ADR 0023](../architecture/09-architecture-decisions.md) (token, endpoint), [0024](../architecture/09-architecture-decisions.md) (relay), [0026](../architecture/09-architecture-decisions.md) (`ask_agent`), [0008](../architecture/09-architecture-decisions.md).

One MCP endpoint per thread, through which an agent reaches the UI catalog, the tools attached and the agents it may ask. No tool server's credential travels in an A2A message or reaches the log or outbox ([ADR 0024](../architecture/09-architecture-decisions.md)),.

![The grant, the token and a first call](thread-tools-v1/flow.svg)

[The card](thread-tools-v1/card.md), [the message](thread-tools-v1/the-message.md), [the token](thread-tools-v1/token.md), [the endpoint](thread-tools-v1/endpoint.md), [the tools](thread-tools-v1/the-tools.md), [attached servers](thread-tools-v1/attached-servers-and-the-relay-slice-8.md), [own servers](thread-tools-v1/a-person-s-own-servers.md), [`ask_agent`](thread-tools-v1/ask-agent.md), [child task](thread-tools-v1/child-task.md), [`secret_collect`](thread-tools-v1/secret-collect.md), [security](thread-tools-v1/security.md), [verified](thread-tools-v1/verified-mcp-and-tokens.md).
