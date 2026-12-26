# Thread tools: the relay's tools on the endpoint

Part of [attached servers](attached-servers-and-the-relay-slice-8.md).

The relay is a provider (`ThreadToolProvider`), serving the attached servers allowed for the caller's agent.

**`tools/list`.** For each such server, the upstream `tools/list` is read with no cache and intersected with the allow-list.

- A tool is named **`<server>__<tool>`**. The id has no `_`, so the first `__` splits.
- It is left out with a warning when the name does not fit `^[A-Za-z0-9_-]{1,64}$`, which is the longest a model API takes (unverified here). It is also left out when the tool's own name starts with `_`.
- `title` is the upstream's, else `"<server name>: <tool>"`. `description` is the upstream's, cut at 8 KiB. `inputSchema` is the upstream's (`"type": "object"` when missing).
- `outputSchema` and `annotations` pass on, since the deployment trusts the servers it lists. `icons` is the configured icon as `[{"src": "data:…"}]`.
- A server that cannot be listed is logged and never fails the list. The tools its allow-list names stay, with `inputSchema` `{"type": "object"}` and a `description` that says the server gave no arguments. The agent can then call one and read why it failed. A server with no allow-list is left out.

More: [`_meta`](relay-meta.md).
