# A2A extension: thread tools (v1): Attached servers and the relay (slice 8), part 10

Part 10 of [A2A extension: thread tools (v1): Attached servers and the relay (slice 8)](attached-servers-and-the-relay-slice-8.md).

  **The key.** MCP reserves `_meta` for protocol metadata and gives its keys a format: an optional prefix of dot-separated
  labels followed by a slash, then a name (*verified 2026-10-02*, [below](verified-and-unverified-2026-10-02.md#verified-and-unverified-2026-10-02)). The full URI
  of this extension is not a key of that format, so the key here is **`thread-tools/v1`** (prefix `thread-tools`, name `v1`,
  not a reserved prefix). The A2A message's metadata, which A2A leaves to extensions, keeps the full URI.
- **`tools/call`.** The request's `_meta["thread-tools/v1"]` may carry, both optional and at most 256 bytes each:

Next: [part 11](attached-servers-and-the-relay-slice-8-11.md).
