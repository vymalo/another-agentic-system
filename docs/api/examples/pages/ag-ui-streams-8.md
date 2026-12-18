# Golden event transcripts: AG-UI streams, part 8

Part 8 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

`run-steer.agui.json` and `run-stop-and-send.agui.json` are the two **responses** the consumer reads, in order: the first run's, which ends at the message, and the message's.

The `ask-agent.agui.json` golden is asked agents a viewer reads ([`../agui.md`](../../agui/asked-agents-as-subagents.md#asked-agents-as-subagents), ADR 0026): each ask is a
**subagent** named after the asked agent (`sub-ask-<n>`) nested by `parentSubagentRunId` under the subagent that asked, and a `vymalo.ask`
activity (`ask-<n>`, said again with `replace` when it ends). `sub-ask-1` and `sub-ask-3` are started in the agent's invocation (`sub-2`);
`sub-ask-2`, the ask `coder` made, is started in `sub-ask-1`, and **ends first**. A completed ask ends its subagent with `SUBAGENT_FINISHED`
and `result: {state: "completed"}`; the failed one (`sub-ask-3`) with `SUBAGENT_ERROR` `ask_failed`. The reference client's
`expected/ask-agent.json` shows the four subagents with the one each runs in (`parent`) and the three activities with what they ended with.

Next: [part 9](ag-ui-streams-9.md).
