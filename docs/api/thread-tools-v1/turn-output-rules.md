# Thread tools: when `turn_output` is accepted

Part of [`turn_output`](turn-output.md).

**Accepted** only while the thread is `queued` or `working`. It must be for the job the token names (the current job). Once the turn has an announcement, it must be under the token that made it. Otherwise the result has `isError: true` and the text `this turn is over`, and nothing is written.

Other errors:

- `text must not be empty` (white space alone is empty), and `text must be at most 65536 bytes`.
- for a caller that is not the addressed agent (`ask:<n>`), that only the addressed agent announces its answer.
- a missing or non-string `text`, or any other member, is protocol error `-32602`.

The call is cut off after 30 seconds (`temporarily unavailable; try again` when the store is busy).

**A later call replaces the answer.** The log is append-only, so the earlier announcement stays and the reader's rule applies. The answer of a turn is the last message marked `answer` in it. An earlier one is working text.

More: [the rest of the turn](turn-output-turn.md).
