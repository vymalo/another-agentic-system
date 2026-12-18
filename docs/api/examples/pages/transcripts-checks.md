# Event transcripts: feeds, normalisation and checks

Part of [golden event transcripts](../README.md).

[`stream.feed.json`](../stream.feed.json) is a log and live text in the order one connection heard them: an array of `{"event": …}` and `{"live": {agent, messageId, offset, text, end}}`. Written by hand, since pieces and log travel on different channels and no run pins their interleaving (ADR 0027). The agent works, three pieces arrive (`Fib`, `onacci `, `in Rust.`), the log gives the whole message and the repeating status, the thread is `done`. [`reasoning-live.feed.json`](../reasoning-live.feed.json) is the same for reasoning ([ADR 0044](../../../architecture/09-architecture-decisions.md)): live pieces carry `"kind": "reasoning"`, the log says the whole `agent_reasoning` (`think-3`), then the reply's pieces and message follow.

**Normalised:** `threadId` is `<thread-id>` (a fork's source, `data.from.threadId`, is `<parent-thread-id>`), `at` is `<timestamp>`, an agent message's `messageId` is `<message-id>`, and the task id in front of a step's id and path is `T`.

[Producer and consumers](transcripts-producers.md).
