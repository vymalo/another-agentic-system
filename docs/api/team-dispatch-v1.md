# Running a team's turns (v1)

- **Status:** contract written 2026-12-14 for [ADR 0074](../architecture/09-architecture-decisions.md), slice T3d (the dispatcher). It describes what the orchestrator does. *Verified 2026-12-14*: the in-memory tests of `orch-core`, `orch-app` and `orch-surface-thread-tools` on scripted agents. *Unverified*: the Postgres store behind it in a deployed stack, and real agents.
- **What it covers:** how a thread becomes a team and which rows run a member's turn. It also covers what a member is told, how a turn ends, how the thread settles (`idle`, `done` or `failed`) and `teams.approvalExpiry`.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

## Forming a team

A run that creates a thread MAY carry `forwardedProps["vymalo.team"]`: the id of one of the caller's own presets. The value is read on every run: one that is not a preset id is a 400. On a run that continues a thread it is ignored with a warning, because a team is formed once.

The thread is addressed to the preset's lead, whatever agent the request named. The `team_formed` event is written in the commit of the first message, so no turn of the thread can run before the team exists. It is a copy of the preset: the lead, the members and, always, `maxHandoffs`, `handoffApproval` and (when set) `checkpoints`. A preset that is not the caller's is a 404. A member's agent the caller may not use is a 422 `member_agent_refused`.

## Which rows run a turn

- **A person's message** to a team thread is the **lead's** turn, on a thread that is `idle`, `done` or any other state. The delegation row is taken by the team path, which writes `turn_started` for the lead.
- **A routed turn** is an approved hand-off, `auto`, `after` or the fan-in. It is an outbox row `team_turn{member}`, written in the commit of the `turn_started` or `fan_in` that routed it. It is on the unordered `ask` lane, so the members of a fan-out run at the same time. It names the member only: what the member is told is read from the log when it runs. A row whose turn the log no longer lists is skipped.

## A member's turn

One A2A task to the member's agent, in a context of the member's own. The binding adopts the context the agent assigns, once. A context another member holds fails the turn. A claim that follows a crash finds the task by the message id before it sends again.

The member is told who the team is and how it hands work on. It is also told what was said to it, labelled `person`, `@member` or `team`, with every line after the first indented. It is told this is data. A member runs at the thread's tier and is sent none: a hand-off never raises it.

What the member says (messages, steps, usage, artifacts) is written as the agent's own words. Its task status is **not** applied: it ends the member's turn, which the ledger writes (`end_team_turn`). Not built: the push of what a member missed, the `hand_off` tool, live text, and a person's steer of a running member. The trailing `@member` line is the hand-off.

## The tools a member has

The thread-tools endpoint accepts a `main` token for the thread's addressed agent, and for the agent of a member still on the team. The second gets `checkpoint` and `read_thread` and no other tool; each keeps its own checks.

## Settling the thread

The floor goes back to the person when the team is idle: no turn runs, no fan-out waits and nothing waits for an answer. Then the thread's job ends, and how it ends depends on why:

- **`idle`** after a `stop`, an `expired` hand-off, a hand-off over the cap or a checkpoint's `continue`. The job is over and the work is not finished. The thread waits for the person, and the status carries a plain note of what happened. Owner decision of 2026-12-15 (question Q117.1). The person gets one push for it (below). When the job pushed work and the gate is active, the thread does not rest as `idle`. The gate runs as it does for an agent's completion: `verifying`, then `idle` when it passes, `queued` for a rework, `failed` or `blocked`. Owner decisions of 2026-12-16 (Q172) and 2026-12-18 (Q186: back to `idle`, not `done`). An agent's own completion after a rework still ends as `done`.
- **`done`** when the last turn ended and nothing is routed, proposed or paused. It ends as an agent's own completion does, so the gate and the notification of a finished job apply.
- **`failed`** when the last turn failed and nothing else runs.

`idle` is not a finished state. `isTerminal` is true for it, so no tool call, ask or upload is taken for the job. A client MUST NOT show it as finished: the web says "Idle". A message from the person starts the next job, as it does on a `done` thread, and is the lead's turn. Each of the four `idle` causes sends one push, kind `idle` ([notifications](notifications-v1/kinds.md)), unless the person is present on the thread. Their next message withdraws it.

The write that settles the thread is its own commit, after the decision. When it fails, the thread stays as it was (`blocked` after a decision, `working` after a turn). The orchestrator logs the failure, and the person's next message starts the next job.

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a team thread and its idle state
  accDescr: A state diagram with 7 states: Queued, Working, Blocked, Idle, Verifying, Done, Failed. A stop, an expiry, a cap or a continue leaves Blocked for Idle, or for Verifying when pushed work meets an active gate. A message of the person leaves Idle for Queued.
  [*] --> Queued: the first message forms the team
  Queued --> Working: the lead's turn starts
  Working --> Blocked: a hand-off or a checkpoint waits for the person
  Blocked --> Working: approve, edit, redirect, auto or after: the member's turn starts
  Blocked --> Idle: stop, expired, over the cap, or continue
  Working --> Done: the last turn ended, nothing routed or waiting
  Working --> Failed: the last turn failed, nothing else runs
  Working --> Idle: a turn ended over the cap
  Blocked --> Verifying: stop, expiry, cap or continue with pushed work under a gate
  Blocked --> Blocked: settling write failed: the thread stays as it was
  Idle --> Queued: a message of the person: the next job
  Done --> Queued: a message of the person: the next job
  Failed --> Queued: a message of the person: the next job
```

```mermaid
sequenceDiagram
  accTitle: Settling a team thread as idle after a stop
  accDescr: The person stops a hand-off, the orchestrator writes the decision and then settles the thread as idle and the person is pushed. A stale answer is refused with 409, and a failed settling write leaves the thread blocked.
  participant P as Person
  participant O as Orchestrator
  participant L as Event log
  P->>O: POST handoffs/{n} stop
  alt the hand-off no longer waits
    O-->>P: 409 no_pending_handoff, nothing written
  else it waits
    O->>L: handoff_decided stop
    O-->>P: 200 decision
    O->>O: the ledger says the team is idle
    alt the settling write succeeds
      O->>L: agent_status with the note, thread_state idle (verifying first when pushed work meets a gate)
      O-->>P: one idle push, unless the person is present
    else the settling write fails
      O->>O: logged, the thread stays blocked
    end
  end
  P->>O: a message later
  O->>L: user_message, job_started, thread_state queued
```

## teams.approvalExpiry

`teams.approvalExpiry`: seconds a hand-off waits for the person, 60 to 86400, default 1800. The chart value is `orchestrator.teams.approvalExpiry` (null: not written).
