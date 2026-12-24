# Approvals: the answer

Part of [A2A extension: approvals (v1)](../approvals-v1.md).

## 4. The answer

Logged as the event `tool_approval_answered`:

```json
{"callId": "call-7f3a", "decision": {"type": "refuse", "reason": "not this file"}, "by": "person"}
```

| Member | Values |
|---|---|
| `decision` | `{"type": "allow"}`, or `{"type": "refuse"}` with an optional `reason` of at most 500 characters. |
| `by` | `"person"`, or `{"mode": "<name>"}` for a permission mode that answered for them. The log never says a person pressed what a mode answered. `"expiry"`: nobody answered in time. |

A refusal needs no reason; the run goes on without the call.

## When nobody answers

An ask with `expiresAt` arms a timer, due up to 30 seconds before that time. If the call still waits, the orchestrator logs a refusal `by: "expiry"` and sends it like any other, so the card goes away and the run goes on. An ask without `expiresAt` waits as long as it takes.

If an answer comes after the agent stopped waiting, the agent refuses it. The orchestrator then reads what the task did meanwhile, and the thread does not fail.

## In the embedded build

`Embedded::answer_approval(thread, call_id, decision) -> Result<i64, EmbedError>` in `orch-embed` takes `ToolApprovalDecision::Allow` or `Refuse { reason }` and returns the `seq` of the logged event. The decision then goes to the agent typed, by call id (`Engine::approve`), never as words. It is valid while the job holds that call. It writes `by: person`; the mode spelling is read, not yet written.

Refusals are 409s:

| Code | When |
|---|---|
| `approval_answered` | Already answered; the text says by whom. |
| `approval_not_waiting` | Nothing waits for that call: never asked, or the job went on. |
| `approval_pending` | A message, steer or Stop & send while a call waits. |
| `approval_of_helper` | The thread is a helper session's. |

No idempotency key: it would turn the loser's refusal into a silent duplicate that cannot say who answered. A retry after a lost reply is `approval_answered`; the call ran at most once.

## Over A2A

The orchestrator sends the decision as the **only part** of a message that names the waiting task (`taskId`), with the extension activated. Its media type is `application/vnd.vymalo.approval-answer+json`:

```json
{"callId": "call-7f3a", "decision": {"type": "refuse", "reason": "not this file"}}
```

An agent refuses an answer to a call it does not hold, and takes the same `messageId` twice as one answer. If the switch or the card no longer allows the extension, nothing is sent and the delivery fails: the decision is never turned into words.

## Over the client API

Two procedures of the chat API (ADR 0133) carry the decision for a client of the cloud orchestrator. Only the thread's owner may call them: another person's thread, a shared reader's included, is a 404.

| Procedure | Route it forwards to | Result |
|---|---|---|
| `answerApproval(threadId, callId, body)` | `POST /api/threads/{threadId}/approvals/{callId}` | 200 `{callId, decision, seq}` |
| `listPendingApprovals(threadId)` | `GET /api/threads/{threadId}/approvals` | 200, a list of `{callId, tool, question, arguments?, argumentsCut, run?, seq, at}` |

`body` is `{"decision": "allow"}` or `{"decision": "refuse", "reason": "not this file"}`. A `reason` goes with `refuse` only and is at most 500 characters; a bad decision or reason is a 400. The refusals above are the same 409s. The list holds the call the job waits on, or nothing. Both answers are `no-store`.
