# AG-UI binding: Outbound: log event → AG-UI (continued) (20 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

- **Why activities, not `CUSTOM`.** Activity messages are part of the message sequence and of
  `MESSAGES_SNAPSHOT`, so they survive history restore; the spec forbids standard semantics in
  `CUSTOM`. `STEP_*` events are not used. Token usage is the one use of `CUSTOM` (`vymalo.usage`,
  `vymalo.usage_total`, ADR 0056): it is not part of the message sequence, and a client that does not know it loses nothing of
  the transcript.

- **Thread state** travels as `STATE_SNAPSHOT` under `thread`. It is producer-owned; an echoed
  `RunAgentInput.state` is ignored.

- **Token usage** ([ADR 0056](../../../architecture/09-architecture-decisions.md)). `RUN_FINISHED.usage` and `RUN_ERROR.usage`
  are AG-UI's run accounting of the thread's agent: for each of its tasks the run touched, what the log knows of it (its latest
  totals plus the calls after them, else the sum of its calls, sub-agent steps included) less what an earlier run of it said,
  one entry per provider and model; absent when the run touched none. An asked agent's usage is said under its subagent, not
  in this. See [Token usage](../a-person-starts-sends-and-closes-a-session/token-usage.md#token-usage).
