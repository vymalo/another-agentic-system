# A2A extension: thread tools (v1): The child task, part 3

Part 3 of [A2A extension: thread tools (v1): The child task](the-child-task.md).

- **The asked agent's token** has `caller = ask:<n>` and a `depth`. It gets the attached servers allowed for **it**, and
  `ask_agent` only while its depth is below the limit; it gets **no** `get_ui_catalog`, no `turn_output` (only the addressed
  agent announces the turn's answer) and no mentions metadata. It is never left out: an ask to an agent whose card lists
  `thread-tools/v1` is sent with its token or not at all (no issuer, or a token that cannot be minted: the ask fails with
  `state: failed` and the reason as `error`, `NotSent`, no task; [The message](the-message.md#the-message), *2026-10-17*). Its message also
  carries [`person`](the-message-8.md#the-person-member), what the person said in the thread, oldest first and bounded (*2026-10-17*).

Next: [part 4](the-child-task-4.md).
