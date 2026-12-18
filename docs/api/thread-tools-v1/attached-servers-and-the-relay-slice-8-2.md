# A2A extension: thread tools (v1): Attached servers and the relay (slice 8): What is attached, and by whom

Part 2 of [A2A extension: thread tools (v1): Attached servers and the relay (slice 8)](attached-servers-and-the-relay-slice-8.md).

### What is attached, and by whom

- **The deployment lists the servers a person may attach**, in the `toolServers` section of the orchestrator's YAML ([`config.md`](../config.md), [ADR 0034](../../architecture/09-architecture-decisions.md)). Per server `id`, `name`, `description`, `url` (`http(s)`, no credentials in it), `icon` (a `data:` URI of at most 8 KiB), `bearer` (a **secret reference**). `headers` (header name to a **secret reference**; `Authorization`, `Accept`, `Content-Type`, `Host`, `Mcp-Session-Id`, `Mcp-Protocol-Version` and `Last-Event-ID` are refused). `tools` (an allow-list of upstream tool names, default all). `agents` (the agent ids it may be attached for, default every agent). `defaultFor` (the agent ids whose new threads start with it attached, default none) and `timeoutSecs` (1 to 600, default 120). The keys are in [`config.md`](../config/toolservers.md#toolservers) and its schema; the loader refuses a bad list at startup (exit 78). A person cannot enter a URL here: this list is the deployment's.

Next: [part 3](attached-servers-and-the-relay-slice-8-3.md).
