---
sidebarTitle: "6 · Runtime view"
---

# Runtime view

## How a job flows

**Target design** (MVP steps 3–7). Steps 1–2 exist: see [As built](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/architecture.md#as-built).
The verify and rework part of it for one agent is [designed in more detail below](#verifying-the-rework-loop-and-attempts). The built system
delegates a whole thread to one agent; this is the multi-agent flow it grows into.

```mermaid
sequenceDiagram
  accTitle: Interaction: how a job flows
  accDescr: A sequence diagram, between You, Web chat surface (static export + assistant-ui), Orchestrator (Rust, stateless), Postgres (CNPG), Planner (any A2A agent), Workers (A2A agents, e.g. platform coder), Verifier (CI via webhook, or a verifier agent), Reviewers (A2A agents).
  actor U as You
  participant CP as Web chat surface (static export + assistant-ui)
  participant O as Orchestrator (Rust, stateless)
  participant DB as Postgres (CNPG)
  participant P as Planner (any A2A agent)
  participant W as Workers (A2A agents, e.g. platform coder)
  participant V as Verifier (CI via webhook, or a verifier agent)
  participant R as Reviewers (A2A agents)
  U->>CP: start job "…" (target agent, optional release)
  CP->>O: POST /rpc/procedure.runAgent, RunAgentInput (through the edge)
  O->>DB: thread + first event + outbox row, one txn
  DB-->>O: NOTIFY → dispatcher claims it
  O->>P: A2A task: plan
  P-->>O: subtasks + acceptance criteria
  par each subtask
    O->>W: A2A task (repo, branch, criteria)
    W-->>O: branch pushed
  end
  O->>V: run checks on branches
  V-->>O: fail + findings
  O->>W: rework with findings
  V-->>O: green
  O->>R: review diff
  R-->>O: approve / change requests
  O->>DB: every step appended to the event log
  DB-->>O: NOTIFY (every replica)
  O-->>CP: AG-UI frames on the connect stream → chat renders live
  O-->>U: PR + summary in chat
```

## Job lifecycle

**Target design.** The built states are the subset `queued`, `working`, `blocked`, `done`, `failed`
and `cancelled` ([Thread state](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/architecture.md#thread-state)); planning, verifying and reviewing arrive with MVP
steps 3–5.

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: job lifecycle
  accDescr: A state diagram with 10 states: Queued, Planning, Working, Verifying, Failed, Reviewing, AwaitingYou, Blocked, Done, Cancelled.
  [*] --> Queued
  Queued --> Planning
  Planning --> Working
  Working --> Verifying: branches pushed
  Verifying --> Working: checks fail, attempts < N
  Verifying --> Failed: attempt budget spent
  Verifying --> Reviewing: green
  Reviewing --> Working: change requests
  Reviewing --> AwaitingYou: approved → PR open
  Planning --> Blocked: needs your input
  Working --> Blocked: needs your input
  Blocked --> Planning: answered in chat
  AwaitingYou --> Done: you merge
  Queued --> Cancelled: cancel
  Planning --> Cancelled: cancel
  Working --> Cancelled: cancel
  Failed --> [*]
  Done --> [*]
  Cancelled --> [*]
```

The two backward edges (checks fail → rework, change requests → rework) carry
concrete findings and are bounded by budgets (attempts, wall clock, tokens).
Exhausting a budget ends in `Failed` with the findings in the chat — never a
silent "done". A finished job is not the end of the thread: the next message starts the next job
([Thread state](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/architecture.md#thread-state)).

### Verifying, the rework loop and attempts

**Partly built**, designed 2026-09-30:

- the core, the configuration and the AG-UI projection are built for the agent's own checks (MVP slices 2 and 3);
- the verifier agent is built (slice 10);
- CI is built (slices 6 and 9), and the web draws the gate (slices 4 and 8).


[ADR 0018](09-architecture-decisions.md) makes the `Verifying` edges above
concrete for the single-agent thread that exists today, and
[ADR 0016](09-architecture-decisions.md) holds the job ledger they need
(`threads.job`). It differs from the target diagram in three ways:

- there is no `Reworking` state: a rework is `Queued` or `Working` with `attempt > 1`;
- a timeout in `Verifying` goes to `Blocked`, not `Failed`, and spends no attempt;
- `Reviewing` is not part of it (step 5).

```mermaid
sequenceDiagram
  accTitle: Interaction: verifying, the rework loop and attempts
  accDescr: A sequence diagram, between Agent (A2A), Orchestrator (pure transition), Sources: CI webhook · agent checks · verifier agent, You (chat).
  participant A as Agent (A2A)
  participant O as Orchestrator (pure transition)
  participant X as Sources: CI webhook · agent checks · verifier agent
  participant Y as You (chat)
  A-->>O: branch and checks artifacts, then completed
  alt the gate requires nothing (the default)
    O-->>Y: Done, as today
  else the agent pushed nothing (and no earlier attempt did): an answer
    O-->>Y: Done, nothing was verified, no check_result
  else the gate requires sources
    O->>X: Watch CI on the pushed SHA, Schedule the CI deadline, ask the verifier
    O-->>Y: Verifying, attempt 1 of 3
    X-->>O: results
    alt every required source passed
      O-->>Y: Done
    else a source failed and attempts remain
      O->>A: Delegate with the findings (quoted as untrusted), attempt + 1
      O-->>Y: rework, then Verifying again
    else a source failed on the last attempt
      O-->>Y: Failed, with the findings
    end
  end
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: verifying, the rework loop and attempts
  accDescr: A state diagram with 8 states: Queued, Working, Done, Verifying, Failed, Blocked, Idle, Cancelled. A team with pushed work goes from Blocked to Verifying.
  [*] --> Queued
  Queued --> Working
  Working --> Done: completed, empty gate
  Working --> Done: completed, nothing pushed (an answer)
  Working --> Verifying: completed, gate requires sources
  Verifying --> Done: all required sources passed
  Verifying --> Queued: failed, attempt < max: rework, attempt + 1
  Verifying --> Failed: failed on the last attempt
  Verifying --> Blocked: CI or verifier timeout, verifier failure
  Verifying --> Queued: a user message (no attempt counted)
  Verifying --> Cancelled: cancel
  Blocked --> Queued: a user message
  Blocked --> Verifying: the same four causes, with pushed work under a gate
  Blocked --> Idle: a team is stopped, its hand-off expired or went over the cap, or its checkpoint was continued
  Idle --> Queued: a user message: the next job, attempt 1
  Done --> Queued: a user message: the next job, attempt 1
  Failed --> Queued: a user message: the next job, attempt 1
  Cancelled --> Queued: a user message: the next job, attempt 1
```

::: in-depth The gate verifies only pushed work

The gate verifies **only pushed work** ([ADR 0018](09-architecture-decisions.md),
2026-10-04, completed 2026-10-07 by [a status note](09-architecture-decisions.md)). An agent that finishes an attempt
with no `branch` artifact gave an answer: a question, a demo, a "hi", an investigation. The thread is then `Done` with
no rework and no `check_result`, whatever else it reported, in any job of the thread. A `branch` artifact the gate cannot use, and a rework of a commit that was pushed, still fail. A failing check that fails
on the base commit too (the agent marks it `preexisting`) does not fail the work.

:::

::: in-depth Sources, attempts and what the chat shows

A gate can require three sources, in any combination:

- CI on the pushed commit, by a signed webhook ([ADR 0017](09-architecture-decisions.md));
- the agent's own reported checks;
- a verifier agent.

The default gate is empty, which is today's behaviour. The attempts are 3 by default, raised no
higher than 10; a target or a thread may add sources, never remove one its target requires. The gate
applies to **each job** of a thread: attempts start again at 1 with a new job. Verifications are counted per thread
([ADR 0020](09-architecture-decisions.md)). The chat shows the pill **Checking the work…** while the gate runs.
Its checks, with the findings of a failed one, are steps in the **Activity** tab of the side panel. So are the CI
reports and each rework ("Checks failed — trying again (2/3)"). The header has no attempt counter.
[`api/agui.md`](../api/agui.md) carries the `vymalo.check`, `vymalo.rework` and `vymalo.ci` activities.

:::
