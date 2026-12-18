# AG-UI streams: forks, sends and asked agents

Part of [AG-UI streams](ag-ui-streams.md).

- **`fork` and `fork-blocked`** ([`agui.md`](../../agui/forks/forks.md#forks), ADR 0029): the parent's frames up to the cut with the parent's ids and resume points (`run-1`, `evt-1` … `id: 5`), then the marker as a run of its own (`run-<seq of thread_forked>`: `ACTIVITY_SNAPSHOT` `vymalo.fork` `fork-<seq>`, a `STATE_SNAPSHOT` saying `done` and `thread.forkedFrom`, `RUN_FINISHED` success), then the fork's life: its first snapshot says `jobNumber: 2` and `forkedFrom`, as every later one. The copy's snapshots before the marker do not.
- **`steer` and `stop-and-send`** ([`agui.md`](../../agui/inbound-ag-ui-core-input-continued-2/sending-while-an-agent-works.md#sending-while-an-agent-works), ADR 0036): the message ends the open run and opens its own (`run-1`, then `run-2`). The invocation suspends with the first (`SUBAGENT_FINISHED` `suspended`, no interrupt ids) and re-opens under the same id. The user message carries `vymalo.delivery` (`steer`, `interrupt`). In `steer` the agent lists `steer/v1`, so its task reads the message in the same job (`sub-2` re-opens and says what it read) and run 2 ends with that job. In `stop-and-send` the cancelled task says `canceled` in the message's run, a `vymalo.job` activity and a `STATE_SNAPSHOT` with `jobNumber: 2` mark the boundary, and the next job ends the run (`done` once). `run-steer` and `run-stop-and-send` are the two responses a consumer reads, in order.

More: [asked agents and nested steps](agui-asks-steps.md).
