# AG-UI binding: Locale (11 of 14)

[All parts](../locale.md)

**What it does.** The value is read on **every** run, like `vymalo.gate`, so a malformed one is refused every time. It
is applied only when the run applies an input: a run that attaches to one the log holds (an idempotent retry) ignores
it, and so does one that only stops. When it is applied the core appends `ui_catalog` **first** in the commit of the
message or action it came with, once per digest (a digest the thread has recorded is not written again), actor `user`,
`data` as sent. The thread's current catalog is the highest version recorded (the same version with another digest:
the later wins), and every digest recorded stays in the log. The projection gives the event **no frame**; the state
snapshot says which catalog is current (`thread.uiCatalog`, see [Metadata and state](../vymalo-schemas-continued-2/metadata-and-state.md#metadata-and-state)). The
delegation to the agent carries the catalog inline when this input made it current, and a reference to the current
one in every other message (the delivery is in the outbox row, never a secret).
