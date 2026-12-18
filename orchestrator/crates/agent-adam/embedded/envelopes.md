# Envelopes and keys

Envelopes use the keys of [`orch-a2a-mapping`](../../a2a-mapping/README.md), so a thread's log reads the same either way.

| The engine says | Envelope, key |
|---|---|
| run started by this send | `task_state: submitted`, then `working`; `Turn("<run>:status:<state>")` |
| a status, a snapshot, the end | `Status`; `Turn("<run>:status:<state>")` |
| a piece of reply `S` at byte `o` | `live` Reply; `Turn("<run>:live:S:o")` |
| reply `S` whole | `Message` (answer, or working text if more work followed); `Task("a2a:msg:S")` |
| a piece of reasoning `R` | `live` Reasoning; `Turn("<run>:live:R:o")` |
| reasoning `R` whole | `Reasoning`, bounded by `MAX_REASONING_BYTES`; `Task("a2a:<run>:reasoning:R")` |
| a step | `Step`, ids `<run>/<step id>`; `Turn("<run>:step:<step id>:<state>")` |
| a hook's approval wait | `ToolApprovalAsked` before `input_required`; `Task("a2a:<run>:approval:<call id>")` |
| a `questions/v1` wait | `QuestionsAsked` before `input_required`; `Task("a2a:<run>:questions:<ask id>")` |

A `claimed` event or first piece while the store still says `submitted` also gives `Status` working.
