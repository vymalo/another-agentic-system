# A2A extension: steps (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/steps/v1`
- **Status:** ✅ built · **contract accepted (2026-10-01, on the owner's delegation); the orchestrator's side is built (MVP
  slice 5: the `agent_step` event and its coalescing, the AG-UI projection as nested subagents and `vymalo.step`
  activities, and the A2A adapter that reads the extension).** The web's step tree and the right-hand panel are the
  web's slice; the adam-rs side (an agent that reports its tool calls and its sub-agent's as steps) is that
  repository's slice; see [`mvp.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/mvp.md#the-new-build-order). The owner may revisit anything here.
  **Revised 2026-10-02 (additive, still v1): a step may carry `input` and `output`**
  ([section 3](steps-v1/3-the-report.md), [ADR 0030](../architecture/09-architecture-decisions.md)).
  An orchestrator that ignores them reads the step as before, and an agent that sends none still works.
- **Decided in:** [ADR 0025](../architecture/09-architecture-decisions.md) and its status note;
  the optional-extension pattern is [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** the orchestrator. **Used by:** agents that delegate or call tools (adam-coder and its OpenCode
  bridge first), and by the orchestrator itself for the steps it reports without the agent's help.

## Purpose

An agent's work has a shape: the thread's agent, a sub-agent it handed a task to (OpenCode, over ACP), and the tools and
commands they ran. In one real thread, 7 messages produced 336 status events, 197 of them one sub-agent's; the chat
drew them as one flat list ([ADR 0025](../architecture/09-architecture-decisions.md)).
This extension lets an agent say **which step** each progress report is about and **under which step it runs**, so the
orchestrator can keep a tree, keep the log small, and let the screen show a line per level that opens on demand.

An agent that does not list the extension is one level, as before: its status text is shown under it. The rest of this
page is for agents that do, and for the orchestrator and the screens that serve them.

Facts about A2A are marked *verified* (with a date and a source) or *unverified*; see
[Verified and unverified](steps-v1/checked-against.md).

## Who does what

| Part | Does |
|---|---|
| **Agent** | Lists the extension in its card. Reports a step as a `working` status update whose message carries the step in its metadata (a plain text label too, for anyone who ignores the extension). Sends the start of a step, an update now and then, and its end. |
| **Orchestrator** | Reads the card on every send and activates the extension only for an agent that lists it. Turns each valid report into an `agent_step` event with the **path** of the step (the chain of step ids it runs under), keeps the log bounded ([coalescing](steps-v1/4-what-the-orchestrator-logs.md)), and projects the tree to AG-UI. Reports steps of its own (a tool call it relays, an agent it asked) through the same event. |
| **Screen** | Draws the tree: one line per level, a spinner while it works, the failures always visible. |

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: A2A extension
  accDescr: A sequence diagram, between Orchestrator, Agent (card lists steps/v1), Sub-agent (OpenCode), Event log, Screen.
  autonumber
  participant O as Orchestrator
  participant A as Agent (card lists steps/v1)
  participant S as Sub-agent (OpenCode)
  participant L as Event log
  participant W as Screen

  O->>A: message (A2A-Extensions: steps/v1)
  A-->>O: working, message "OpenCode" + metadata {id tool:c2, kind subagent, state running}
  O->>L: agent_step start, path []
  O-->>W: SUBAGENT_STARTED OpenCode + vymalo.step activity
  A->>S: delegate
  S-->>A: command npm test
  A-->>O: working, message "npm test" + metadata {id acp:c2:1, parentId tool:c2, kind command, running}
  O->>L: agent_step start, path [tool:c2]
  O-->>W: vymalo.step activity, under the sub-agent
  S-->>A: 1 test failed
  A-->>O: working, metadata {id acp:c2:1, state failed, detail "1 failed"}
  O->>L: agent_step end (failed), path [tool:c2]
  A-->>O: working, metadata {id tool:c2, state completed}
  O->>L: agent_step end, path []
  O-->>W: SUBAGENT_FINISHED
  A-->>O: completed "Done."
```

A step is one of these, and a report moves it between them:

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: A2A extension
  [*] --> Running: first report (running or waiting): start
  Running --> Running: report: update, at most 4 are logged
  Running --> Waiting: report waiting: an update
  Waiting --> Running: report running: an update
  Running --> Ended: completed, failed or canceled: end
  Waiting --> Ended: completed, failed or canceled: end
  Ended --> Running: a report after the end starts it again (a retry)
  Running --> Closed: the task ends first: closed by the orchestrator, no event
  Waiting --> Closed: the task ends first: closed by the orchestrator, no event
  [*] --> Ended: first report already an end: one event
  Ended --> [*]
  Closed --> [*]
```

## 1. The card

The agent lists the extension in `capabilities.extensions`:

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/steps/v1",
 "description": "Reports its tool calls and its sub-agents' work as nested steps.",
 "required": false}
```

The orchestrator reads the card on **every send** (never cached) and fails closed: the extension is used when the URI
is listed exactly (no other version, no trailing slash, no other case). It carries no `params`.

## 2. Activation

The orchestrator names the URI in the `A2A-Extensions` header of the requests that make an agent report, and in
`message.extensions` of the message, **only when the live card lists it**. Those requests are `SendStreamingMessage`
and `SubscribeToTask` (a resubscribe after a dropped stream).

The response is read as **data** whether or not the request activated the extension, the way A2UI is
([ADR 0013](../architecture/09-architecture-decisions.md)): a status that carries a valid step is a step, so a stream, a
resubscribe and a poll map to the same events.

## More of this page

These sections are on pages of their own:

- [3. The report](steps-v1/3-the-report.md)
- [Icons](steps-v1/icons.md)
- [How reports behave](steps-v1/report-semantics.md)
- [Agent steps and orchestrator steps](steps-v1/agent-or-orchestrator.md)
- [Input and output](steps-v1/input-and-output.md)
- [The bounds and the redaction](steps-v1/io-bounds.md)
- [4. What the orchestrator logs](steps-v1/4-what-the-orchestrator-logs.md)
- [The ledger that bounds the log](steps-v1/step-ledger.md)
- [5. In AG-UI, and 6. Steps the orchestrator reports](steps-v1/5-in-ag-ui.md)
- [Checked against](steps-v1/checked-against.md)
