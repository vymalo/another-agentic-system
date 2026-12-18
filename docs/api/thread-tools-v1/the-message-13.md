# A2A extension: thread tools (v1): The message, part 13

Part 13 of [A2A extension: thread tools (v1): The message](the-message.md).

- **Forks.** A fork's log begins with a copy of its parent's events up to the cut
  ([ADR 0029](../../architecture/09-architecture-decisions.md); *verified 2026-10-17*: the Postgres store copies
  `… FROM events WHERE thread_id = $2 AND seq <= $3`, every kind, and the memory store filters `seq <= cut`), so the copied
  `user_message`s count on their own, and the agent of a fork is told what the person said in the parent too.
- **Only on an ask.** Never on the addressed agent's message (it has the messages themselves; the core refuses to mint a
  `main` grant that carries it, `ToolsGrant::is_consistent`), never for the verifier (no grant), never without a token (it rides
  under the URI, so a card without the extension gets nothing, as before). `said` may be empty (a thread whose person
  messages are all blank).

Next: [part 14](the-message-14.md).
