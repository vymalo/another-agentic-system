# Signed turns: refusals and the mark

Part of [signed turns (v1)](../signed-turns-v1.md).

**A refused row is never shown as the agent's verified content.** Nothing of it is stored, projected, exported or sent back. "Logged" is a tracing line and a counter `signed_turns_refused_total{reason}`. The line holds the reason, the `kid`, the `idx` and the task id, never row content or a signature. The counter's set is closed, with no thread or agent in a label. The task is not failed. Its message and steps are plain A2A and are shown, marked unverified.

**The comparison.** When the rows verify, the orchestrator compares the task's final message text with the last assistant row's content. It compares each tool step's output with its tool row. The comparison is a pure function outside `transition`, and its result is an input of the event.

[The mark](the-mark.md).
