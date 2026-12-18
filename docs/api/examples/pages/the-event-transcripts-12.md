# Golden event transcripts: The event transcripts, part 12

Part 12 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `ask-agent.events.json` | `coordinate @coder>researcher @researcher!fail -- go` through the AG-UI run route to `plain`, which lists `mentions/v1` and `thread-tools/v1` (so does every agent it asks) and **coordinates** the agents the person mentioned with the thread tool `ask_agent` ([ADR 0026](../../../architecture/09-architecture-decisions.md), MVP slice 10): it asks `coder` to coordinate with `researcher` in its turn (`ask_started` 1 by `main`, depth 1; `ask_started` 2 by `ask:1`, depth 2, `parentStepId` `ask-1`; `ask_finished` 2, then 1, both `completed`, the asked agents' own words), then asks `researcher` for something that fails (`ask_started` 3, `ask_finished` 3 `failed`, "scripted failure", said by the orchestrator's reading of the agent's task), and ends with the artifact that says what the three calls gave it. The asked agents' work is **not** the thread's: one artifact, the asker's | `done` |

Next: [part 13](the-event-transcripts-13.md).
