# A2A extension: child sessions (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/child-sessions/v1`
- **Status:** ✅ built · **proposed (2026-11-18).** The feature is the owner's decision of 2026-11-14 (adam-rs
  [ADR 0045](https://github.com/vymalo/another-adam-rs/blob/main/docs/decisions/0045-a-subagent-can-run-in-the-background-as-a-session.md),
  decision 11, which puts this contract here); the shape of this page is proposed with
  [ADR 0072](../decisions/0072-child-sessions-are-nested-threads-followed-through-child-sessions-v1.md). **Built:** on the agent's side, adam-rs ADR 0045 slice 6 (adam-rs #173 and #174, merged); on the orchestrator's, the reading of the card (S1), its agent side, activation and the strict read of what an agent says (S2c), and the threads for sessions: a child thread for each session, the parent's three events and the rounds followed without sending anything (S2d), and the AG-UI projection of a session (S2e: [`agui.md`](agui.md#child-sessions-as-subagents)), and the scenario on mocks against a WireMock agent that serves the extension (S2f: `dev/child-sessions-e2e.sh`; a person's messages are S3 and the web S4). **Verified 2026-11-27 (S5):** the agent's half has now run against the orchestrator on the pinned adam (`sha-9f90f1e`) in `dev/agents-e2e.sh`: the chat's model starts a kept-open `planner`, the orchestrator opens the child thread and follows round 1, the person sends that thread a second round and closes it; a person's start, steer and stop are proven only on the mock (`dev/child-sessions-e2e.sh`) and the web's cards remain unverified. *Checked 2026-11-28:* that run is the one the author recorded on [#653](https://github.com/vymalo/another-agentic-system/pull/653) on 2026-11-27, run by hand; no green CI run of that section of the script was found, and a later hand run on the current pin `5883708` recorded on [#663](https://github.com/vymalo/another-agentic-system/pull/663) (2026-11-28, `dev/agents-e2e.sh` exit 0).
- **Amended (2026-11-19, the owner):** the person's half is S3 (sending, steering, stopping, closing and starting, with the refusals of
  section 7 as adam-rs `9aeb53a` returns them; the web is S4, built 2026-11-20: [`web/README.md`](../../web/README.md#subagents-child-sessions)). The refusals adam returns are the contract's: `UnsupportedOperation`
  past the agent's limit of working rounds (a person's new round included) and past its limit of rounds per session, and
  `start.description` is required. A person's round is reported to the parent as having happened and what it produced; the person's
  words stay in the child context.
- **Amended (2026-11-28):** a person's `start` takes a `config` (adam-rs #464, ADR 0054 decisions 1, 2 and 4), reported on the
  session's row, a round's own object and each event; additive to v1, and the orchestrator's reader ignores it, so nothing shows
  it to the person yet.
- **Amended (2026-11-28, ANR-224):** the card's `agents[].config` says which options each helper takes and their bounds
  ([section 1](#1-the-card)), so a client can draw a form; `start.config` takes the two tool lists as well as the numbers
  ([section 4](#4-a-person-starts-a-session)); a person edits a session with `edit` ([section 5](#5-talking-to-a-session)) and
  deletes one with `close.delete`, reported as `deleted` on the session object and its `closed` event
  ([section 6](#6-closing-a-session)). All additive: a card without `agents[].config` reads as before, and an agent older than a
  member ignores it. The agent's front takes `start.config` and `edit` today and not yet `close.delete` nor the card's
  `agents[].config` (adam-rs ADR 0054 slice 10); the orchestrator reads the card's `config` into its offer and shows it to
  nobody yet.
- **Decided in:** [ADR 0072](../decisions/0072-child-sessions-are-nested-threads-followed-through-child-sessions-v1.md); the
  optional-extension pattern is [ADR 0008](../decisions/0008-platform-integration-via-a2a-extension.md).
- **Defined by:** this system. **Served by:** agents that run their helpers as sessions (adam-rs agents with subagents). **Used
  by:** the orchestrator, for the person.

## Purpose

An agent starts a helper, keeps working while it runs, reads its report and sends it more messages. The helper is a **session**:
a conversation of its own, held open between messages when it was started "keep open". Without this extension a client sees the
helper only as a step of the parent's task. With it, a client learns that the session exists, follows each of its rounds as an
ordinary A2A task, talks to it, stops a round, closes it, and starts one itself, so that the person can open the helper as a
thread of its own.

An agent whose card does not list the extension is unchanged, and so is a client that does not activate it.

## Words

| Word | Meaning |
|---|---|
| **parent context** | The A2A context of the conversation that owns the sessions (a thread's context, [ADR 0055](../decisions/0055-the-agent-assigns-the-a2a-context.md)). |
| **session** | A helper's conversation. Its id is opaque. It lives in the parent context, not in one of its tasks, so a later task of the parent context still has it. |
| **child context** | The A2A context of a session. The agent assigns it; a client never builds one and treats it as opaque. An agent may reserve a shape for it (adam-rs: `<parent context, escaped>/s/<session>`) and refuse a root message whose context has that shape. |
| **round** | One task of the child context: the helper working on one message. Round 1 is the start; a message to an idle session starts the next. |
| **keep open** | Chosen when the session starts. `false` (the default, "close when done"): the session closes when its round ends. `true`: it goes idle after each round. |

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: A2A extension
  accDescr: A sequence diagram, between Orchestrator (activates child-sessions/v1), Agent, parent task T1 (parent context C), Agent, round task R1 (child context K).
  autonumber
  participant O as Orchestrator (activates child-sessions/v1)
  participant P as Agent, parent task T1 (parent context C)
  participant R as Agent, round task R1 (child context K)

  O->>P: SendStreamingMessage {contextId C}, A2A-Extensions: child-sessions/v1
  P->>R: the parent's model starts a helper (keep open)
  P-->>O: status update of T1, metadata: opened {session S, contextId K, round 1 R1}
  O->>R: SubscribeToTask R1 (activated)
  R-->>O: R1 working, its steps and text, then completed
  P-->>O: status update of T1: reported {session S, round 1, report done}
  O->>R: SendStreamingMessage {contextId K} (the person, activated)
  R-->>O: task R2 of K, working: round 2, by the person
  O->>R: SendMessage {contextId K}, metadata {close: {cancel: false}}
  R-->>O: the session is closed (closed in the task's session object)
```

A session, as a client sees it:

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: A2A extension
  [*] --> Working: opened (the agent, or a person's start)
  Working --> Working: a steer into the open round (steer/v1)
  Working --> Idle: the round ended or was canceled, and keep open
  Working --> Closed: the round ended or was canceled, and not keep open
  Working --> Closed: a close with cancel
  Working --> Closed: the round ended after a close
  Working --> Working: the person answers a round that asked
  Idle --> Working: a message to the child context starts the next round
  Idle --> Closed: a close, or the agent's idle limit passed
  Closed --> [*]
```

## 1. The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/child-sessions/v1",
 "description": "Runs its helpers as sessions a client can open, talk to and close.",
 "required": false,
 "params": {
   "agents": [
     {"name": "planner", "description": "Breaks a request into steps.",
      "config": {
        "maxTurns": {"min": 1, "max": 50},
        "maxOutputTokens": {"min": 256, "max": 4096},
        "contextWindow": {"min": 28000},
        "timeLimit": {"min": 1, "max": 30},
        "tokenBudget": {"min": 1000, "max": 9007199254740991},
        "tools": ["read_output", "github__*"],
        "models": ["alias-a", "alias-b"]
      }},
     {"name": "researcher", "description": "Looks things up on the web."}
   ],
   "maxOpen": 16
 }}
```

| Member | Meaning |
|---|---|
| `agents` | The helpers a session can be started with, by name, each once, at least one. `name` is a string that is not blank; `description` a string, shown to the person (untrusted, as all card text). |
| `agents[].config` | Optional, per helper: the options that helper takes and the bounds of each, so a client can draw a form for `start.config` ([section 4](#4-a-person-starts-a-session)) and `edit` ([section 5](#5-talking-to-a-session)). Absent when the helper takes no option a client may ask for. |
| `maxOpen` | The most sessions that may be open (working or idle) in one parent context: a whole number from 1 to 256 (a whole double such as `16.0` counts, as SDKs hand numbers back as doubles). The bound is the most sessions a parent thread notes in its life (a closed session keeps its note), so an offer above it, `257` or more, is an offer the orchestrator cannot honour and counts as no offer: a card that lists it is a card that does not list the extension. |

**`agents[].config`.** Each member is one option, by the camelCase name `start.config` and `edit` use, and its bound in one
of two forms:

- a **range** of whole numbers, `{"min": 1, "max": 50}`. `min` and `max` are whole numbers from 0 to 2^53 (a whole double such
  as `50.0` counts, as SDKs hand numbers back as doubles), `max` is at least `min`, and `max` is absent when the helper sets no
  upper bound or the deployment does not know it. A range in **characters** (`instructions`) or **bytes** (`reportSchema`) says
  so in the option's own description; the form is the same.
- a **set of names**, `["read_output", "github__*"]`, for an option whose values are names (`tools`, `denyTools`, `models`,
  `skills`): 1 to 256 names, each 1 to 200 characters and not blank, in the folder's syntax where the option has one.

The options this page names are `maxTurns`, `maxToolCalls`, `maxOutputTokens`, `contextWindow`, `maxParallelToolCalls`,
`timeLimit` (**minutes**), `maxRounds`, `tokenBudget`, `tools`, `denyTools`, `instructions` (characters), `reportSchema`
(bytes), `models` and `skills`; at most 32 may be listed. A card lists what **that** helper takes — a remote helper's `config` lists
only `timeLimit` and `maxRounds` ([section 4](#4-a-person-starts-a-session)) — and a build whose front does not take an option
does not list it, so a client that sends only what the card lists is never refused. An option this page does not name is
ignored, and an empty object is the same as no `config`, so a newer agent may add one without breaking an older client.

A **malformed** `config` — a member that is neither form, a range whose `max` is below its `min` or whose numbers are not whole
or past 2^53, a range with a member other than `min` and `max`, a name that is blank or too long, an empty set, or more
options than the bound above — is **no config at all** for that helper: the helper is still offered and a client draws no form
from it (fail closed, ADR 0008), never a shorter one. A malformed `config` never removes the helper or the extension.

The orchestrator reads the card on **every send** (never cached, ADR 0008) and uses the extension only when the URI is listed
exactly **and** `params` is well formed as above; unknown members are ignored. A card that lists it with bad `params`, a `maxOpen` above 256 included, is a card
that does not list it.

The agent has two more limits it does not put on the card: the most rounds **working** at once in one parent context (adam-rs: 4 by
default, at most `maxOpen`) and the most rounds of one session (adam-rs: 20). A round that only closes a session counts toward
neither. A client learns them from the refusals (section 7), whose words say them.

## 2. Activation

A client activates the extension by naming the URI in the `A2A-Extensions` header and, on a message, in `message.extensions`:

- on a message to the **parent context**, so that the parent's task reports its sessions ([section 3](#3-what-the-parent-task-says))
  and so that the person may be asked by a kept-open helper (adam-rs ADR 0045 decision 9: only a client that shows the sessions
  can answer for one);
- on `GetTask`, `SubscribeToTask` and `ListTasks {contextId}` of a **parent task**, so that the tasks it returns carry the sessions
  object;
- on **every request about a child context**: a message to it, and `GetTask`, `ListTasks`, `SubscribeToTask` and `CancelTask` of
  one of its rounds.

**Without activation**, the agent emits none of section 3 and puts none of it on a parent task, a helper is an ordinary step of the parent ([`steps-v1.md`](steps-v1.md)),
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
client reads in the child context. A **deleted** session's `closed` event also carries `deleted: true` ([section 6](#6-closing-a-session)); every other event leaves it out. Events of one session come in the order above; events of different sessions interleave.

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
this object ([section 6](#6-closing-a-session)); the object says nothing of it at all. This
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
  ([section 1](#1-the-card) names them); the card lists one only where the front takes it.
  A value is admitted against the helper's limits, which its folder, the deployment and the root's own limits set: **an unknown
  member**, a value that is not an integer, a value **outside** its bounds (each is at least `1`; `maxOutputTokens` at least
  `256`; `contextWindow` at least `20 000` + the effective `maxOutputTokens` + `8 000`), a `config` that is not an object, and any
  member where the helper's limits are not known (a role that builds no agent, a control plane) are each refused with
  `InvalidParams`, and nothing starts. The message names the member (`start.config.<member>`), or `start.config` alone for the
  last case. A **remote** helper takes only `timeLimit` and `maxRounds`: any of the other eight is refused the same way. A start
  without a `config` is unchanged.
  **The card says which options that helper takes** ([section 1](#1-the-card)): a client sends a member only to a helper whose
  entry lists it, and draws its form from that entry's bounds. An agent older than adam-rs #464 ignores the member (an unknown
  member of `start` is ignored) and starts the session at its own limits, so a client that sends nothing the card does not list
  is never surprised; the card's signal is what closed [question 93](../open-questions.md#closed).
- The message's text is round 1's prompt. **It is not a turn of the parent**: the parent's model does not read it, and no parent task
  starts.
- The answer is **round 1's task**, in the new child context (its `contextId` is the session's; the client adopts it, as
  [ADR 0055](../decisions/0055-the-agent-assigns-the-a2a-context.md) has a thread adopt its context). If a parent task is running, it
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
| `working` | delivered into the open round, read at its next step (adam-rs ADR 0045 decision 1, as a message to a busy root context is); the answer is that round's task | a steer, under [`steer/v1`](steer-v1.md): when the card lists it and the request activates it; refused otherwise |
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

A round the person starts runs under the access tier their message names ([`access-tier-v1.md`](access-tier-v1.md)), capped by
the helper's own rules; a round the parent's model starts runs under the parent's.

## 6. Closing a session

A message to the child context, activated, whose `metadata` holds under the URI a `close` (its parts are not read; a client sends
one text part, such as "close"):

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {"close": {"cancel": false, "delete": false}}}
```

- An idle session closes at once, by a task of its own in the child context (it calls no model and is reported only as `closed`).
  A working one closes when its round ends; with `"cancel": true` its round is canceled first.
- **`delete: true`** deletes the session instead of only closing it (adam-rs ADR 0054 decision 10): it implies `cancel: true`,
  so a working round is canceled first, and the session is then **gone** — never in a sessions object and never listed, its
  place under `maxOpen` freed, every later message and every tool call refused as for a session that never existed, and a
  request about its context or one of its rounds `TaskNotFoundError`. A deleted session is never reopened (no closed session
  is). Its runs stay in the agent's store until retention purges them.
- The answer is a task of the child context whose session says `closed` (it was idle) or the working round with `closing: true`.
  The parent task, if one runs, reports `closed` when it closes, with `deleted: true` on that event and on the closing round's
  session object when the session was deleted.
- A closed session is closed for the parent's model too: its next `subagent_send` is an error result.
- A `close` that names a `taskId`, or that is sent to a parent context, is `InvalidParams`. A client sends `delete` only to an
  agent known to honour it: an older agent ignores the unknown member and closes the session, which its sessions object still
  lists as `closed`.
- **The orchestrator keeps the child thread** of a deleted session, with its log (ADR 0039 keeps history unrewritten): the
  thread stays readable under its parent and takes no message, as a closed session's does.

**Also:** a `start` without a `contextId` starts a new parent context; unknown members of `start` and of `close` are ignored
(`start.config`'s are not: [section 4](#4-a-person-starts-a-session)); the
card's commands are not expanded in a child context (they are the parent agent's); `ListTasks {contextId}` of an unknown child
context, or another caller's, is an empty page, as for an unknown context.

## 7. Refusals

A refusal is an A2A error response; nothing is started or written.

| Situation | Error |
|---|---|
| A child context or round, not activated | `InvalidParams` |
| A `start` naming an unknown agent, a description over 80 characters (or missing), a malformed `start` or `close` | `InvalidParams` |
| A child context of another caller, or one that does not exist | `InvalidParams` for a message, `TaskNotFoundError` for a task |
| `maxOpen` sessions open | `UnsupportedOperationError` |
| A `start`, or a message to an idle session, while the agent's limit of rounds working in the parent context is reached (adam-rs: "4 rounds are already working in this context; wait for one to finish") | `UnsupportedOperationError` |
| A message to an idle session that has had the agent's most rounds (adam-rs: "session S has had 20 rounds, the most it may have") | `UnsupportedOperationError` |
| A `start` with no `description`, a blank one or one with a control character (adam-rs: "`start.description` is missing: it is a string") | `InvalidParams` |
| A `start.config` that is not an object, with an unknown member, a value that is not an integer, a value outside its bounds (each number at least `1`; `maxOutputTokens` at least `256`; `contextWindow` at least `20 000` + the effective `maxOutputTokens` + `8 000`; `tokenBudget` at least `1 000`; `tools` and `denyTools` at most 32 entries of at most 200 characters, none blank), an option other than `timeLimit` and `maxRounds` on a remote helper, or any member where the helper's limits are not known (a role that builds no agent) — the message names `start.config.<member>`, or `start.config` alone for the last case | `InvalidParams` |
| An `edit` that is not an object of `config`, names no member, names an unknown option or another member, or whose values are outside the helper's bounds ([section 5](#5-talking-to-a-session)) | `InvalidParams` |
| A `close` whose `cancel` or `delete` is not a boolean | `InvalidParams` |
| A message to a closed session (or one idle past the agent's limit) | `UnsupportedOperationError`, as for a terminal task |
| A request about a deleted session's context or one of its rounds, or a message to it | `TaskNotFoundError`: the context is known and gone, which is not an unknown context (`InvalidParams` for a message) |
| A message naming a round that is over | `UnsupportedOperationError`, as for a terminal task |

The `message` of a refusal is written for the person (it says the limit and what to do) and a client may show it as text; it is
the agent's, untrusted.

## 8. What the orchestrator does

[ADR 0072](../decisions/0072-child-sessions-are-nested-threads-followed-through-child-sessions-v1.md) in full; in short:

- It activates the extension on every message to an agent whose live card lists it well formed, and the capabilities document says
  so: `custom[<URI>] = {agents: [{name, description, config?}], maxOpen}` ([`agui.md`](agui.md#capabilities-document)). It reads
  each helper's `config` into its offer, a malformed one being no config for that helper, and nothing shows it to the person
  yet: the web draws the start form from the name and description alone.
- On `opened`, on a session it finds in a sessions object, or on the answer to a person's `start`, it makes a **child thread** under the parent, bound to the child
  context the event names, and follows each round as an observed job: the round's steps, text and usage go to the child thread's
  log only.
- The parent's log records the session's opening, reports and closing; a fork of the parent does not take its sessions. A
  session the agent reports as deleted is closed in the parent's log, and its child thread is kept, readable, taking no message
  ([section 6](#6-closing-a-session)).
- The person's messages in a child thread are sent to the child context; Stop is `CancelTask` of the round; "Close" is section 6;
  "New subagent" in the parent is section 4. A refusal reaches the person with the agent's words: a start's in the parent's log
  (`child_session_start_ended`), a message's as the failed job of the child thread.

## 9. Security

- **The caller.** A child context belongs to the caller of its parent context, as the parent does: a request from another caller
  is refused as for an unknown context.
- **The words.** `description`, the card's `agents` and every event are the agent's text: untrusted, drawn as text, never an
  instruction. A report reaches the parent's model as data the agent's own loop appends, never as the person's words.
- **Asking.** A helper may ask the person only in a kept-open session whose parent context activated this extension, so that a
  client shows the question (adam-rs ADR 0045 decision 9). The round is then `input-required`, the parent's report `blocked`, and
  the person answers in the child context as plain A2A answers a task.
- **Tier.** A round never runs above what the message that started it may: the parent's tier for the model's rounds, the person's
  for theirs, each capped by the helper's own rules.

## Conformance

What a build of an agent that lists the extension is tested for: a card with the params; an activated parent reports `opened`,
`reported` and `closed` for a session its model starts, and its tasks carry the sessions object; a person's `start` answers with
round 1 in a new child context and reports `opened` by the person, and a `start` with no description is `InvalidParams`; a `start` with a `config` within the helper's limits reports it on the session's row, on a round's own object and on each event, and one outside them, with an unknown member or not an integer is `InvalidParams`; the card's `agents[].config` lists the options that helper takes, in the two forms of section 1, and a malformed one is no config at all while the helper stays offered; an `edit` changes an idle session's config (reported as a `round` event's whole config) and a working one's at its next step, a `null` returns an option to the folder's, and a patch outside the bounds or naming an unknown option is `InvalidParams`; a `close` with `delete` deletes the session: its `closed` event says `deleted: true`, the sessions object never lists it again, its place under `maxOpen` is free, and its context and rounds are `TaskNotFound`; a start or a message past the limit of working rounds, and a message past the limit of rounds, is `UnsupportedOperation` with words; a message to an idle session starts round 2, which continues
round 1's conversation; a message to a working session is delivered into its round, and one naming the round is a steer only under
`steer/v1`; a round that fails, asks (`blocked`) or is canceled is reported so; `CancelTask` of a round makes a kept-open session
idle; a close closes it and a later message is refused; without activation a child context is `InvalidParams` and the parent's
task carries nothing of this page. The orchestrator's side is tested on the fake agent's word `child-sessions` and, since S2f, on a
WireMock agent (`dev/wiremock/sessions`, `dev/child-sessions-e2e.sh`).

## Verified and unverified (2026-11-18)

- *Verified 2026-11-18* by reading adam-rs at `351072b`: a session is a chain of child runs whose conversation is the parent's, escaped,
  with `/s/<session>` appended (`crates/adam-runtime/src/session.rs`; `Runtime::start_child_continuing` in `runtime.rs`), the session id is round 1's run
  id, `SessionState` is `Working`, `Idle` or `Closed` (`session.rs`), and the five session tools exist (`crates/adam-llm-agent/src/sessions.rs`);
  the A2A front encodes a context as `<subject>:<contextId>` (`crates/adam-a2a-runtime/src/convert.rs`, `encode_conversation`).
- *Verified* (as [`steer-v1.md`](steer-v1.md) and [`usage-v1.md`](usage-v1.md) say): `TaskStatusUpdateEvent` and `Task` each carry
  an optional `metadata` map, and extensions are activated by the `A2A-Extensions` header and `message.extensions`.
- *Verified 2026-11-27 (S5):* an agent's half under this page against the real agent, in `dev/agents-e2e.sh` on the pinned adam (`sha-9f90f1e`) against the orchestrator: the chat's model starts its `planner` as a kept-open session (`subagent_start`, `keep_open: true`), the round's report comes back into the chat's own turn, the session is one child thread of the parent (not one per round), the person sends that thread a second round and closes it, the parent's log holds `child_session_opened`, both reports and `child_session_closed` once, and the AG-UI stream has the parent's `vymalo.session` card and the child's `session-self` card closed. Of the person's half, send and close ran there; start, steer and stop are proven only on the WireMock agent (`dev/child-sessions-e2e.sh`). The web's cards remain unverified. *Checked 2026-11-28:* the record of this run is [#653](https://github.com/vymalo/another-agentic-system/pull/653) (its description and the author's gate comment, 2026-11-27, run by hand); no green CI run of that section was found; and a later hand run on the current pin `5883708` recorded on [#663](https://github.com/vymalo/another-agentic-system/pull/663) (2026-11-28, `dev/agents-e2e.sh` exit 0).
- *Verified 2026-11-18* by reading adam-rs after its child-sessions slice merged (adam-rs #173): adam writes `round.state` with the protobuf JSON names (`TASK_STATE_COMPLETED`, and `null` when it cannot read the state), not the plain words (`crates/adam-a2a-runtime/src/child_sessions.rs`, `a2a_state_word`; `crates/adam-a2a/src/push/cursor.rs`). The examples above use that spelling; the orchestrator's reader accepts both.
- *Built (S2c):* the orchestrator's agent side: activation on a send, a resubscribe, a `GetTask` and a `CancelTask` only for a card that offers the extension well formed, a strict bounded read of the sessions object, the events and a round's own object, and a poll of the parent task every 5 seconds while it runs (the events are a latency optimisation, so until an agent sends them, a poll is how a session is learned). Proven against the fake agent only; a real agent is unverified (*as of S2c; see S5 above for what has run since*).
- *Built (S2c, fix round):* the orchestrator activates the extension on a steer too (every request about a child context), on `ListTasks`, `GetTask`, `CancelTask`, a send and a resubscribe, each only for a card read for that very call that lists it well formed; what an agent says of sessions to a call that did not activate it is dropped, and a stream whose agent sends events is not polled (the read before its ending status still runs). A `reported` event's `report` word (`done`, `failed`, `canceled`, `blocked`) is read when `round.state` is `null`.
- *Built (S2c, fix round):* the orchestrator refuses a whole `sessions` object or event that breaks a bound: a session id, context id or helper name that is blank or holds a control or format character, a context id that two sessions share or that is the parent's own, a round whose `parentContextId` is its own context, or a description is cleaned instead (each such character becomes a space) and cut to 256 characters.
- *Read 2026-11-28 (ANR-224)* by reading adam-rs at `2a6300b`: the A2A front takes `start.config` and `edit` (adam-rs #464 and
  #546; `parse_config`, `parse_edit`, `CONFIG_OPTIONS` — the ten members of section 4, `tokenBudget`, `tools` and `denyTools`
  included), the runtime holds `SessionHeader.deleted` and `edits`, and **the front does not yet take `close.delete` nor list
  `agents[].config` on the card** (ADR 0054 slice 10, which depends on this amendment). So the two members are decided and
  written here, and no agent is verified to serve them: a client sends `delete` only to an agent known to honour it, as
  [section 6](#6-closing-a-session) says. The orchestrator's card reader takes `agents[].config` from this change on; a malformed
  one is no config, and nothing shows it to the person yet.
- *Verified 2026-11-28* by reading adam-rs at `05bc4475` (adam-rs #464, `crates/adam-a2a-runtime/src/child_sessions.rs`:
  `parse_config`, `config_value`, `CONFIG_OPTIONS`, `REMOTE_REFUSED`; `crates/adam-runtime/src/session.rs`: `SessionConfig`,
  `SessionBounds::admit`; `crates/adam-a2a-runtime/src/session_events.rs`): `start.config` is the seven camelCase members above,
  `null` and an empty object are "none", an unknown member is refused with the list of options, a non-number with "a whole number",
  a remote helper refuses every option but `timeLimit` and `maxRounds`, a helper whose bounds are not known refuses any `config`,
  and the admitted object is reported as `config` (camelCase, only the members set, absent when none) on the session's row and on
  each event and on a round's own object (`round_object`). `timeLimit` is **minutes** (`session.rs`, `time_limit: Option<u32>`),
  not a duration string; a double such as `20.0` is refused (`parse_config` reads `Value::Number` as `u64`). The orchestrator's reader
  ignores it: it reads the members it knows (`crates/a2a-mapping/src/child_sessions.rs`, `read`), so a session that carries a
  `config` is read as before, and nothing shows it to the person yet.
- *Verified 2026-11-19* by reading adam-rs at `9aeb53a` (`crates/adam-a2a-runtime/src/child_sessions.rs`: `parse_start`, `start_session`, `message_to_session`, `working_words`; `docs/reference/a2a-server.md` "Child sessions"): the three refusals and their words as above; a round that only closes a session is not counted; a person's start and round ids derive from `messageId`, so a resend finds the same session or round. adam-rs #181 (`60579fd`): a person's round is reported to the parent's model without the person's text.
