# Event transcripts: forks, sends and sessions

Part of [golden event transcripts](../README.md).

| File | Script | Ends in |
|---|---|---|
| `fork.events.json` | A fork (ADR 0029): `echo one`, `echo two`, the second edited into a branch (`POST /api/threads/{id}/fork {replace, text}`). The fork's log: the first turn copied (events 1-5), `thread_forked` (`kind: edit`, `from: {threadId, seq: 5}`, the parent's title), the replacing message, `job_started` 2, the second turn | `done`, job 2 |
| `fork-blocked.events.json` | `ask about branches` forked while waiting (`{after}`: the copy ends with the question and `thread_state: blocked`, `thread_forked` `kind: fork`), then `echo thanks` on the fork starts job 2: the question is not the fork's to answer | `done`, job 2 |
| `steer.events.json` | `steerable refactor the parser`, then a message while the agent works (`forwardedProps["vymalo.send"]: "steer"`, [ADR 0036](../../../architecture/09-architecture-decisions.md)); the agent lists `steer/v1`, so it reads it in its running task: `user_message` `delivery: steer`, then `agent_message` `steered: …`. One job: no `job_started`, artifact, `completed` and `thread_state: done` once | `done`, job 1 |
| `stop-and-send.events.json` | `slow refactor the parser`, then Stop and send (`vymalo.send: "interrupt"`): `user_message` `delivery: interrupt`, the task is cancelled (`agent_status: canceled`, no `thread_state`: the abandoned job is not judged), the message starts job 2 | `done`, job 2 |

More: [child sessions](transcripts-sessions.md).
