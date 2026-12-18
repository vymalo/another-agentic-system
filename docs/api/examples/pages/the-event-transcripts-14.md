# Golden event transcripts: The event transcripts, part 14

Part 14 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `steer.events.json` | `steerable refactor the parser`, then a message **while the agent works**, posted through the AG-UI run route with `forwardedProps["vymalo.send"]: "steer"` ([ADR 0036](../../../architecture/09-architecture-decisions.md)); the agent lists `steer/v1`, so the message goes into its running task: `user_message` with `delivery: steer` and the consumer's message and run ids, then the task says what it read (`agent_message` `steered: …`) and goes on. One job: the artifact, `completed` and `thread_state: done` come once, and there is no `job_started` | `done`, job 1 |
| `stop-and-send.events.json` | `slow refactor the parser`, then **Stop & send** (`vymalo.send: "interrupt"`): `user_message` with `delivery: interrupt`, the running task is cancelled (`agent_status: canceled`, **no** `thread_state`: the abandoned job is not judged), and the message starts job 2 (`job_started`) | `done`, job 2 |

Next: [part 15](the-event-transcripts-15.md).
