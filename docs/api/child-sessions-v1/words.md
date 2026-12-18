# Child sessions: words

Part of [child sessions (v1)](../child-sessions-v1.md).

| Word | Meaning |
|---|---|
| **parent context** | The A2A context that owns the sessions (a thread's context, [ADR 0055](../../architecture/09-architecture-decisions.md)). |
| **session** | A helper's conversation. Its id is opaque. It lives in the parent context, not in one task, so a later parent task still has it. |
| **child context** | The A2A context of a session. The agent assigns it; a client treats it as opaque and never builds one. An agent may reserve a shape (adam-rs: `<parent context, escaped>/s/<session>`) and refuse a root message in that shape. |
| **round** | One task of the child context: the helper working on one message. Round 1 is the start; a message to an idle session starts the next. |
| **keep open** | Chosen at start. `false` (default): the session closes when its round ends. `true`: it goes idle after each round. |
