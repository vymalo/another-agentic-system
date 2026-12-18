# Kill switch: schedules an agent keeps

Part of [the kill switch](../kill-switch.md).

Schedules with `source: "agent"` live at the agent. If its card declares `pause` (a draft amendment of [`schedules/v1`](../schedules-v1/pause.md)), the orchestrator pauses the person's schedules there on the block. It resumes them on the lift. A resumed schedule fires from its next slot and never for one it missed. On each pass the schedule worker checks the agent's own list and repeats a call that failed.

An agent that does not declare `pause` still fires.

While the block stands, the orchestrator records no firing in the person's thread. It records none whose due time fell inside a block, even after the lift. A firing due before the block and still inside the look-back window is recorded after the lift.
