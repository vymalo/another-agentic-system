# Thread tools: the relay's tools on the endpoint

Part of [attached servers](attached-servers-and-the-relay-slice-8.md).

The relay is a provider (`ThreadToolProvider`), serving the attached servers allowed for the caller's agent.

**`tools/list`.** For each such server, the upstream `tools/list` (no cache), the allow-list intersected with what the upstream says. A tool is named **`<server>__<tool>`** and left out with a warning when that name does not fit `^[A-Za-z0-9_-]{1,64}$` (the longest a model API takes; unverified here) or the tool's own name starts with `_`. The id has no `_`, so the first `__` splits. `title` is the upstream's, else `"<server name>: <tool>"`; `description` the upstream's, cut at 8 KiB. `inputSchema` the upstream's (`"type": "object"` when missing); `outputSchema` and `annotations` pass on (the deployment trusts the servers it lists). `icons` is the configured icon as `[{"src": "data:…"}]`. A server that cannot be listed is left out and logged, never failing the list.

More: [`_meta`](relay-meta.md).
