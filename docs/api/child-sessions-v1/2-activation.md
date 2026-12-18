# A2A extension: child sessions (v1): 2. Activation

This page is part of [A2A extension: child sessions (v1)](../child-sessions-v1.md).

## 2. Activation

A client activates the extension by naming the URI in the `A2A-Extensions` header and, on a message, in `message.extensions`:

- on a message to the **parent context**, so that the parent's task reports its sessions ([section 3](#3-what-the-parent-task-says))
  and so that the person may be asked by a kept-open helper (adam-rs ADR 0045 decision 9: only a client that shows the sessions
  can answer for one);
- on `GetTask`, `SubscribeToTask` and `ListTasks {contextId}` of a **parent task**, so that the tasks it returns carry the sessions
  object;
- on **every request about a child context**: a message to it, and `GetTask`, `ListTasks`, `SubscribeToTask` and `CancelTask` of
  one of its rounds.

**Without activation**, the agent emits none of section 3 and puts none of it on a parent task, a helper is an ordinary step of the parent ([`steps-v1.md`](../steps-v1.md)),
and a request that names a child context or a round is refused with `InvalidParams` (`-32602`), before anything is written. Plain
`ListTasks` with no `contextId` lists root tasks only, activated or not.

## 3. What the parent task says

### Events

While a parent task runs, each change of one of its sessions is a `TaskStatusUpdateEvent` of that task whose `metadata` holds,
under the URI, one **event**:

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {
  "event": "opened",
  "session": "01936f1c-7a2e-7000-8000-00000000004b",
  "contextId": "ctx-k-01936f1c",
  "agent": "planner",
  "description": "Plan the migration",
  "keepOpen": true,
  "by": "agent",
  "config": {"maxTurns": 20, "timeLimit": 10},
  "round": {"number": 1, "taskId": "01936f1c-7a2e-7000-8000-00000000004b", "state": "TASK_STATE_WORKING"}
}}
```

| `event` | When | Also carries |
|---|---|---|
| `opened` | A session was started, by the parent's model or by a person ([section 4](#4-a-person-starts-a-session)). | `round` (round 1) |
| `round` | A round other than the first started (a message to an idle session, by the model or a person). | `round` |
| `reported` | A round ended. | `round` (its final state), `report`: `done`, `failed`, `canceled` or `blocked` (a round waiting for the person, `input-required`) |
| `closed` | The session closed: not kept open and its round ended, a close, or the agent's idle limit. | nothing more |

Every event carries `session`, `contextId`, `agent`, `description`, `keepOpen` and `by` (`agent` or `person`: who acted), and
`config` when the session runs with one — a person's start ([section 4](#4-a-person-starts-a-session)) or the agent's own
`subagent_start` — and it is the object the session runs with, its latest round's: a later round clamps it to the limits of that
time (adam-rs ADR 0054 decision 3), so a deployment that lowered one narrows it mid-session. A session the
orchestrator first learns from the sessions object (which carries no `by`) is noted without it, and a later event does not change the note.
`round.state` is the round task's A2A state, spelled as the A2A JSON spells it (`TASK_STATE_WORKING`, `TASK_STATE_COMPLETED`, `TASK_STATE_INPUT_REQUIRED`, ...), and `null` when the agent could not read it; the orchestrator also reads the plain word (`completed`). An event carries **no report text**: the text is the round's own task, which the
client reads in the child context. A **deleted** session's `closed` event also carries `deleted: true` ([section 6](6-closing-a-session.md#6-closing-a-session)); every other event leaves it out. Events of one session come in the order above; events of different sessions interleave.

An event is a latency optimisation: a client that missed one (a stream that broke) learns the same from the task's sessions object
below, which every `Task` the agent returns carries.

### The sessions object

Every `Task` of the parent context that the agent returns to an activated request (the answer to `SendMessage`, the first event of
a stream, `GetTask`, each task of `ListTasks {contextId}`; a stream's later events are status updates and carry the events above)
carries under the URI in `Task.metadata` the sessions of the **parent context**, open first, then the 16 most recently
closed (a fixed 16):

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {
  "sessions": [
    {"session": "01936f1c-…-04b", "contextId": "…", "agent": "planner", "description": "Plan the migration",
     "keepOpen": true, "state": "idle", "config": {"maxTurns": 20, "timeLimit": 10},
     "round": {"number": 2, "taskId": "…", "state": "TASK_STATE_COMPLETED"}}
  ]
}}
```

