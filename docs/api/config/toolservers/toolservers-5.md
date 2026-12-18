# The orchestrator's configuration file: toolServers (5 of 15)

[All parts](../toolservers.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `toolServers[].protocol` | `legacy` \| `2026-07-28`, `legacy`. The MCP revision the server speaks, which decides how a session opens. `legacy` opens with `initialize` and `notifications/initialized`, as every server did before. `2026-07-28` opens with **`server/discover`**, offers that revision only, and **never falls back to `initialize`**: a server that is not one is an error (`Protocol`), not a different conversation than the one configured. A server that speaks only `2026-07-28` (a cratestack MCP endpoint at 0.17) refuses `initialize`, so it needs this. Any other value is refused naming the key. *Verified 2026-11-29:* `rmcp` 3.9.0 has it (`ClientLifecycleMode::Discover`, `ClientServiceExt::serve_with_lifecycle`) | — | now ([ADR 0080](../../../architecture/09-architecture-decisions.md)) |
