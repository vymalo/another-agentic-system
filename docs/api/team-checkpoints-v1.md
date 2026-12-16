# Checkpoints of a team (v1)

- **Status:** contract written 2026-12-13 for [ADR 0074](../architecture/09-architecture-decisions.md), slice T4. It describes what the orchestrator does. *Unverified*: a dispatcher that starts the turns (it is not wired yet), and the Postgres store behind it in a deployed stack. *Verified 2026-12-13*: the in-memory tests of `orch-core`, `orch-app`, `orch-api`, `orch-agui-projection` and `orch-surface-thread-tools`.
- **What it covers:** how a checkpoint is asked for, what it wins over, and how the person answers it.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

A checkpoint stops the team and gives the floor to the person. **It never raises the access tier**: no event, no tool argument and no answer has a field for one.

## Asking for a checkpoint

Three things ask for one. All three write one `team_checkpoint` event, `{member, reason, checkpoint}`.

- **The `checkpoint` tool.** A running member calls `checkpoint(reason)` while its turn goes on. The call is written at once, by the member's agent, under the key `team-checkpoint:<member>:<message id>`, so the same call twice is one checkpoint. The turn goes on, and its end blocks the thread.
- **The last line of an answer.** A completed turn whose last non-blank line is `[checkpoint: <reason>]` writes the event after `turn_finished`. A line with a second `[` or `]` in it, or a blank reason, asks for nothing. The tool wins over the line: a turn that called the tool writes no second one.
- **The preset's rule "pause after `<member>`".** A completed turn of that member writes one, by the system, with the reason `paused after <member>`. The rule travels in `team_formed.checkpoints` (`{after, beforePullRequest}`), which a writer of the team logs. A log without it has no rule. "Pause before a pull request" has no caller yet: the dispatcher knows when a turn opens a pull request.

The reason is the member's text, cut at 512 bytes on a character boundary. It is **untrusted**: a client shows it as plain text, never as markup, a link or something to run.

**A checkpoint wins over a hand-off.** A turn that asks for both writes the checkpoint and **no** `handoff_proposed`, so nothing routes past the pause, `auto` and `after` included. The member's answer, with its `@member` line, stays in the log for the person to read. A failed or stopped turn never pauses. **A member inside a fan-out never pauses the team**: its words are part of its result, and the tool says so.

## The tool

| | |
|---|---|
| Name and input | `checkpoint`, `{reason}` (a string, not blank, at most 512 bytes; a longer one is cut). No other member |
| Result | `{asked: true, checkpoint: n}`, and `n` is the number below |
| Offered | to the agent the conversation is addressed to (`main`), on a team thread, for the job the token names, while exactly one member of that agent runs a turn that is not in a fan-out |
| A call that is not offered | a result with `isError` that says why, never `-32602`: `no member of yours has a turn running`, `this conversation has no team`, a fan-out |

The tool's face is `TeamTools` in `orch-surface-thread-tools`, a provider the binary adds beside `ask_agent`. The guard of the endpoint accepts a token only for the thread's addressed agent. A member of another agent cannot call the tool until the dispatcher slice mints and accepts the tokens of members.

## Answering a checkpoint

**Only the thread's owner answers.** Anyone else, an administrator and the reader of a shared thread included, gets the 404 of a thread that is not theirs.

The procedure is `decideCheckpoint(threadId, checkpoint, body)`. `checkpoint` is the number of the checkpoint in the thread, from 1, which the card and the event carry. A log written before numbers is counted by its `team_checkpoint` events that have no `decision`. The body is `{decision: "continue"}` and nothing else.

The answer is 200 with `{checkpoint, decision}`. It starts no turn. A thread that the checkpoint blocked becomes `idle` (until 2026-12-15 it became `done`), and the floor is the person's. The person gets a push (`needs_you`), and the gate runs first when the job pushed work (until 2026-12-16 neither happened).

| Status and `code` | Meaning |
|---|---|
| 400 | A body that is not `{decision: "continue"}`, or a number that is not a number. The problem quotes none of the words sent |
| 404 | The thread is not the caller's, or does not exist |
| 422 `not_team_thread` | The thread has no team |
| 409 `no_pending_checkpoint` | No checkpoint waits: it was answered, a hand-off took the floor, or a message of the person ended it |
| 409 `stale_checkpoint` | `checkpoint` is not the one that waits, or an answer won the race. Read the thread again |

**What is written.** One `team_checkpoint` event with `decision: {kind: "continue"}`, by the caller, as one commit with the key `checkpoint-decided:<n>`. The write holds only if no one committed since the log was read. A later checkpoint, a hand-off and a message of the person each end the one that waited. The reason is never in a metric, a log line or a refusal.

## What a client sees

The `vymalo.checkpoint` card and the interrupt with reason `checkpoint` ([the AG-UI binding](agui/outbound-log-event-ag-ui-continued-2.md)). The interrupt's words hold a member name only.

The web draws the card with one button: [The web of a team](team-web-v1.md#the-checkpoint-card).
