# A member's turn

One A2A task to the member's agent, in a context of the member's own. The binding adopts the context the agent assigns, once. A context another member holds fails the turn. After a crash, a claim finds the task by its message id before it sends again.

The member is told who the team is and how it hands work on. It is also told what was said to it, labelled `person`, `@member` or `team`, with later lines indented. It is told this is data. A member runs at the thread's tier and is sent none: a hand-off never raises it.

What the member says (messages, steps, usage, artifacts) is written as the agent's own words. Its task status is **not** applied: it ends the member's turn, which the ledger writes (`end_team_turn`). The trailing `@member` line is the hand-off.

When the task ends `failed` or `rejected` with words in its status, `turn_finished` keeps them as `reason` ([the log](../teams-v1/log.md)). The orchestrator's log line says only that a reason was there, and its length.

**Not built:** the push of what a member missed, the `hand_off` tool, live text, and a person's steer of a running member.

## The tools a member has

The thread-tools endpoint accepts a `main` token for the thread's addressed agent, and for the agent of a member still on the team. The second gets `checkpoint` and `read_thread` only. Each keeps its own checks.
