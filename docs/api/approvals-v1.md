---
sidebarTitle: "Approvals (v1)"
---

# A2A extension: approvals (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/approvals/v1`
- **Status:** ⚠️ partial · experimental, **proposed (2026-12-10)**, for the owner to accept. This slice builds the kinds
  only: the events, the update and the projection of the ask. Nothing writes them yet, and nothing answers.
- **Decided in:** [ADR 0135](../architecture/09-architecture-decisions.md) (proposed); the optional-extension pattern is
  [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** this system. **Served by:** agents that hold a tool call for the person's yes (adam-rs agents first).
  **Used by:** the orchestrator and the clients that draw the approval.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

## Purpose

A tool call can need the person's yes. An agent's hook asks before a write or a command, and the engine holds the call.
Today that reaches the person as a question in words: the status says `input_required`, and the person types `yes` or `no`
as the next message. A screen cannot draw the tool, what it wants and two buttons from that, and any text of any message
can decide the call.

With this extension the agent says which call it holds, in data. A client draws the tool, the question and the arguments,
with Allow and Refuse. The answer names the call by its id, and it is not a message.

An agent that does not list the extension keeps what it does: the question in words, the answer typed.

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: the approvals extension
  accDescr: The agent holds a tool call and says so as data beside its status. The orchestrator records the ask and the client draws it. The answer path comes in a later slice.
  autonumber
  participant C as Client
  participant O as Orchestrator
  participant A as Agent (lists approvals/v1)

  A-->>O: the call it holds, as data, then status input-required with the question
  O->>O: check the ask, record tool_approval_asked
  O-->>C: CUSTOM vymalo.approval, then the interrupt of the pause
  Note over C,O: The answer, tool_approval_answered, is not built yet
```

## 1. The card

An agent that holds calls for approval lists the extension in its card. It has no `params`.

```json
{
  "capabilities": {
    "extensions": [
      { "uri": "https://agents.vymalo.com/a2a/extensions/approvals/v1" }
    ]
  }
}
```

The orchestrator reads the live card for every message and caches nothing ([ADR 0008](../architecture/09-architecture-decisions.md)).

## 2. The ask

The ask comes beside the unchanged status `input_required`, whose text is the question. An old client sees only the status.

The orchestrator logs it as the event kind `tool_approval_asked`. Its data is:

```json
{
  "callId": "call-7f3a",
  "tool": "write_file",
  "question": "Write notes.md?",
  "arguments": { "path": "notes.md" },
  "argumentsCut": false
}
```

| Member | Bound | Meaning |
|---|---|---|
| `callId` | 1 to 128 characters, one line | The call the agent waits on. The answer names it. |
| `tool` | 1 to 128 characters, one line | The tool's name. |
| `question` | at most 4096 bytes | What the agent asks, in words. |
| `arguments` | an object, at most 16 KiB of JSON | What the call runs with. Absent when the agent sent none. |
| `argumentsCut` | boolean | The arguments were cut, so they are not what runs. |
| `run` | string, optional | The run the call belongs to, so a client that follows the run need not find it in the log. |

The orchestrator refuses a value over a bound as a whole. It then logs no ask, and the status stays the only ask.
It never cuts a value to fit, because a cut value would show the person something other than what runs.

`argumentsCut` is `true` when the engine cut the arguments. That means a string of 512 characters that ends in an
ellipsis, or no arguments for a call that has some. A client disables Allow, or says so, when it is `true`. The
orchestrator also sets it when it drops the arguments because it does not record step input and output
(`ORCH_STEPS_RECORD_IO=false`). The orchestrator cannot detect redaction by the engine's own `step_io`, so it does not flag it.

Every text of the ask is the agent's words. A client draws it as text and never as markup.

### Once

The key of the ask is `a2a:<run>:approval:<callId>`. A resubscribe that delivers the ask again logs nothing new.

## 3. The answer

The orchestrator logs the answer as the event kind `tool_approval_answered`:

```json
{
  "callId": "call-7f3a",
  "decision": { "type": "refuse", "reason": "not this file" },
  "by": "person"
}
```

| Member | Values |
|---|---|
| `decision` | `{"type": "allow"}`, or `{"type": "refuse"}` with an optional `reason` of at most 500 characters. |
| `by` | `"person"`, or `{"mode": "<name>"}` for the permission mode that answered for the person. |

The log never says a person pressed what a mode answered: the two spellings differ. A refusal needs no reason, and the run
goes on.

**This slice has no answer path.** No input, no route and no A2A message carry an answer yet, and nothing logs this kind.
The guards below bind the slice that adds it.

## 4. Guards of the answer

Each guard has a test in the slice that builds the answer.

1. **Who answers.** Only the person who may run the thread. Never a shared reader, another agent, a child session or a schedule.
2. **Once.** The thread records the call it waits on. The transition checks the answer against it, inside the commit's
   version check. A second press, a retry after a lost answer and two devices at once run the call at most once. The loser
   hears who answered and when (409).
3. **Text is not an approval.** While a call waits, the orchestrator refuses a message and a steer (409) for an agent that lists the
   extension. The words `yes` and `no` stay for agents and clients without it.
4. **A refusal needs no reason.**
5. **A helper's ask.** Not in this slice. Showing a helper's ask names which helper asks, and the parent cannot answer for it.
   This stays open.

## 5. What the orchestrator does today

| Part | State |
|---|---|
| `KnownExtension::Approvals` | Built. A card that lists the URI shows it in the agent's capabilities. |
| `AgentUpdate::ToolApprovalAsked` | Built. The core checks the bounds again and logs it. It moves no state. |
| `tool_approval_asked`, `tool_approval_answered` | Built in both stores. Nothing writes them yet. |
| AG-UI | The ask is one `CUSTOM` event named `vymalo.approval`, with the event's data and `at`. The answer has no frame yet. |
| Readers | A reader of a shared thread sees both kinds inert. They are the owner's alone. |
| Fork and title | A fork does not copy them, and no title is made from them. |
| A2A, the run API, the web card, the answer | Not built. |

## Not decided here

How a cloud agent (A2A) lists and answers approvals, the web card, and a helper's ask.
