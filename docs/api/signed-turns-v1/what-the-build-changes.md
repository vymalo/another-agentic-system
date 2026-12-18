# Signed turns: what the build changes

Part of [signed turns (v1)](../signed-turns-v1.md).

- The A2A client reads the card entry (the closed set of extensions gains one member) and activates the URI. It reads `metadata[URI]` and runs the checks in a pure function, with no I/O and the key set passed in.
- Each store adapter gains a member for a thread's rows beside the log. The refusal is a tracing line and a counter, not an event. `agent_message` gains the closed `signed` member and the step-mark map.
- `orchestrator/schema/chat.cstack`, additive only: the export gains a rows member and its keys, and the message and step gain `vymalo.signed`. No frame carries rows.
- The fork path sends the rows when the agent lists the URI and falls back to text on `-32602`.
- adam-rs: its slice T4 (card entry, message member, continuation from rows). Until then nothing here runs.

[Conformance](conformance.md).
