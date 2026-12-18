# A2A extension: thread tools (v1): The message, part 2

Part 2 of [A2A extension: thread tools (v1): The message](the-message.md).

`url` is `THREAD_TOOLS_URL` plus `/thread-tools/<threadId>/mcp`. `expiresAt` is the token's `exp` as RFC 3339. The URI
is also added to the `A2A-Extensions` header and to `message.extensions`. **Every message gets its own token**, a
follow-up included; an agent keeps using the newest one it was given, and a task that outlives its token is why the
lifetime is long (below). When servers are attached to the thread the metadata also has [`attached`](the-message-5.md#the-attached-member),
and an asked agent's message also has [`person`](the-message-8.md#the-person-member), what the person said in the thread (*2026-10-17*).

The orchestrator never writes the token to the event log, to the outbox payload or to any log or trace field. What
travels inside the orchestrator is a non-secret grant (the thread, the job, the agent, the caller and the depth) on the
send request; only the A2A adapter mints the token, at the moment it sends, and the types that hold it print
`[redacted]`. The agent must treat it as a secret: not in the model's context, not in its own logs.

Next: [part 3](the-message-3.md).
