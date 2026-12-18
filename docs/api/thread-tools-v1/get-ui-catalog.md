# Thread tools: `get_ui_catalog`

Part of [the tools](the-tools.md).

Returns the thread's current UI catalog ([`ui-catalog-v2.md`](../ui-catalog-v2.md)): the newest version recorded, as the v2 document the screen sent. The agent calls it when its copy may be stale, because a message has a digest it does not hold or it restarted. It also calls it when told `inline: false`. Its input and output do not change with `ui-catalog/v2`, so the extension stays v1.

Input: `{"knownDigest": "sha256:<64 hex>"}`, optional, no other member.

Output, as `structuredContent` and the same JSON in one text content. `catalogId` (string), `version` (integer, at least 1), `digest` (`sha256:<64 hex>`), `unchanged` (boolean), and `catalog` (object), left out when `unchanged` is true (`knownDigest` is the current digest). All but `catalog` are required; no other member.

A thread with no catalog (the web that opened it sent none) answers `isError: true`, "this thread has no UI catalog; answer in text". So does a thread whose current catalog is still a `ui-catalog/v1` document, written before the A2UI v1.0 cutover that a v1.0 reader refuses (ADR 0075). It is never served, and the text says so. The call times out after 30 seconds. It reads the thread's catalog ledger and the matching `ui_catalog` event. The token already authorised the thread, so no user check follows.
