# Answering a checkpoint

**Only the thread's owner answers.** Anyone else, an administrator and a reader of a shared thread included, gets the 404 of a thread that is not theirs.

The procedure is `decideCheckpoint(threadId, checkpoint, body)`. `checkpoint` is the checkpoint's number in the thread, from 1, which the card and the event carry. The body is `{decision: "continue"}` and nothing else.

The answer is 200 with `{checkpoint, decision}`. It starts no turn. A thread the checkpoint blocked becomes `idle`, and the floor is the person's. The person gets a push (`needs_you`).

| Status and `code` | Meaning |
|---|---|
| 400 | A body that is not `{decision: "continue"}`, or a number that is not a number. |
| 404 | The thread is not the caller's, or does not exist |
| 422 `not_team_thread` | The thread has no team |
| 409 `no_pending_checkpoint` | No checkpoint waits: it was answered, a hand-off took the floor, or a message ended it |
| 409 `stale_checkpoint` | `checkpoint` is not the one that waits, or an answer won the race. Read the thread again |

**What is written.** One `team_checkpoint` event with `decision: {kind: "continue"}`, by the caller, in one commit with the key `checkpoint-decided:<n>`. The write holds only if no one committed since the log was read. 

## What a client sees

The `vymalo.checkpoint` card and the interrupt with reason `checkpoint` ([AG-UI binding](../agui/outbound-log-event-ag-ui-continued-2.md)). The interrupt's words hold a member name only. The web draws one button: [the checkpoint card](../team-web-v1/cards.md#the-checkpoint-card).
