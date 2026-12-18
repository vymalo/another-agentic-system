# Thread history: cut, self-containment, cursor and versions

Part of [thread history pages](../history.md).

**4. Cut.** The server folds and closes a chain buffer at each settled point. It keeps the last `limit` turns' worth of buffers in a ring. It adds one turn for a chain still open, and at most 512 chains for a thread with no person's message.

- When the frames' bytes exceed `server.history.maxPageBytes`, it drops the oldest chains until they fit. A catch-up, which must start where it was asked to, drops the newest. Chains between turns count, so a thread with no person's message (a webhook, a CI-driven thread) is bounded too.
- The newest chain is never dropped. A single chain larger than the cap is returned whole. A page is cut at chain starts only.
- The cap applies as the fold goes, on a running total of what the ring holds. The fold holds at most the cap, the turn it cuts through and the chain being written (`History::peak_bytes`). The page is the one the end of the read would have made, a capped page being the newest part of the uncapped one.

[Self-containment and the cursor](rules-self-contained.md).
