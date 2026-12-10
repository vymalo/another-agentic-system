---
sidebarTitle: "Approvals (v1)"
---

# A2A extension: approvals (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/approvals/v1`
- **Status:** ⚠️ partial · experimental, **proposed (2026-12-10)**, for the owner to accept. Built for the **embedded
  engine only** (the application's own agent): the ask, its log, the answer and its guards. The cloud agent (A2A), the run
  API and the web card are not built.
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
  accDescr: The agent holds a tool call and says so as data beside its status. The orchestrator records the ask and the client draws it. The person's answer names the call by its id, is logged once, and goes to the agent typed.
  autonumber
  participant C as Client
  participant O as Orchestrator
  participant A as Agent (lists approvals/v1)

  A-->>O: the call it holds, as data, then status input-required with the question
  O->>O: check the ask, record tool_approval_asked, hold the call in the job
  O-->>C: CUSTOM vymalo.approval, then the interrupt of the pause
  C->>O: Allow or Refuse, naming the call
  O->>O: check it is the call that waits, once, then record tool_approval_answered
  O->>A: the decision, by the call's id (never words)
  A-->>O: the run goes on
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
ellipsis, or an input replaced by its size. It also means no arguments shown for a call that may have some. The embedded
engine sends none for a call with no arguments too, so that call reads as cut. A client disables Allow, or says so, when
it is `true`. The orchestrator also sets it when it drops the arguments because it does not record step input and output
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

### What answers it, in the embedded build

`Embedded::answer_approval(thread, call_id, decision) -> Result<i64, EmbedError>` in `orch-embed`. The decision is
`ToolApprovalDecision::Allow` or `Refuse { reason }`; the reason is optional. The call returns the `seq` of the
`tool_approval_answered` event, which is in the log when it returns. The orchestrator then sends the decision to the agent,
typed and by the call's id, as `Engine::approve`; it is never turned into words.

An answer is valid while the job holds that call and the thread waits. It is `by: person`. Nothing in this slice writes
`by: {"mode": ...}`: that spelling is read, not yet written.

The refusals are 409s with a code a client acts on:

| Code | When |
|---|---|
| `approval_answered` | The call was answered already. The text says by whom (a person, or a mode). |
| `approval_not_waiting` | No answer is waited for that call: it never was asked, or the job went on. |
| `approval_pending` | A message, a steer or a Stop & send, while a call waits (guard 3). |
| `approval_of_helper` | The thread is a helper session's (guard 5). |

The answer takes no idempotency key: a key would turn the loser's refusal into a silent duplicate that cannot say who
answered. A retry after a lost reply is refused with `approval_answered`, and the call has run at most once.

## 4. Guards of the answer

Each guard has a test that fails when the guard is broken.

1. **Who answers.** Only the person who may run the thread. Never a shared reader, another agent, a child session or a
   schedule. The answer goes in like an action on the thread. It needs the right to write to the thread and to invoke
   the agent, and a reader of a shared thread has neither. An agent has no route to it. The core refuses it on a helper session's
   thread. The engine reads a schedule's ask as a denial, and refuses an answer for its run.
2. **Once.** The job records the call it waits on. The transition checks the answer against it, inside the commit's
   version check. A second press, a retry after a lost answer and two devices at once run the call at most once. The loser
   hears who answered (409, `approval_answered`). The log holds one answer, and one decision is sent.
3. **Text is not an approval.** While a call waits, the orchestrator refuses a message, a steer and a Stop & send (409,
   `approval_pending`). Only an ask in data opens the ledger, so the words `yes` and `no` stay for agents and
   clients without the extension. A stop, a failed delivery, the end of the task or a status that is not the pause
   closes the ledger. No message stays refused for good.
4. **A refusal needs no reason.** `Refuse` with no reason is a whole answer, and the run goes on without the call.
5. **A helper's ask.** adam reads a helper's ask as a denial: nothing parks, so no ask is made and nothing hangs. The core
   refuses an answer on a helper session's thread, so the parent cannot answer for it. Showing a helper's ask by the
   helper's name is not built, and stays open.
6. **What is shown is what runs.** The ask carries the arguments as the engine reports them. `argumentsCut` is `true`
   when the engine cut a string (512 characters ending in `…`) or replaced the input (`{"_cut": true, "bytes": n}`), and
   when no arguments are shown. The engine sends none for a call with no arguments. It sends none for a run that records no step
   input either, and nothing tells the two apart. So a call with no arguments reads as cut. A client offers Refuse, and Allow
   only with a warning. The application also sets it when it drops the arguments (`ORCH_STEPS_RECORD_IO=false`).

## 5. What the orchestrator does today

| Part | State |
|---|---|
| `KnownExtension::Approvals` | Built. The embedded agent's card lists it. A card that lists the URI shows it in the agent's capabilities. |
| The ask | Built for the embedded engine: `Engine` run `AwaitingApproval` becomes `ToolApprovalAsked` before the unchanged `input_required` status, once per call id, with `run` and `arguments_cut`. |
| `AgentUpdate::ToolApprovalAsked` | Built. The core checks the bounds again, logs it, and holds the call in `job.approval`. |
| `Input::Approval`, `tool_approval_answered` | Built. The kinds are in both stores. The answer is logged by the person, once, and sent typed (`SendContent::Approval`). |
| `Embedded::answer_approval` | Built (section 3). |
| AG-UI | The ask is one `CUSTOM` event named `vymalo.approval`, with the event's data and `at`. The answer has no frame yet. |
| Readers | A reader of a shared thread sees both kinds inert. They are the owner's alone. |
| Fork and title | A fork does not copy them, and no title is made from them. |
| A2A, the run API, the web card | Not built. An answer sent to an A2A agent is refused (`Unsupported`). |

## Not decided here

How a cloud agent (A2A) lists and answers approvals, the run API and the web card. Also an answer by a permission mode (`by: {"mode": ...}`), and a helper's ask shown by the helper's name.