`state` is `working`, `idle` or `closed` (a round waiting for the person is `working`, its `round.state` `input-required`).
`config` is there when the session was started with one, and absent when none was asked for. A **deleted** session is never in
this object ([section 6](6-closing-a-session.md#6-closing-a-session)); the object says nothing of it at all. This
object, read again, is the truth; the events only say when to read it. A session also says its own state on each of its rounds
([section 5](#5-talking-to-a-session)), so a client that follows a round needs no parent task to learn that it ended or that the
session closed.

## 4. A person starts a session

A message to the **parent context**, with no `taskId`, activated, whose `metadata` holds under the URI a `start`:

```json
{"message": {
  "role": "user",
  "messageId": "msg-…-031",
  "contextId": "ctx-parent",
  "parts": [{"text": "List every place that writes the session header."}],
  "metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {
    "start": {"agent": "planner", "description": "Find the writers", "keepOpen": true,
              "config": {"maxTurns": 20, "maxOutputTokens": 4096, "timeLimit": 10}}
  }},
  "extensions": ["https://agents.vymalo.com/a2a/extensions/child-sessions/v1"]
}}
```

- `agent` is one of the card's `agents`. `description` is **required**: a string of 1 to 80 characters on one line, not blank, with no
  control character (it is trimmed). `keepOpen` defaults to `false`.
- `config` is **optional** (adam-rs ADR 0054 decisions 1, 2 and 4): an object of at most these ten members, in camelCase, each
  present only when it is set — `maxTurns` (the model turns of a round), `maxToolCalls` (its tool calls), `maxOutputTokens`
  (the cap of one model call), `contextWindow` (the tokens compaction starts from), `maxParallelToolCalls` (the tool calls of
  one turn that run at once), `timeLimit` (**minutes** one round may take), `maxRounds` (the rounds the session may have),
  `tokenBudget` (the tokens of the whole session, input and output: 1,000 to 2^53 − 1), `tools` (an allow-list of tool names in
  the folder's syntax: at most 32 entries of at most 200 characters, none blank) and `denyTools` (a deny-list in the same
  syntax, applied after `tools`). The numbers are JSON **integers**; `tools` and `denyTools` are lists of strings. `null` is
  the same as absent, and an object of no members is the same as no `config`. A whole double such as `20.0` is **refused**
  here, unlike `maxOpen`'s reader: send an integer. A later slice adds `instructions`, `reportSchema`, `models` and `skills`
  ([section 1](../child-sessions-v1.md#1-the-card) names them); the card lists one only where the front takes it.
  A value is admitted against the helper's limits, which its folder, the deployment and the root's own limits set: **an unknown
  member**, a value that is not an integer, a value **outside** its bounds (each is at least `1`; `maxOutputTokens` at least
  `256`; `contextWindow` at least `20 000` + the effective `maxOutputTokens` + `8 000`), a `config` that is not an object, and any
  member where the helper's limits are not known (a role that builds no agent, a control plane) are each refused with
  `InvalidParams`, and nothing starts. The message names the member (`start.config.<member>`), or `start.config` alone for the
  last case. A **remote** helper takes only `timeLimit` and `maxRounds`: any of the other eight is refused the same way. A start
  without a `config` is unchanged.
  **The card says which options that helper takes** ([section 1](../child-sessions-v1.md#1-the-card)): a client sends a member only to a helper whose
  entry lists it, and draws its form from that entry's bounds. An agent older than adam-rs #464 ignores the member (an unknown
  member of `start` is ignored) and starts the session at its own limits, so a client that sends nothing the card does not list
  is never surprised; the card's signal is what closed [question 93](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/open-questions.md#closed).
- The message's text is round 1's prompt. **It is not a turn of the parent**: the parent's model does not read it, and no parent task
  starts.
- The answer is **round 1's task**, in the new child context (its `contextId` is the session's; the client adopts it, as
  [ADR 0055](../../architecture/09-architecture-decisions.md) has a thread adopt its context). If a parent task is running, it
  also reports `opened` with `by: "person"`; if none runs, the round's own task is where the client follows the session (section 5).
  When the round ends, the parent agent learns its report, marked as the person's, at its
  next step, now or in its next task (adam-rs ADR 0045 decisions 3 and 7). **The report says only that the person's round happened
  and what it produced** (its final state and the helper's answer); the person's message is not in it and stays in the child
  context.
- Refused with an A2A error, nothing started: an unknown agent, a missing, blank or too long description, `maxOpen` sessions
  already open, the agent's limit of working rounds reached in the parent context, a `config` outside the helper's limits, or a
  `start` that is not an object of those members (section 7).

## 5. Talking to a session

A message to the **child context**, activated, is the person's words to the helper, as trusted as a message to the parent:

| The session is | A message with no `taskId` | A message naming the open round's `taskId` |
|---|---|---|
| `idle` | starts the next round; the answer is the new round's task. Refused (`UnsupportedOperation`) when the session has had the agent's most rounds, or when the agent's limit of working rounds in the parent context is reached | refused: that round is over |
| `working` | delivered into the open round, read at its next step (adam-rs ADR 0045 decision 1, as a message to a busy root context is); the answer is that round's task | a steer, under [`steer/v1`](../steer-v1.md): when the card lists it and the request activates it; refused otherwise |
| `working`, its round `input-required` (the helper asked) | answers the round, as plain A2A answers a task | answers the round |
| `closed`, or idle past the agent's limit | refused: a closed session is never reopened | refused |

A message delivered into a working round, a steer and a close are never refused by the limit of working rounds.

### Editing a session's config

A message to the **child context**, activated, whose `metadata` holds under the URI an `edit` (its parts are not read; a client
sends one text part, such as "edit"):

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {
  "edit": {"config": {"maxTurns": 30, "maxOutputTokens": null}}
}}
```

- `config` is a **patch**: a member set to `null` returns that option to the folder's own, a member left out is unchanged, and
  the patch names at least one member. Its options are the members of `start.config` ([section 4](#4-a-person-starts-a-session));
  an option the helper does not take, or one this page does not name, is refused.
- It is admitted against the helper's bounds **at the time of the edit** and may set an option back up to them, never past them
  (adam-rs ADR 0054 decision 11). An unknown member, a value that is not an integer, a value outside its bounds, a `config`
  that is not an object, an `edit` with another member, or a patch that names no member is `InvalidParams`, and nothing is
  written.
- A **working** session takes the edit at its round's next step: the options that take effect at the next model call apply from
  there, the others from the next round. An **idle** session's edit is a round that calls no model and counts toward the
  session's most rounds; it has no report (a read gives the last round that worked). A **closed** session is
  `UnsupportedOperationError`.
- The edit is reported as a `round` event whose session object carries the **whole** config from then on, not the patch, and the
  session object of its round's task carries the same. The parent's model edits through the agent's `subagent_edit`; the person
  through this member.
- An `edit` sent to a parent context, or one naming a `taskId`, is `InvalidParams`.

Every task of a child context carries under the URI in `Task.metadata` the session it belongs to:
`{session, parentContextId, agent, description, keepOpen, round, by, state, closing}`, `config` when the session runs with one,
and `deleted: true` when it was deleted. `round` is its number, `by` who started it, `state` the session's state now (`working`,
`idle` or `closed`, as in the sessions object) and `closing` whether a close waits for the round to end. An activated stream of a round also carries this object on the status update that ends the round and on the
one where `closing` turns true. A round is an
ordinary A2A task: it streams its steps, text and usage as the parent does, and `GetTask`, `SubscribeToTask` and `ListTasks
{contextId}` read it. **`CancelTask` of a working round** stops it: a kept-open session goes idle, another closes.

A round the person starts runs under the access tier their message names ([`access-tier-v1.md`](../access-tier-v1.md)), capped by
the helper's own rules; a round the parent's model starts runs under the parent's.
