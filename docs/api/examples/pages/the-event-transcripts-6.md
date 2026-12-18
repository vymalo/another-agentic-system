# Golden event transcripts: The event transcripts, part 6

Part 6 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `steps-ask.events.json` | `steps-ask clean the build`: the same sub-agent with a command that is `waiting` when the agent asks (`input_required`); after the answer (`yes`) the command and the sub-agent end in the next run | `done` |
| `working.events.json` | `stream-words go` on the fake agent with `text-stream/v1` and `steps/v1` in its card (ADR 0031): the words before a tool call stated on a `working` status (`agent_message` with `purpose: working`), a command `npm test`, then the reply stated on `completed` (`agent_message` with `purpose: answer`; the status keeps its `detail`). The text chunks are live and are not in the log | `done` |

Next: [part 7](the-event-transcripts-7.md).
