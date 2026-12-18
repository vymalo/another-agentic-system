# A2A extension: child sessions (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/child-sessions/v1`
- **Status:** ✅ built · **proposed (2026-11-18).** The feature is the owner's decision of 2026-11-14 (adam-rs
  [ADR 0045](https://github.com/vymalo/another-adam-rs/blob/1b32453f42d2c7533e081e600c58c1461055b2d3/docs/decisions/0045-a-subagent-can-run-in-the-background-as-a-session.md),
  decision 11, which puts this contract here); the shape of this page is proposed with
  [ADR 0072](../architecture/09-architecture-decisions.md). **Built:** on the agent's side, adam-rs ADR 0045 slice 6 (adam-rs #173 and #174, merged); on the orchestrator's, the reading of the card (S1), its agent side, activation and the strict read of what an agent says (S2c), and the threads for sessions: a child thread for each session, the parent's three events and the rounds followed without sending anything (S2d), and the AG-UI projection of a session (S2e: [`agui.md`](agui/asked-agents-as-subagents/child-sessions-as-subagents.md#child-sessions-as-subagents)), and the scenario on mocks against a WireMock agent that serves the extension (S2f: `dev/child-sessions-e2e.sh`; a person's messages are S3 and the web S4). **Verified 2026-11-27 (S5):** the agent's half has now run against the orchestrator on the pinned adam (`sha-9f90f1e`) in `dev/agents-e2e.sh`: the chat's model starts a kept-open `planner`, the orchestrator opens the child thread and follows round 1, the person sends that thread a second round and closes it; a person's start, steer and stop are proven only on the mock (`dev/child-sessions-e2e.sh`) and the web's cards remain unverified. *Checked 2026-11-28:* that run is the one the author recorded on [#653](https://github.com/vymalo/another-agentic-system/pull/653) on 2026-11-27, run by hand; no green CI run of that section of the script was found, and a later hand run on the current pin `5883708` recorded on [#663](https://github.com/vymalo/another-agentic-system/pull/663) (2026-11-28, `dev/agents-e2e.sh` exit 0).
- **Amended (2026-11-19, the owner):** the person's half is S3 (sending, steering, stopping, closing and starting, with the refusals of
  section 7 as adam-rs `9aeb53a` returns them; the web is S4, built 2026-11-20: [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#subagents-child-sessions)). The refusals adam returns are the contract's: `UnsupportedOperation`
  past the agent's limit of working rounds (a person's new round included) and past its limit of rounds per session, and
  `start.description` is required. A person's round is reported to the parent as having happened and what it produced; the person's
  words stay in the child context.
- **Amended (2026-11-28):** a person's `start` takes a `config` (adam-rs #464, ADR 0054 decisions 1, 2 and 4), reported on the
  session's row, a round's own object and each event; additive to v1, and the orchestrator's reader ignores it, so nothing shows
  it to the person yet.
- **Amended (2026-11-28, ANR-224):** the card's `agents[].config` says which options each helper takes and their bounds
  ([section 1](#1-the-card)), so a client can draw a form; `start.config` takes the two tool lists as well as the numbers
  ([section 4](child-sessions-v1/2-activation.md#4-a-person-starts-a-session)); a person edits a session with `edit` ([section 5](child-sessions-v1/2-activation.md#5-talking-to-a-session)) and
  deletes one with `close.delete`, reported as `deleted` on the session object and its `closed` event
  ([section 6](child-sessions-v1/6-closing-a-session.md#6-closing-a-session)). All additive: a card without `agents[].config` reads as before, and an agent older than a
  member ignores it. The agent's front takes `start.config` and `edit` today and not yet `close.delete` nor the card's
  `agents[].config` (adam-rs ADR 0054 slice 10); the orchestrator reads the card's `config` into its offer and shows it to
  nobody yet.
- **Decided in:** [ADR 0072](../architecture/09-architecture-decisions.md); the
  optional-extension pattern is [ADR 0008](../architecture/09-architecture-decisions.md).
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
| **parent context** | The A2A context of the conversation that owns the sessions (a thread's context, [ADR 0055](../architecture/09-architecture-decisions.md)). |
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
| `agents[].config` | Optional, per helper: the options that helper takes and the bounds of each, so a client can draw a form for `start.config` ([section 4](child-sessions-v1/2-activation.md#4-a-person-starts-a-session)) and `edit` ([section 5](child-sessions-v1/2-activation.md#5-talking-to-a-session)). Absent when the helper takes no option a client may ask for. |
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
only `timeLimit` and `maxRounds` ([section 4](child-sessions-v1/2-activation.md#4-a-person-starts-a-session)) — and a build whose front does not take an option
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

## More of this page

These sections are on pages of their own:

- [2. Activation](child-sessions-v1/2-activation.md#2-activation)
- [3. What the parent task says](child-sessions-v1/2-activation.md#3-what-the-parent-task-says)
- [4. A person starts a session](child-sessions-v1/2-activation.md#4-a-person-starts-a-session)
- [5. Talking to a session](child-sessions-v1/2-activation.md#5-talking-to-a-session)
- [6. Closing a session](child-sessions-v1/6-closing-a-session.md#6-closing-a-session)
- [7. Refusals](child-sessions-v1/6-closing-a-session.md#7-refusals)
- [8. What the orchestrator does](child-sessions-v1/6-closing-a-session.md#8-what-the-orchestrator-does)
- [9. Security](child-sessions-v1/6-closing-a-session.md#9-security)
- [Conformance](child-sessions-v1/6-closing-a-session.md#conformance)
- [Verified and unverified (2026-11-18)](child-sessions-v1/verified-and-unverified-2026-11-18.md#verified-and-unverified-2026-11-18)
