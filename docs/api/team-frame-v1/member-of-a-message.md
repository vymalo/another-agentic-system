# The member of a message (team frame, part two)

Part of [the team frame](../team-frame-v1.md).

`vymalo.member` is a key of the `metadata` of two frames: the `SUBAGENT_STARTED` of a member's turn and the `TEXT_MESSAGE_START` of the agent's words in it. Its value is a member name.

The core picks the member by one rule, the same that labels a step in `read_thread` ([Reading a team's thread](../team-reading-v1.md)):

1. The agent runs **one** member of the team: that member.
2. The agent runs several members and **exactly one** has a turn running (`turn_started` without its `turn_finished`): that member.
3. Anything else: the key is **absent**. A client shows the agent's name.

A person's message, a status line and a thread that is no team's never carry the key.

## The note that settles the thread

When the floor goes back to the person, the core writes a `completed` status of the lead's agent. Its text ("You continued the checkpoint, so the team is idle.") is the orchestrator's words, not the lead's, and no member's turn runs then. So the projection draws it as one `TEXT_MESSAGE_START` with id `st-<seq>`, name `orchestrator`, actor `system`, **no** `subagentRunId` and no `vymalo.member`. It opens no `SUBAGENT_STARTED`. A replay and the live stream say the same.
