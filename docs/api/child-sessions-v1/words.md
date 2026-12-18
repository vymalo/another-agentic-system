# Child sessions: words

Part of [A2A extension: child sessions (v1)](../child-sessions-v1.md).

| Word | Meaning |
|---|---|
| **parent context** | The A2A context of the conversation that owns the sessions (a thread's context, [ADR 0055](../../architecture/09-architecture-decisions.md)). |
| **session** | A helper's conversation, with an opaque id. It lives in the parent context, not in one task, so a later parent task still has it. |
| **child context** | The A2A context of a session. The agent assigns it; a client never builds one. An agent may reserve a shape (adam-rs: `<parent context, escaped>/s/<session>`) and refuse a root message with it. |
| **round** | One task of the child context: the helper working on one message. Round 1 is the start; a message to an idle session starts the next. |
| **keep open** | Chosen at start. `false` (default): the session closes when its round ends. `true`: it goes idle after each round. |

A session is `Working`, `Idle` (keep open, between rounds) or `Closed`. A message to the child context wakes an idle session. A close, or the agent's idle limit, ends it.
