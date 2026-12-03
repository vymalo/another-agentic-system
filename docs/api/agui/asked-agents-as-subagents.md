# AG-UI binding: Asked agents as subagents

This page is part of [AG-UI binding](../agui.md).

## Asked agents as subagents

**Built** (2026-10-03, [ADR 0026](../../architecture/09-architecture-decisions.md), MVP slice 10, PR-21). The agent a
thread is addressed to may ask an agent the person mentioned to do part of the work, with the thread tool
[`ask_agent`](../thread-tools-v1/ask-agent.md#ask_agent). The consumer sees the asked agent as a **subagent** of the one that asked, named
after it, for as long as the ask runs, and a `vymalo.ask` activity that says what was asked and how it ended.

```mermaid
sequenceDiagram
  accTitle: Interaction: asked agents as subagents
  participant O as Orchestrator
  participant B as Asked agent (A2A)
  participant U as AG-UI consumer
  O-->>U: SUBAGENT_STARTED sub-2 plain (the thread's agent works)
  O-->>U: SUBAGENT_STARTED sub-ask-1 coder (parent sub-2), ACTIVITY_SNAPSHOT vymalo.ask ask-1 (running)
  O->>B: the question, in a context of its own, token ask:1
  B->>O: a relayed tool call: an agent_step with path ask-1
  O-->>U: ACTIVITY_SNAPSHOT vymalo.step (in sub-ask-1)
  B-->>O: completed, its words
  O-->>U: ACTIVITY_SNAPSHOT vymalo.ask ask-1 (completed, answer), SUBAGENT_FINISHED sub-ask-1 (result state completed)
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: asked agents as subagents
  [*] --> Running: ask_started (SUBAGENT_STARTED, vymalo.ask running)
  Running --> Answered: completed, input_required, auth_required (SUBAGENT_FINISHED, result state)
  Running --> Canceled: the person stopped the job, or the asking task ended (SUBAGENT_FINISHED, result state canceled)
  Running --> Failed: failed or rejected (SUBAGENT_ERROR ask_failed)
  Running --> TimedOut: the deadline passed (SUBAGENT_ERROR ask_timed_out)
  Running --> Suspended: the asker's invocation suspends (SUBAGENT_FINISHED, outcome suspended)
  Suspended --> Answered: the ask ends later, in a run of its own (the activity only)
  Answered --> [*]
  Canceled --> [*]
  Failed --> [*]
  TimedOut --> [*]
```

- **Id and name.** The subagent is `sub-ask-<n>` (the ask's number in the job, from 1, so every replica and every replay says
  the same) and its name is the asked agent's id; `metadata["vymalo.actor"]` of its start is an agent actor of that name. The
  activity is `ask-<n>`, the ask's step (`ask_started.stepId`), said again with `replace: true` when the ask ends.
- **Nesting.** `parentSubagentRunId` is the subagent that asked: the thread's agent's invocation; **the sub-agent step the
  call named** (`parentStepId`) while that step's subagent is open; for an ask an asked agent made, **its own `sub-ask-<m>`**.
  The activity is attributed to that subagent (it is a step of the one that asks), so a screen draws it where the call was.
  An asked agent's steps (what it does through the thread's tools, an `agent_step` with path `["ask-<n>"]`) carry
  `sub-ask-<n>` as their subagent.
