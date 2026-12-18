# A2A extension: thread tools (v1): Attached servers and the relay (slice 8), part 7

Part 7 of [A2A extension: thread tools (v1): Attached servers and the relay (slice 8)](attached-servers-and-the-relay-slice-8.md).

- **`tools/list`.** For each such server, the upstream `tools/list` (no cache: each request lists again), the allow-list
  intersected with what the upstream says. A tool is named **`<server>__<tool>`** and left out (with a warning) when that
  name does not fit `^[A-Za-z0-9_-]{1,64}$` (the longest name a model API takes; *unverified* here, the limit of the
  providers the orchestrator's agents use) or the tool's own name starts with `_`. The id has no `_`, so the first `__` is
  the split. `title` is the upstream's, else `"<server name>: <tool>"`; `description` is the upstream's, cut at 8 KiB;
  `inputSchema` is the upstream's (with `"type": "object"` when missing); `outputSchema` and `annotations` are passed on
  (the deployment trusts the servers it lists); `icons` is the configured icon as `[{"src": "data:…"}]`, or none. A server
  that cannot be listed is left out of the answer and logged; it never fails the whole list.
- **Each tool's `_meta`** says what the orchestrator does with a call:

  ```json
  {"_meta": {"thread-tools/v1": {"reportsStep": true, "timeoutSecs": 125}}}
  ```

Next: [part 8](attached-servers-and-the-relay-slice-8-8.md).
