# Thread tools: when `turn_output` is accepted

Part of [`turn_output`](turn-output.md).

**Accepted** only while the thread is `queued` or `working`, for the job the token names (the current job) and, once the turn has an announcement, under the token that made it. Otherwise a result with `isError: true` and the text `this turn is over`, nothing written. Other tool errors: `text must not be empty` (white space alone is empty), `text must be at most 65536 bytes`, and for a caller that is not the addressed agent (`ask:<n>`) that only the addressed agent announces its answer. A missing or non-string `text` or any other member is protocol error `-32602`. It is cut off after 30 seconds (`temporarily unavailable; try again` when the store is busy).

**A later call replaces the answer.** The log is append-only, so the earlier announcement stays and the reader's rule applies: the answer of a turn is the last message marked `answer` in it; an earlier one is working text.

More: [the rest of the turn](turn-output-turn.md).
