# Thread history: tests the contract has

Part of [thread history pages](../history.md).

- **`agui-projection/tests/history.rs`.**
  - The tiling property of rule 1, over every golden and generated logs, for every `limit` and with a byte cap smaller than a chain. The logs cover steering, forks, surfaces, usage and a settled chain then an open one. They also cover a thread with no person message, a thread of one turn, and a log ending in frameless events.
  - The self-containment listing of rule 5, with a surface updated in a later turn.
  - A steered chain never cut.
  - `before`, `since` and `after` on their boundaries. These are `before=1`, `before` beyond the log, `limit` larger than the thread, and a thread whose only chain is open (an empty page, `end` 0).
- **`agui-projection/tests/projection_digests.rs`.** The digest table of rule 7, and that the meta is part of the frames.

[HTTP and web tests](tests-http-and-web.md).
