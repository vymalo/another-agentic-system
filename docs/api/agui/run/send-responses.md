# Sending while an agent works: what each response reads

- **The POST that carried the message** gets the run the message opened. It starts at `RUN_STARTED` under the request's `runId` (never the run that ended, which would end it at once). It does not repeat the message the consumer holds. It ends with the job that run was opened in.
- **The run that was open** ends at the message: `SUBAGENT_FINISHED` (suspended, no ids), `STATE_SNAPSHOT`, `RUN_FINISHED{outcome:{type:"success"}}`. `success` says the *run* is over, not the thread: the snapshot before it says `working` (or `queued`). The thread's state does not move.
- **Metadata.** `TEXT_MESSAGE_START.metadata["vymalo.delivery"]` is `"steer"` or `"interrupt"` on a user message the core logged with that `delivery`; absent otherwise and in older logs. With `vymalo.mentions` both sit beside `vymalo.actor`.
- **Reconnecting** is an ordinary fold. A cursor at the message gets a preamble for the run it opened (`RUN_STARTED`, `STATE_SNAPSHOT`). A cursor before it gets the old run's preamble, then its end and the new run. A retried POST of the message attaches to the run it opened.
- **Server support.** There is no capability to read. An older orchestrator answers the 409 it always did.
