# Signed turns: checks, continued

Part of [signed turns (v1)](../signed-turns-v1.md). Continues [the checks](what-the-orchestrator-checks.md).

| Check | Refusal reason (logged) |
|---|---|
| `kid` is in the key set and not in `revoked` (or in the pin, when configured). On a miss the card is read once more, live, before refusing. `x5c` is never trusted. | `unknown_key` |
| the payload rebuilt from `{typ, run, cnv, idx, prv, msg}` verifies under that key | `bad_signature` |
| `run` equals this response's A2A task id, on every row | `wrong_run` |
| `cnv` is the same on every row and, after the thread's first verified message, equals the thread's pinned `cnv` | `wrong_conversation` |
| `idx` has no gap and each row's `prv` is the chain hash of the row before it | `out_of_order` |
| the `statement` is present | `no_statement` |
| the statement verifies, its `len` is the first `idx` plus the number of rows, and its `chain` is the chain hash after the last row | `truncated` |

The first row's `prv` is taken as given. A signature over it shows adam signed that row at that position over that prefix, not that the orchestrator holds the prefix. A missing statement is refused, so a dropped tail cannot pass. The orchestrator never edits a row to make it verify and never signs one.

[What a refusal does, and the mark](refusal-and-mark.md).
