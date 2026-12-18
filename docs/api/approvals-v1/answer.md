# Approvals: the answer

Part of [A2A extension: approvals (v1)](../approvals-v1.md).

## 3. The answer

Logged as the event `tool_approval_answered`:

```json
{"callId": "call-7f3a", "decision": {"type": "refuse", "reason": "not this file"}, "by": "person"}
```

| Member | Values |
|---|---|
| `decision` | `{"type": "allow"}`, or `{"type": "refuse"}` with an optional `reason` of at most 500 characters. |
| `by` | `"person"`, or `{"mode": "<name>"}` for a permission mode that answered for them. The log never says a person pressed what a mode answered. |

A refusal needs no reason; the run goes on without the call.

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
