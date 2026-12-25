# Thread tools: attached servers

Part of [thread tools (v1)](../thread-tools-v1.md).

Built 2026-10-02; it amends [ADR 0024](../../architecture/09-architecture-decisions.md).

**The deployment lists the servers a person may attach**, in `toolServers` of the orchestrator's YAML ([`config.md`](../config.md), [ADR 0034](../../architecture/09-architecture-decisions.md), keys in [`config.md`](../config/tools/tool-servers.md)). Each has:

- `id`, `name`, `description` and `url` (`http(s)`, no credentials).
- `icon` (a `data:` URI up to 8 KiB) and `bearer` (a secret reference).
- `headers` (name to secret reference; `Authorization`, `Accept`, `Content-Type`, `Host`, `Mcp-Session-Id`, `Mcp-Protocol-Version` and `Last-Event-ID` are refused).
- `tools` (allow-list of upstream names, default all) and `agents` (default every agent).
- `defaultFor` (agents whose new threads start with it attached, default none).
- `timeoutSecs` (1 to 600, default 120).

A bad list is exit 78. A person cannot enter a URL here; [their own servers](a-person-s-own-servers.md) come on top ([ADR 0046](../../architecture/09-architecture-decisions.md)).

More: [attaching and defaults](attached-servers-attach.md), [the person's stamp](person-stamp.md).
