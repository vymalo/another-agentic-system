# Running a team's turns (v1)

- **Status:** contract written 2026-12-14 for [ADR 0074](../architecture/09-architecture-decisions.md), slice T3d (the dispatcher). It describes what the orchestrator does. *Verified 2026-12-14*: the in-memory tests of `orch-core`, `orch-app` and `orch-surface-thread-tools` on scripted agents. *Unverified*: the Postgres store behind it in a deployed stack, and real agents.
- **What it covers:** how a thread becomes a team and which rows run a member's turn. It also covers what a member is told, how a turn ends, how the thread settles and `teams.approvalExpiry`.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

## Forming a team

A run that creates a thread MAY carry `forwardedProps["vymalo.team"]`: the id of one of the caller's own presets. The value is read on every run: one that is not a preset id is a 400. On a run that continues a thread it is ignored with a warning, because a team is formed once.

The thread is addressed to the preset's lead, whatever agent the request named. The `team_formed` event is written in the commit of the first message, so no turn of the thread can run before the team exists. It is a copy of the preset: the lead, the members and, always, `maxHandoffs`, `handoffApproval` and (when set) `checkpoints`. A preset that is not the caller's is a 404. A member's agent the caller may not use is a 422 `member_agent_refused`.

## Which rows run a turn

- **A person's message** to a team thread that is not over is the **lead's** turn. The delegation row is taken by the team path, which writes `turn_started` for the lead.
- **A routed turn** is an approved hand-off, `auto`, `after` or the fan-in. It is an outbox row `team_turn{member}`, written in the commit of the `turn_started` or `fan_in` that routed it. It is on the unordered `ask` lane, so the members of a fan-out run at the same time. It names the member only: what the member is told is read from the log when it runs. A row whose turn the log no longer lists is skipped.

## A member's turn

One A2A task to the member's agent, in a context of the member's own. The binding adopts the context the agent assigns, once. A context another member holds fails the turn. A claim that follows a crash finds the task by the message id before it sends again.

The member is told who the team is and how it hands work on. It is also told what was said to it, labelled `person`, `@member` or `team`, with every line after the first indented. It is told this is data. A member runs at the thread's tier and is sent none: a hand-off never raises it.

What the member says (messages, steps, usage, artifacts) is written as the agent's own words. Its task status is **not** applied: it ends the member's turn, which the ledger writes (`end_team_turn`). Not built: the push of what a member missed, the `hand_off` tool, live text, and a person's steer of a running member. The trailing `@member` line is the hand-off.

## The tools a member has

The thread-tools endpoint accepts a `main` token for the thread's addressed agent, and for the agent of a member still on the team. The second gets `checkpoint` and `read_thread` and no other tool; each keeps its own checks.

## Settling the thread

The floor goes back to the person when the team is idle: no turn runs, no fan-out waits and nothing waits for an answer. Then the thread's job ends as an agent's own completion does. It is `done`, or `failed` when the last turn failed, so the gate and the notification of a finished job apply. After a `stop`, an `expired` hand-off, a hand-off over the cap or a checkpoint's `continue`, the status carries a plain note of what happened. A write that fails leaves the thread as it was, and the person's next message starts the next job.

## teams.approvalExpiry

`teams.approvalExpiry`: seconds a hand-off waits for the person, 60 to 86400, default 1800. The chart value is `orchestrator.teams.approvalExpiry` (null: not written).
