# AG-UI binding: Outbound: log event → AG-UI (continued) (12 of 19)

[All parts](../outbound-log-event-ag-ui-continued.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `thread_shared{visibility, nonce_sha256}`, `thread_unshared{}` (ADR 0040) | The owner shared the thread, widened or narrowed the share, made a new link, or took the link down; in any state | **No frame**, and no resume point of its own (the stream tells a client that the log ends there with an `id:` alone, [Resume points](../connect-binding/connect-binding.md#connect-binding)): who may read a thread is not part of the transcript. The log moves, an `error` before it still explains the `thread_state` that follows, and a viewer's screen is told nothing (a reader's stream is ended by the application when the link goes, see [Reading a shared thread](../reading-a-shared-thread/reading-a-shared-thread.md#reading-a-shared-thread)) |
| `agent_status{completed}` | The job is under a gate ([Verification](../verification-the-gate/verification-the-gate.md#verification-the-gate)) and the agent pushed, or tried to push, or is being reworked | The status words, if any → status activity → `SUBAGENT_FINISHED{}` → `STATE_SNAPSHOT{thread.state:"verifying", job}`. **Not** `RUN_FINISHED`: the run stays open and no `thread_state` follows |
