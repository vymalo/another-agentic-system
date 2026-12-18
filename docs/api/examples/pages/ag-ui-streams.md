# Golden event transcripts: AG-UI streams

This page is part of [Golden event transcripts](../README.md).

## AG-UI streams

[`agui/<name>.agui.json`](../agui/) is what a **viewer** (an AG-UI connect stream, see
[`../agui.md`](../../agui.md)) is shown for the same log: the frames `orch-agui-projection` produces
from each `<name>.events.json`, as an array of `{"id"?: <seq>, "event": <AG-UI event>}`. `id` is the
SSE `id:` a client resumes from, and is present only on the last frame of a log event with no text
message open. `threadId` is `<thread-id>` (a real thread id in any stream); the runs are
`run-<seq>`, the invocations `sub-<seq>`, and the interrupt `int-<seq>`.

Next: [part 2](ag-ui-streams-2.md).
