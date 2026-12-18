# AG-UI binding: Inbound: AG-UI → core input (continued) (11 of 13)

[All parts](../inbound-ag-ui-core-input-continued-2.md)

- **Message metadata.** `TEXT_MESSAGE_START.metadata["vymalo.delivery"]` is `"steer"` or `"interrupt"` on a user message the core
  logged with that `delivery`; absent otherwise and in every log written before the field. A message that also mentions agents
  ([ADR 0026](../../../architecture/09-architecture-decisions.md): `vymalo.mentions` and `vymalo.send` ride the same run)
  has both members beside `vymalo.actor`, each only when the log has it.

- **Reconnecting.** Nothing is new for a connect stream: it is a fold of the log. A cursor at the message gets a preamble for the
  run the message opened (no suspended invocation to name, so `RUN_STARTED` and `STATE_SNAPSHOT`), a cursor before it the old run's
  preamble, then the old run's end and the new run, exactly the frames an uninterrupted stream wrote. A retried POST of the message
  (same message id) attaches to the run it opened.

- **Server support.** There is no capability to read: the member is part of this surface from the build that has this section on,
  and an older orchestrator answers the 409 it always did.

Goldens: [`steer`, `stop-and-send`](../../examples/README.md) (the viewer's stream) and `run-steer`, `run-stop-and-send` (the two
responses, in order).
