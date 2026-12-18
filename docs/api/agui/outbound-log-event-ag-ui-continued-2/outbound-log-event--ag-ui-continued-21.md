# AG-UI binding: Outbound: log event → AG-UI (continued) (21 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

- **Errors in stream.** `RUN_ERROR.code` is one of `agent_failed`, `agent_rejected`,
  `delivery_failed`, `checks_failed`, `unavailable`, `internal`; `metadata["vymalo.problem"]` carries
  `{type, title, detail?}`.
