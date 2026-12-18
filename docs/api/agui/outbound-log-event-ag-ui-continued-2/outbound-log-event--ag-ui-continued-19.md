# AG-UI binding: Outbound: log event → AG-UI (continued) (19 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

  A wait repeated while blocked (`input_required` with a new detail) is such a run, and mints a new interrupt. The invariant
  between transactions: a run is open exactly when the thread is `queued`, `working` or `verifying`.

- **Invocations.** A run closes its open invocation first: `SUBAGENT_FINISHED{}` on success,
  `{result:{status:"canceled"}}` on cancel, `suspended` on an interrupt, `SUBAGENT_ERROR` on an
  error. A suspended invocation reappears under its own `subagentRunId` when the thread
  continues; after an error the next one is new. What the invocation has open ends before it
  does: see [Nested steps](../the-agent-s-checks-artifact/the-verifier-as-a-subagent-5.md#nested-steps).

- **Partial agent messages** (question 14, closed 2026-09-29; **legacy**: the orchestrator no longer logs
  partials, see [Live text](../the-agent-s-words/the-agents-words-6.md#live-text), but it still reads a log that has them). A text that does not extend what was said
  closes the open message and starts a new one, `messageId` `<id>~<seq>`. The same final message
  twice is said once.
