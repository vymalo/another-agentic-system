# What a member is told: the push

At the start of a turn the orchestrator tells a member what it missed (`orch_core::build_team_push`, pure). It is a rule of the core, not a route: a client sees only the text a member receives.

- **What.** Final messages, hand-off notes, fan-in results, checkpoint reasons, and changes of the brief. Nothing else.
- **Order.** Oldest first, after the member's `delivered_through` cursor, never twice, never the member's own. The brief is whole on the first turn, then only its changes. A member with `history: orchestrator-sends` is told the history every turn instead.
- **Labels.** Each entry starts with its author (`person`, `team` or `@member`), then `[note]`, `[result]`, `[checkpoint]` or `[brief]` for anything but a plain message. The core writes the label, never the text. Every line after the first gets two spaces of indent, and every other line ending becomes a newline first. No line of a text reads as a label or closes the fence.
- **Budget.** At most `pushTokens`, under the deployment's ceiling, a token being a quarter of a byte rounded up. Over it, no model is asked. Notes and results stay whole (16 KiB at most), and so do the 8 newest entries. Each older entry becomes one line of at most 400 characters, with a pointer to `read_thread`. If still over, the oldest lines go first, then the oldest whole entries, and the last note is cut.
- **Live state.** One last line of at most 1 KiB: who runs, the hand-offs spent, what waits.
- **Retry.** When an agent refuses a turn for context length, the orchestrator tries once at half the budget.
