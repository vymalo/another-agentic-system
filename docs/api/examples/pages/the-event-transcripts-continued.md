# Golden event transcripts: The event transcripts (continued)

This page is part of [Golden event transcripts](../README.md).

## The event transcripts (continued)

[`stream.feed.json`](../stream.feed.json) is not a transcript of a run: it is a log **and live text** in the order one connection
heard them (an array of `{"event": …}` as above and `{"live": {agent, messageId, offset, text, end}}`), written by hand because the
pieces and the log travel on different channels and no run can pin their interleaving (ADR 0027, MVP slice 6): the user asks,
the agent works, three pieces of the reply arrive (`Fib`, `onacci `, `in Rust.`), the log says the whole message and the
status that repeats it, and the thread is `done`.
[`reasoning-live.feed.json`](../reasoning-live.feed.json) is the same for reasoning ([ADR 0044](../../../architecture/09-architecture-decisions.md)):
the live pieces carry `"kind": "reasoning"` (absent for a reply), three of the model's reasoning arrive, the log says the whole `agent_reasoning`
(`think-3`), and then the reply's pieces and the log's message follow.

Next: [part 2](the-event-transcripts-continued-2.md).
