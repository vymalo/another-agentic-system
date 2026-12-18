# Which rows run a turn


- **A person's message** to a team thread is the **lead's** turn, in any thread state. The team path writes `turn_started` for the lead.
- **A routed turn** (an approved hand-off, `auto`, `after` or the fan-in) is an outbox row `team_turn{member}`. It is written in the commit of the `turn_started` or `fan_in` that routed it, on the unordered `ask` lane, so a fan-out's members run together. It names the member only. What the member is told is read from the log when it runs. A row whose turn the log no longer lists is skipped.
