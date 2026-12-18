# Mentions

`forwardedProps["vymalo.mentions"]` on the run that carries the message: `[{agentId, label, start, end, cardUrl?}]`, at most 16 (`null` or no member: none). `label` is `@` and 1 to 63 more characters and equals the message text at `start..end`. Offsets are **counted in UTF-16 code units** (an emoji is 2) and never split a surrogate pair. References are sorted by `start`, do not overlap, and the orchestrator never rewrites the text.

[`mentions-v1.md`](../../mentions-v1/checks.md) lists the checks, all before any write. A bad shape is 400. These are 422: a label or offset that does not hold, an unknown agent, a moved `cardUrl`. So are the thread's own agent and an agent the roles may not invoke. A registry that cannot answer is 503. With no message to carry them (an action, a cancel, an attach) they are checked for shape and ignored with a warning.

- **Log.** `user_message.mentions`, as sent. A message sent while a job runs adds its mentions to the job's set. A Stop & send carries them to the next job, offsets shifted by what precedes the message in the joined text.
- **Out.** `TEXT_MESSAGE_START.metadata["vymalo.mentions"]` of the user message: the same array. The label has no agent name: look it up by `agentId`. A run does not hear its own message back: chips come on the connect stream and later loads.
- **To the agent.** Only when its live card lists `mentions/v1` (the capabilities `custom` says so); any other agent gets the text as is.
