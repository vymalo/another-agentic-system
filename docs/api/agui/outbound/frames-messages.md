# Frames: user messages

| Log event | Context | Frames |
|---|---|---|
| `user_message{text, mentions?, parts?}` | No run open | Open a run. Viewer: `TEXT_MESSAGE_START{messageId, role:"user", metadata:{"vymalo.actor", "vymalo.at", "vymalo.mentions"?}}` → `TEXT_MESSAGE_CONTENT{delta:text}` → `TEXT_MESSAGE_END` |
| `user_message` | Run open (a person sent while the agent works, ADR 0036) | The open run ends and the message opens its own: any open text message ends (a live draft as abandoned), `SUBAGENT_FINISHED{outcome:{type:"suspended"}}` (no `interruptIds`) for the open invocation, `STATE_SNAPSHOT` (state unchanged), `RUN_FINISHED{outcome:{type:"success"}}`; then `RUN_STARTED{runId: the message's, else "run-<seq>"}` → `STATE_SNAPSHOT` → the user triad, with `vymalo.delivery` and `vymalo.mentions` in the `START`'s metadata when the log has them. The agent's next event re-opens the same invocation (`SUBAGENT_STARTED`, same id), as after an answered question ([sending](../run/send-while-working.md)) |
| `user_message` with `delivery: "wait"` | A chat of a [shared project](../../shared-projects-v1/chats.md) (ADR 0139) | As above, or a run of its own when none is open. What the agent asked stays asked. When the agent does not work, the run ends right after the message, on the same interrupt if one is open |
| `message_waited{messageId, person, outcome}` | the same | `CUSTOM{name:"vymalo.waiting", value:{messageId, person, outcome, at}}`. `started` first ends an open run and opens the run of the message, whose `RUN_STARTED` names its writer |
