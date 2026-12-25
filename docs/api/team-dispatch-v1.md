# Running a team's turns (v1)

- **Status:** contract for [ADR 0074](../architecture/09-architecture-decisions.md), slice T3d. *Verified*: the in-memory tests on scripted agents. *Unverified*: Postgres in a deployed stack, and real agents.
- **Covers:** how a thread becomes a team, which rows run a member's turn, what a member is told, and how the thread settles.

## Forming a team

A run that creates a thread MAY carry `forwardedProps["vymalo.team"]`: the id of one of the caller's own presets. A value that is no preset id is a 400. On a run that continues a thread it is ignored with a warning: a team is formed once.

The thread is addressed to the preset's lead, whatever agent the request named. The `team_formed` event is written in the commit of the first message, so no turn can run before the team exists. It copies the preset: the lead, the members, `maxHandoffs`, `handoffApproval` and, when set, `checkpoints`. A preset that is not the caller's is a 404. A member's agent the caller may not use is a 422 `member_agent_refused`.

## More

- [Which rows run a turn](team-dispatch-v1/rows.md)
- [A member's turn and its tools](team-dispatch-v1/member-turn.md)
- [Settling the thread](team-dispatch-v1/settling.md)
- [A stop of the whole team](team-dispatch-v1/stop.md)
- Setting: `teams.approvalExpiry` is the seconds a hand-off waits for the person, 60 to 86400, default 1800 (chart value `orchestrator.teams.approvalExpiry`, null: not written).
