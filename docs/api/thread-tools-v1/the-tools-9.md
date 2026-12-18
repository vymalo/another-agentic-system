# A2A extension: thread tools (v1): The tools, part 9

Part 9 of [A2A extension: thread tools (v1): The tools](the-tools.md).

`catalog` is left out when `unchanged` is true, that is, when `knownDigest` is the current digest. A thread with no
catalog (the web that opened it sent none) answers `isError: true` with the text "this thread has no UI catalog;
answer in text". So does a thread whose current catalog is still a `ui-catalog/v1` document — one written before the
A2UI v1.0 cutover, which a v1.0 reader refuses (ADR 0075): it is never served, and the text says so. The call times out after 30 seconds. It reads the thread's catalog ledger and the matching
`ui_catalog` event; the token has already authorised the thread, so there is no further check of a user.

Next: [`turn_output`](the-tools-10.md).