- **What the activity says.** `{ask, agent, by, depth, text, stepId, parentStepId?, state, startedAt, at}`, and once the ask
  ended `answer?` (the asked agent's last words), `question?` (what it asks back), `artifacts?` and `error?`. `text` is what
  was **asked**; `state` is `running`, then the outcome (`completed`, `input_required`, `auth_required`, `failed`,
  `rejected`, `canceled`, `timed_out`). Every one of those texts is an agent's words and **untrusted**: the screen renders
  them as text.
- **Nesting stays whole.** The core ends an ask and then the asks it asked, so the projection ends what runs under an ask
  (`SUBAGENT_FINISHED` with `result: {status: "canceled"}`, deepest first) **before** the ask's own end, which the reference
  client requires; the child's own `ask_finished`, when the log gets to it, is its activity again with what the core said.
- **An ask the log does not end** when its asker's invocation ends (a copy cut mid-ask, a log the core did not close) is
  canceled with it: the activity says `canceled` ("the asking task ended") and the subagent ends, deepest first, before the
  invocation does, so no spinner stays. **An ask that outlives a suspended invocation** (the agent waits for the person
  while its ask runs) suspends with it (`SUBAGENT_FINISHED`, `suspended`) and says its end later, in a run of its own, as the
  activity alone.
- **A client that joins** while asks run gets their `SUBAGENT_STARTED` in the preamble, parents first, after the
  invocation's and the sub-agent steps', so what follows closes something it knows.
- **Not the worker.** The asked agent's own words, steps and artifacts never appear as the thread's: only its end does, in
  `ask_finished`. Its `branch` and `checks` never reach the gate. The activity is a card, not a message; the agent that
  asked says what it made of the answer in its own words.

The golden [`ask-agent`](../examples/agui/ask-agent.agui.json) is this section as a stream: `sub-ask-1` (`coder`) under the
agent's invocation `sub-2`, `sub-ask-2` (`researcher`, the ask `coder` made) under `sub-ask-1`, which **ends first**, both
`completed`, and `sub-ask-3` (`researcher` again) that ends in `SUBAGENT_ERROR ask_failed`. The reference client reads it in
CI and its `expected/ask-agent.json` records the subagent each one runs in.

## Child sessions as subagents

**Built** (2026-11-19, [ADR 0072](../../architecture/09-architecture-decisions.md), slice S2e;
no released agent serves it yet, see [`child-sessions-v1.md`](../child-sessions-v1.md)). A helper the agent runs as a **session** has a
thread of its own (the child) and, in the parent's stream, a **subagent** named after the helper and a `vymalo.session` card. The
child's log is the child thread's stream, which is read like any thread's.

```mermaid
sequenceDiagram
  accTitle: Interaction: child sessions as subagents
  participant A as Parent agent (A2A)
  participant O as Orchestrator
  participant U as AG-UI consumer
  A-->>O: a session is opened (child-sessions/v1)
  O-->>U: SUBAGENT_STARTED sub-session-3 helper (parent sub-2), ACTIVITY_SNAPSHOT vymalo.session session-3 (working)
  A-->>O: round 1 ended: blocked
  O-->>U: the card (working, blocked), SUBAGENT_FINISHED sub-session-3 (suspended)
  A-->>O: round 1 ended: done
  O-->>U: SUBAGENT_STARTED sub-session-3-5, the card (idle, done), SUBAGENT_FINISHED sub-session-3-5
  A-->>O: round 2 ended: failed
  O-->>U: SUBAGENT_STARTED sub-session-3-6, the card, SUBAGENT_ERROR sub-session-3-6 (session_failed)
  A-->>O: the session was closed
  O-->>U: ACTIVITY_SNAPSHOT vymalo.session session-3 (closed)
```

Two lifecycles, the card's and the subagent's. **The card** (`state`) is `working` while a round runs or waits for the person,
`idle` when a round ended and none runs, and `closed`; it never goes back from `closed`.

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: the child session card, from working to closed
  [*] --> working: child_session_opened with a round
  [*] --> idle: child_session_opened with none
  working --> idle: reported done, failed or canceled
  working --> working: reported blocked
  idle --> working: reported blocked
  working --> closed: child_session_closed
  idle --> closed: child_session_closed
  closed --> [*]
```

**The subagent** is open from a start to its end, and a session has one per report that follows an end.

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: the subagent, from open to its end and a later report
  [*] --> Open: child_session_opened (SUBAGENT_STARTED)
  Open --> Finished: reported done or canceled, or closed
  Open --> Failed: reported failed (SUBAGENT_ERROR session_failed)
  Open --> Suspended: reported blocked, or the invocation or the run ends (SUBAGENT_FINISHED, outcome suspended)
  Finished --> Open: a later report (SUBAGENT_STARTED, a new id)
  Failed --> Open: a later report
  Suspended --> Open: a later report
  Suspended --> Closed: child_session_closed (the card only)
  Finished --> Closed: child_session_closed (the card only)
  Failed --> Closed: child_session_closed (the card only)
  Closed --> [*]
```

- **Ids.** The first subagent is `sub-session-<seq>`, `seq` of the `child_session_opened`; each one started by a later report is
  `sub-session-<seq>-<seq of that report>`, whatever the round and whether or not the run is the same, so an id is never used
  twice in a run (the reference client refuses it). The card is `session-<seq>`, said again with `replace: true` at every event of
  the session. The subagent's `name` is the helper's and its `description` the words the session was started with.
- **Metadata of `SUBAGENT_STARTED`.** `vymalo.actor` and `vymalo.at` as every attributed event, `vymalo.childThread` the child
  thread's id (a UUID: what a screen opens, `GET /api/threads/{id}`) and `vymalo.session` the agent's own id of the session.
- **Nesting.** `parentSubagentRunId` is the agent's invocation **when one is open** at the event, and absent when none is: a
  session event never opens, reopens or names an invocation, so a thread that finished, failed or was cancelled gets no agent turn
  for a late report, and a rework's invocation keeps its own id. The card is not attributed to a subagent: it outlives the round.
- **What the card says.** `{session, threadId, agent, description, keepOpen, state, round?, report?, at}`; `round` is the newest
  round the log names and `report` how it ended (`done`, `failed`, `canceled`, `blocked`). `agent` and `description` are an
  agent's words and **untrusted**: the screen renders them as text.
- **Blocked is not the end.** A `blocked` round waits for the person: the card says `working` and `blocked`, and the subagent
  ends as **suspended**, which a screen draws as waiting. When the same round goes on and ends otherwise the core reports it again,
  and that report starts a subagent of its own.
- **Failed is an error.** `SUBAGENT_ERROR{code:"session_failed"}`; the card says which round.
- **A round that outlives its invocation.** A helper may go on after the agent's task ended. The subagents under the invocation end
  with it (`SUBAGENT_FINISHED`, outcome `suspended`, **not** canceled: the work goes on) and those that started with no invocation
  end when the run does; the card keeps saying what it said. The report arrives later, with the thread finished, as a run of its own
  (`run-<seq>`) that holds the subagent, the card and the end, and closes as the thread's state closes a run.
- **Said once.** A session the log opened already, a report that says what the last said, a report of an earlier round, and a
  close already said change nothing, and say nothing: no frame and so no resume point. A report or a close of a session the
  projection never saw opened (a log held from the middle) says nothing either.
- **A client that joins** while a round runs gets its `SUBAGENT_STARTED` in the preamble, after the invocation's, the steps' and the
  asks'.
- **A fork** copies the events and so the cards; at `thread_forked` the open run ends as a cancelled one (with the sessions'
  subagents suspended) and every card the fork copied that was not closed is said again as `closed` in the fork's own run, since a
  fork has no session of its own and no later report can come for it.
- **Not in the state.** `STATE_SNAPSHOT.thread` does not say that a thread is a child (`childOf`): that is slice S4: the web reads it from `GET /api/threads/{id}`, refetched when the thread's `lastSeq` moves.
- **`PROJECTION_VERSION` stays.** No released agent serves `child-sessions/v1`, so no log holds a session event, and no frame
  of an event that exists changes (a session event changes none of another event's: `tests/sessions.rs`).

The child's own stream is an ordinary one, with one difference: its `job_started` names the round it follows (`vymalo.job` with
`round: {number, by?}`, job 1 for the first round, which no message started). The goldens are hand-written logs, in
`docs/api/examples/` with the others (no real agent can produce a session yet), and part of every suite that runs on the goldens:
[`sessions`](../examples/agui/sessions.agui.json) (two sessions under a sub-agent step: a blocked round that ends done, a kept-open
session with rounds done and canceled, a close, a report after the agent finished and a late close),
[`sessions-failed`](../examples/agui/sessions-failed.agui.json) (a failed round, `session_failed`) and
[`sessions-child`](../examples/agui/sessions-child.agui.json) (the child's log, two rounds), and for a person's side
[`sessions-person`](../examples/agui/sessions-person.agui.json) (a start asked, opened by the person, reported, closed),
[`sessions-person-child`](../examples/agui/sessions-person-child.agui.json) (the prompt, a second round, a steer, a close asked, the state `closed`)
and [`sessions-start-failed`](../examples/agui/sessions-start-failed.agui.json) (a start the agent refused, in its words). The reference client reads them in CI.
