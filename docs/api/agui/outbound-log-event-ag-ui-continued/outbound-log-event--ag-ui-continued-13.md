# AG-UI binding: Outbound: log event → AG-UI (continued) (13 of 19)

[All parts](../outbound-log-event-ag-ui-continued.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `agent_status{completed}` | The job is under a gate and the agent pushed nothing (and no earlier attempt of the job pushed a commit): **an answer**, not work to verify, whatever `checks` it reported ([ADR 0018](../../../architecture/09-architecture-decisions.md), 2026-10-04 and 2026-10-07) | The status words, if any → status activity → `SUBAGENT_FINISHED{}`; **no** `verifying` snapshot and no `vymalo.check`: the `thread_state{done}` that follows is `STATE_SNAPSHOT{done, job}` → `RUN_FINISHED` success |
