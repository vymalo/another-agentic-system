# Signed requests to a tool server (v1)

- **Status:** **proposed (2026-11-02)**, implemented by the same change ([ADR 0080](../architecture/09-architecture-decisions.md)). The orchestrator's side is built (`orch-signed-request`, `orch-tools-mcp`, the relay, `toolServers[].signing`), proven on mocks and against the real `cratestack-cose` 0.17.2. **No tool server verifies it yet**: the first (vaam-apps, on a cratestack 0.17.2 MCP endpoint) is written against this page.
- **Not here:** the token an *agent* uses to call the orchestrator ([`thread-tools-v1.md`](thread-tools-v1/trying-it.md#the-token)). Third-party facts are marked *verified* or *unverified*: [Verified and unverified](signed-tool-requests-v1/verified-and-unverified-2026-11-02.md#verified-and-unverified-2026-11-02).

To a server configured for it, the relay sends one signed header on every HTTP request, not a static bearer. The server learns **which person** the call is for and can trust it. A signed server is sent **no bearer**; any other server gets what it got before. [Why](signed-tool-requests-v1/purpose.md).

More: [flow](signed-tool-requests-v1/flow.md), [header](signed-tool-requests-v1/header.md), [claim object](signed-tool-requests-v1/format.md), [claims](signed-tool-requests-v1/claims.md), [payload](signed-tool-requests-v1/payload.md), [digest](signed-tool-requests-v1/digest.md). The long page has [time, replay, checks, keys, the worked example and security notes](signed-tool-requests-v1/time.md#time).
