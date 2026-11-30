---
sidebarTitle: "0114 · Search attached by URL"
---

# ADR 0114 — A search server that is not the chart's pod is attached by its URL

- **Status:** **Accepted (2026-11-29).** Card ANR-1648. It amends [ADR 0024](0024-mcp-tools-attached-per-conversation.md) (the `websearch` tool server was always the chart's own pod) and leaves [ADR 0050](0050-the-chat-has-sub-agents.md) as it is (the chat's researcher still reads the pod).

## Context

The deployment's web search is now **foundya** (`vaam-apps/foundya-rs`), a metasearch MCP server that replaced SearXNG on 2026-11-29. It is already an MCP server over Streamable HTTP at `POST /mcp` with a bearer token, and its one tool is `web_search`, the name of the pod's tool; it has no `fetch` yet. The chart's `webSearch` block can only deploy `dev/searxng-mcp` (providers `searxng` and `brave`), and `orchestrator.toolServers.websearch` always pointed at that pod's Service. To use foundya the chart would have had to grow a third provider and a pod that proxies one MCP server to another: an extra hop, an extra image, and a coupling to a product (invariant 1). The orchestrator's `toolServers[].url` already accepts any `http(s)` URL ([`docs/api/config.md`](../api/config.md#toolservers)), so the orchestrator needs nothing.

## Decision

1. **`orchestrator.toolServers.websearch.url`** (empty by default). Empty: the server is the chart's pod, as before, and the render is byte-for-byte what it was. A URL: `toolServers[websearch].url` is that URL, **no pod is needed**, and the bearer is the same file, the AWS property `externalSecrets.properties.searchMcpToken` (a deployment points that property at the server's token). The id, the relayed names (`websearch__web_search`) and the permissions stay the same, so a thread that attached it and an agent that knows it need nothing.
2. **Checked at render.** The URL is `http(s)://host[:port][/path]` with no user name, password, query or fragment (the token goes in the header, never the URL). `orchestrator.toolServers.websearch.enabled` no longer needs `webSearch.enabled` when a URL is given. A URL **together with** `webSearch.enabled` is refused: one source of search at a time.
3. **Tools.** The default `tools` list keeps `fetch` for the pod. A deployment that attaches a server without it sets `tools: [web_search]`.
4. **Protocol only.** Nothing names foundya in the chart: any MCP server with a bearer and a `web_search` tool is attachable. In-cluster plain http carries the bearer, as it does to the pod, so the orchestrator's startup warning for that server is expected.

## Consequences

- No hop and no image between the orchestrator and foundya; the pod, its Service, its NetworkPolicy and its Secret are not rendered. The orchestrator's egress is not restricted by the chart, so reaching the server needs no chart policy; the server's own policy decides who may call it (a deployment's concern).
- The chat agent of **this chart** (`chat.enabled`) takes its researcher's search from the pod only, so with a URL and no pod the researcher says it cannot search. A deployment whose chat agent is another release's (the platform's `chat`) is unaffected and attaches the search through the orchestrator's tool server.
- *Not proven live:* the render and the configuration are checked (`deploy/chart/tests/render-check.sh`); no orchestrator has called foundya.
