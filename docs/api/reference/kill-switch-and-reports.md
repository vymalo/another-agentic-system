# Kill switch and answer reports

[Index](../reference.md). An operator stops a person, and a person reports a bad answer.

## Kill switch

An operator stops one person from starting new work. Off unless the deployment sets `killSwitch`; see [the kill switch](../kill-switch.md).

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `blockPerson` | mutation | An operator stops a person from starting new work, with a reason. | `body`: `BlockPersonRequest` | `NoContent` (`{}`) |
| `unblockPerson` | mutation | An operator lifts the block of a person, with a reason. | `body`: `UnblockPersonRequest` | `NoContent` (`{}`) |
| `listBlocks` | query | An operator lists the blocks, standing and lifted. | none | `Blocks` |

## Answer reports

A person reports a bad answer. The question and the answer text are kept 90 days for the support staff, and for nothing else; see [answer reports](../answer-reports.md).

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `reportAnswer` | mutation | Reports a bad answer: keeps the question and the answer text, a reason and an optional note for 90 days, for the support staff. | `body`: `ReportAnswerRequest` | `ReportedAnswer` |
