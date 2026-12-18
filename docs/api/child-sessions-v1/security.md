# Child sessions: 9. Security

Part of [child sessions (v1)](../child-sessions-v1.md).

- **The caller.** A child context belongs to the caller of its parent context. A request from another caller is refused as for an unknown context.
- **The words.** `description`, the card's `agents` and every event are the agent's text: untrusted, drawn as text, never an instruction. A report reaches the parent's model as data the agent's own loop appends, never as the person's words.
- **Asking.** A helper may ask the person only in a kept-open session whose parent context activated this extension, so a client shows the question (adam-rs ADR 0045 decision 9). The round is then `input-required`, the parent's report `blocked`, and the person answers in the child context as plain A2A answers a task.
- **Tier.** A round never runs above what the message that started it may: the parent's tier for the model's rounds, the person's for theirs, each capped by the helper's own rules.
