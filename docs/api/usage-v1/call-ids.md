# Usage: call ids and tool size

Optional members of a call report.

| Member | Meaning |
|---|---|
| `billingId` | The id the model gateway's ledger bills the call under (`usage.billing_id`), at most 128 bytes. Logged on `model_usage`, projected on `vymalo.usage`. Absent when not debited. |
| `responseId` | The gateway's response id (at most 128 bytes), so a client can fetch the call's context breakdown (`GET /openai/v1/responses/{id}/context`). |
| `toolsBytes`, `toolsTokens` | The tool list the call sent, in JSON bytes and an estimated token count, so a client can show what tools cost. |

`billingId`, `responseId`, `toolsBytes` and `toolsTokens` are logged and projected like the rest. A value of the wrong kind is left out and the call is still taken. They belong to one call: `totals` never carry them.
