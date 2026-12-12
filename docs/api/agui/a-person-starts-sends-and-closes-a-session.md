# AG-UI binding: A person starts, sends and closes a session

This page is part of [AG-UI binding](../agui.md).

## A person starts, sends and closes a session

**Built** (2026-11-20, [ADR 0072](../../architecture/09-architecture-decisions.md), slice S3e;
the contract was S3a). A person starts a helper from the parent (`startChildSession`), talks to it in the child thread
(`runAgent` on the child, `cancelThread`) and closes it (`closeChildSession`). Three cards carry it; the web draws them (S4, built 2026-11-20: [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#subagents-child-sessions)).

```mermaid
sequenceDiagram
  accTitle: Interaction: a person starts, sends and closes a session
  participant U as AG-UI consumer
  participant O as Orchestrator
  U->>O: POST /api/threads/{parent}/sessions
  O-->>U: ACTIVITY_SNAPSHOT vymalo.sessionStart session-start-<request> (starting)
  O-->>U: SUBAGENT_STARTED sub-session-<seq> (by person), ACTIVITY_SNAPSHOT vymalo.session session-<seq> (working)
  O-->>U: ACTIVITY_SNAPSHOT vymalo.sessionStart (opened, threadId) or (failed, reason)
  U->>O: POST /api/threads/{child}/session/close
  O-->>U: child stream: ACTIVITY_SNAPSHOT vymalo.session session-self (closing)
  O-->>U: child stream: ACTIVITY_SNAPSHOT vymalo.session session-self (closed)
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a person starts, sends and closes a session
  [*] --> starting: child_session_start_asked
  starting --> opened: child_session_start_ended opened
  starting --> failed: child_session_start_ended failed
  opened --> [*]
  failed --> [*]
```

- **`vymalo.sessionStart`** (the parent's stream, `messageId: session-start-<request>`, said again with `replace: true`):
  `{request, agent, description, keepOpen, state, threadId?, session?, reason?, at}`. `state` is `starting`, `opened` or `failed`;
  `threadId` and `session` come with `opened`, `reason` with `failed`. `agent` and `description` are the person's words, `reason` is
  the agent's and **untrusted**: drawn as text. It holds no prompt: that is the child thread's first message.
- **`vymalo.session`, in the parent**, as in [Child sessions as subagents](asked-agents-as-subagents.md#child-sessions-as-subagents), gains `by: "person"` when a
  person started the session (absent for the agent's own, so the frames of a log that never had a person's start do not move). A
  session a person started is a `SUBAGENT_STARTED` like any other.
- **`vymalo.session`, in the child** (`messageId: session-self`, `replace: true`, said again at each `child_session_close_asked` and
  `child_session_state`): `{session, agent, keepOpen, state, closing, closeAsked, at}`. A composer is hidden when `state` is
  `closed`, says "Closing..." while `closing`, and offers Stop & send only when `keepOpen`.
- **The person's messages in a child** (the start's prompt, later rounds, steers) are the ordinary text frames of the child's stream.
- **`PROJECTION_VERSION` stays 2.** No released log has these kinds and no frame of an existing event changes. `STATE_SNAPSHOT.thread` does not say that a thread is a child
  (`childOf`); the web reads `childOf` from `GET /api/threads/{id}`, as `chat.cstack` gives it.

## Token usage

**Built** (2026-10-09, [ADR 0056](../../architecture/09-architecture-decisions.md), the extension
[`usage-v1.md`](../usage-v1.md)). An agent that lists `usage/v1` reports the tokens of each model call and its task's totals; the
log keeps them as `model_usage` and `model_usage_total` and the consumer reads them as two `CUSTOM` events and the run's
`usage`. Token counts are not the transcript: no message, no activity.

```mermaid
sequenceDiagram
  accTitle: Interaction: token usage
  participant A as Agent (usage/v1)
  participant O as Orchestrator
  participant U as AG-UI consumer
  A-->>O: working, call report c1 (no message)
  O-->>U: CUSTOM vymalo.usage (subagentRunId sub-2, by agent)
  A-->>O: working, call report c2, stepId tool:c2 (a sub-agent step that is open)
  O-->>U: CUSTOM vymalo.usage (subagentRunId sub-step-4, by subagent Researcher)
  A-->>O: completed (no totals on the update)
  O->>A: GetTask (the totals are in the task's metadata)
  A-->>O: Task {metadata: totals}
  O-->>U: CUSTOM vymalo.usage_total, then SUBAGENT_FINISHED, STATE_SNAPSHOT, RUN_FINISHED usage [the totals]
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: token usage
  [*] --> Calls: model_usage (counted in the open run)
  Calls --> Calls: model_usage
  Calls --> Totals: model_usage_total (the task's record)
  Totals --> Calls: the task resumes (a question answered): more calls after the totals
  Calls --> Said: the run closes: RUN_FINISHED usage, what is known less what was said
  Totals --> Said: the run closes
  Said --> Calls: the next run of the task
  Said --> [*]
```

- **`vymalo.usage`.** One per `model_usage`. Its `value` is the event's data: `job`, `agent`, `task`, `call`, `path`, `provider?`,
  `model`, the counts in AG-UI's `TokenUsage` accounting, `contextWindow?`, `billingId?` and `responseId?`. It adds `by`, who spent the tokens,
  and `at`. `by` is `{kind: "ask", name: <the asked agent>}` for a path that holds an `ask-<n>`. It is
  `{kind: "subagent", name: <the step's label>}` for the nearest sub-agent step of the path the projection holds. Otherwise it is
  `{kind: "agent", name: <the agent>}`. The projection puts the event under the subagent the path names while that is open: a
  sub-agent step's `sub-step-<seq>` or an ask's `sub-ask-<n>`. Otherwise it goes under the agent's invocation, else the run. Labels and
  numbers only.
- **`vymalo.usage_total`.** One per `model_usage_total`, the same way: `value` is `{job, agent, task, path?, totals, sandbox?, by, at}`. A `model_usage_total` that names a `kind` (a small job of the orchestrator's own: a title, a description) is the person's usage in the ledger and gets no frame, and no run counts it.
  `sandbox` is the time the run's commands used in the environment they ran in ([`usage-v1.md`](../usage-v1/5-the-sandbox.md#5-the-sandbox)): present only when
  the agent sent a valid one, `{environment}` alone when nothing was measured (not a zero), and **never part of the run's `usage`**: AG-UI's
  `TokenUsage` has no member for it, so `RUN_FINISHED.usage` is the tokens alone. A client that does not know it loses nothing.
  An asked agent's totals are said under its `sub-ask-<n>`: **an ask's sub-run carries its own usage**, as AG-UI says of an agent
  invoked as a separate run.
- **The run's `usage`.** On `RUN_FINISHED` and `RUN_ERROR`: for each task of the thread's agent the run touched, its latest totals
  plus the calls after them (the sum of its calls while it has no totals), less what an earlier run of the task said, summed per
  provider and model, sorted; absent when the run touched none. A run of its own says the task's totals; a run that resumes a task
  after a question, or one that goes on after a message sent while the agent worked, says only what it added. An asked agent's
  task is not in it.
- **No run of its own.** A report on a thread that waits or is finished (a late one) is folded and says nothing; an active
  thread's run is open already (a log that begins with usage opens it, as any event of an active thread does).
- **Which run says it.** The A2A adapter passes a task's totals on before the status that ends or pauses it (read with `GetTask`,
  or from a snapshot, before its status), so the log has `model_usage_total` before `completed` and the run that worked the task says
  them. A run of its own after the job (the orchestrator's title or description, a rename) spent nothing and has no `usage`: the
  thread's last `RUN_FINISHED` is not always the job's.
- **Replay equals live.** The fold is the projector's state, so a reconnect at any cursor folds the same events and the run ends
  with the same `usage`.

The golden [`usage`](../examples/agui/usage.agui.json) is this section as a stream; the reference client hands the two `CUSTOM`
events on and keeps the run's usage (`tools/agui-conformance/expected/usage.json`).

## Titles

A thread is created with the first words of its first message as its title, and a person can rename it at any
time, in any state of the thread, finished ones included (`PATCH /api/threads/{threadId}`, `patchThread` in the
[contract](../../../orchestrator/schema/chat.cstack)). The rename is one commit: the `thread_titled{title, source: "user"}` event and the
thread's new title, so a listing that says the title has the event in the log. AG-UI says it as a
`STATE_SNAPSHOT`, because the title is a member of `snapshot.thread`, and has no frame of its own:

- **A live viewer** reads the snapshot where the rename happened in the log: the screen's title changes, nothing
  else does. A run that holds only that snapshot (a rename of a thread that is not running) has no message, no
  activity and no subagent: a client with nothing to show for a run drops it after it has read its snapshot.
- **A viewer that connects later** reads the *current* title in every snapshot of the replay that comes before a
  rename and the title of each rename where it happened, so the replay may change the title more than once
  (`connect-title.agui.json`: the thread's title is `Fix the build` from the first snapshot, because that is what the
  thread has when the viewer connects) and always ends on the title the thread has. A client that keeps the last
  title it was told is right at the end of the replay.
- **A requester's response** carries the snapshot of a rename that happens during its run.

`source` is `user` for a rename and `model` for a title the orchestrator had a model write after the agent's first reply
([ADR 0005](../../architecture/09-architecture-decisions.md): at most twice per thread, never once a person has
renamed it, and never at all when no title model is configured); the log has no event for the first words of the first
message. The event is attributed to the person who renamed, or to the orchestrator for a model's title. A model's title
comes after the agent's reply, so a live viewer reads it as a `STATE_SNAPSHOT` in the run that is still open, or as a run of
its own that holds only that snapshot (the thread has finished by then), which the web drops. The sidebar's list (`GET /api/threads`) reads the thread's stored title, which
the rename has already changed when `patchThread` answers.

Goldens: `title.events.json` (a rename while the thread works, another after it was cancelled),
`agui/title.agui.json` (what a live viewer reads for it) and `agui/connect-title.agui.json` (what a viewer that
connects after a rename of a finished thread reads).

## Descriptions

*Built 2026-10-02 ([ADR 0035](../../architecture/09-architecture-decisions.md)).* A thread has no description until the orchestrator's own
model writes one when a job ends or pauses for the person, or a person writes one (`PATCH /api/threads/{threadId}` with
`description`, `patchThread` in the [contract](../../../orchestrator/schema/chat.cstack)); a person can also clear it with an empty one. Every change is one
commit: the `thread_described{description, source}` event and the thread's stored description, so a listing that says the
description has the event in the log. AG-UI says it exactly as it says a [title](#titles), because the description is a member of
`snapshot.thread` and has no frame of its own:

- **A live viewer** reads a `STATE_SNAPSHOT` with the new `thread.description` where the event is in the log, inside the run that is
  open, or in a producer-initiated run of its own that holds only that snapshot (the model's description comes after the job's end,
  so the thread has finished by then) and that a client with nothing else to show for it drops. A cleared description is a snapshot
  with **no** `thread.description`.
- **A viewer that connects later** reads the *current* description in every snapshot of the replay before the event that wrote it,
  and the event's own where it happened, as for the title: always ending on the description the thread has.
- **The transcript does not change.** No message, activity or subagent frame, and no resume point of its own beyond the snapshot's.
- **A fork** has its parent's description from the marker on (`thread_forked.description`, absent when the parent had none).

`source` is `model` for a description the orchestrator had a model write (attributed to the orchestrator; at most once per job,
and only when the conversation has grown by `recompute.minNewMessages` messages since the last one) and `user` for a person's
(attributed to the person), which is final: the model never writes it again. The web shows it (built 2026-10-02, PR S19: [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#a-threads-description)); `ui.showDescriptions`
(`GET /api/config`) can hide it there. Goldens: `description.events.json` (a model's description after the job's end, then a
person clearing it), `agui/description.agui.json` (what a live viewer reads for it) and `agui/connect-description.agui.json` (what a
viewer that connects after a person wrote one reads).
