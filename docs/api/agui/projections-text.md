# What the log projects to: text, forks and stamps

Part of the [AG-UI binding](../agui.md). More than messages and tool calls.

| Frame or field | What it says |
|---|---|
| `SUBAGENT_STARTED` `sub-session-<seq>`, `vymalo.session` | A child session; the child thread is in the metadata ([ADR 0072](../../architecture/09-architecture-decisions.md), [`child-sessions-v1.md`](../child-sessions-v1.md)). |
| Live text frames | The words of a reply still being written. Not in the log, never resume points, merged by message id with the final message ([ADR 0027](../../architecture/09-architecture-decisions.md), [how](the-agent-s-words/the-agents-words-6.md#live-text)). |
| `metadata["vymalo.purpose"]` = `working` or `answer` | What an agent's words are for, on `TEXT_MESSAGE_START`. A live message that turns out to be working text says so on its `END` ([ADR 0031](../../architecture/09-architecture-decisions.md)). |
| `vymalo.fork` activity, `thread.forkedFrom` | The `thread_forked` event is a run of its own; every later snapshot names the source ([ADR 0029](../../architecture/09-architecture-decisions.md), [Forks](forks/forks.md#forks)). |
| `metadata["vymalo.at"]` | When the log event happened (RFC 3339, the event's `at`), on the person's `TEXT_MESSAGE_START` and on `SUBAGENT_STARTED`. The runtime's own stamp is the time the frame reached the browser, which for a reload is the moment of opening: show this one. A shared thread keeps the event's `at`, also on an inert placeholder for an event the reader may not see. |
