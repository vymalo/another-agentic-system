# A2A extension: thread tools (v1): The tools, part 12

Part 12 of [A2A extension: thread tools (v1): The tools](the-tools.md).

**When it is accepted.** Only while the thread is `queued` or `working`, for the job the token names (`job` is the
current job), and, once the turn has an announcement, under the token that made it. Otherwise it is a result with
`isError: true` and the text **`this turn is over`**, and nothing is written. The other tool errors say what is wrong:
`text must not be empty` (white space alone is empty), `text must be at most 65536 bytes`, and, for a caller that is not the
thread's addressed agent (`ask:<n>`, slice 10), that only the addressed agent announces its answer. A missing `text`, one
that is not a string and any other member are a protocol error (`-32602`) like any invalid argument. Like every built-in
tool it is cut off after 30 seconds (`temporarily unavailable; try again` when the store is busy: call again).

**A later call replaces the answer.** The log is append-only, so the earlier announcement stays and the rule is the
reader's: **the answer of a turn is the last message marked `answer` in it, and an earlier one is working text**
([`agui.md`](../agui/the-agent-s-words.md#the-agents-words)).

Next: [part 13](the-tools-13.md).
