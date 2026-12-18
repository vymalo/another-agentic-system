# Golden event transcripts: The event transcripts, part 7

Part 7 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `turn-output.events.json` | `turn-output go` on the fake agent with `thread-tools/v1`, `text-stream/v1` and `steps/v1` in its card and a grant minted by the adapter (ADR 0031, the amendment): a sentence before a tool call stated on a `working` status (`purpose: working`), a command `npm test`, the agent's call of the `turn_output` tool (`agent_message` with `purpose: answer, via: turn_output`, the id `out-<jti>-1`, by the agent), then its closing line stated on `completed`, which the core writes as working text (`agent_message` with `purpose: working`) ahead of the status that keeps it as its `detail`. The fake waits half a second before it calls the tool, so the transcript is the same on every run (the call and the A2A stream are two roads) | `done` |

Next: [part 8](the-event-transcripts-8.md).
