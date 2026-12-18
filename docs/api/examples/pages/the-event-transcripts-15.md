# Golden event transcripts: The event transcripts, part 15

Part 15 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `reasoning.events.json` | `reasoning go` on the fake agent with `text-stream/v1` in its card ([ADR 0044](../../../architecture/09-architecture-decisions.md)): the model's reasoning as chunks of its own stream (`kind: "reasoning"`), which the adapter collects and the log keeps once as `agent_reasoning` (`messageId` is the reasoning stream's, `<reasoning-id>`), then the reply as one `agent_message` and the status that repeats it | `done` |
| `usage.events.json` | `usage go` on the fake agent with `usage/v1` and `steps/v1` in its card ([ADR 0056](../../../architecture/09-architecture-decisions.md)): three `model_usage` events, the agent's own call `c1`, `c2` under the sub-agent step `Researcher` (its `path` names the step) and `c3` (its numbers sent as doubles, logged as integers), then the agent's message and the task's totals as one `model_usage_total` before the `completed` status: the update that ended the turn carried none, so the adapter read them from the task (`GetTask`). Task ids are `T` |

Next: [part 16](the-event-transcripts-16.md).
