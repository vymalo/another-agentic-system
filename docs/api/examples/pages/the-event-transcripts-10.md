# Golden event transcripts: The event transcripts, part 10

Part 10 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `tools-relay.events.json` | `tool websearch__echo {"text":"rust async"}` on a thread **created with a server attached**, on the fake agent with `thread-tools/v1` in its card and a grant minted by the adapter, with the relay in front of a real MCP server that wants a bearer ([ADR 0024](../../../architecture/09-architecture-decisions.md)): `tools_attached` after the `user_message`, then the agent's call of the relayed tool as **one step** (`agent_step` `start` `running` with the `input`, `end` `completed` with the `output`, `icon: mcp-server:websearch`, `label: Web search · echo`, attributed to the agent; the id is `tool-<the agent's call id>`, whose task id is `T` in the file), the artifact with the tool's answer, `completed`. The fake waits half a second before it calls, so the transcript is the same on every run. No credential is in it (the test searches for the bearer) | `done` |

Next: [part 11](the-event-transcripts-11.md).
