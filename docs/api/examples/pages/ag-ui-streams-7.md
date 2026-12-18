# Golden event transcripts: AG-UI streams, part 7

Part 7 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

The `steer.agui.json` and `stop-and-send.agui.json` goldens are a message sent while the agent works a viewer reads ([`../agui.md`](../../agui/inbound-ag-ui-core-input-continued-2.md#sending-while-an-agent-works), ADR 0036). The message **ends the open run and opens its own** (`run-1`, then the message's `run-2`). The agent's invocation is suspended with the first (`SUBAGENT_FINISHED` `suspended`, no interrupt ids). Re-opens under the same id in the second, and the user message carries `vymalo.delivery` (`steer`, `interrupt`) in its metadata. In `steer` the agent lists `steer/v1`. So its task reads the message in the same job (its invocation `sub-2` is the one that re-opens and says what it read). The second run ends with that job. In `stop-and-send` the cancelled task says `canceled` in the run of the message, the `vymalo.job` activity and a `STATE_SNAPSHOT` with `jobNumber: 2` mark the boundary. The next job ends the run (`done` is shown once, for the job that was judged).

Next: [part 8](ag-ui-streams-8.md).
