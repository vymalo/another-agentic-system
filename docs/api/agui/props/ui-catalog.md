# The UI catalog key

`forwardedProps["vymalo.uiCatalog"]` is `{catalogId, version, digest, catalog}`: the web's component catalog, an A2UI v1.0 **inline catalog** (`ui-catalog/v2`). The orchestrator records it, relays it to the agent through the extension detected from the live card (ADR 0008), and does not interpret it. A v1 document is 400.

The contract is in [`ui-catalog-v2.md`](../../ui-catalog-v2.md). See [when the web sends it](../../ui-catalog-v2/transport/orchestrator-intake.md), [what the orchestrator checks](../../ui-catalog-v2/transport/orchestrator-checks.md) (400, rule in `detail`; 413 over 64 KiB), [the digest](../../ui-catalog-v2/catalog/digest.md) and [the log and ledger](../../ui-catalog-v2/transport/orchestrator-log.md).

- It is read on **every** run, like `vymalo.gate`: a malformed one is always refused. It is applied only when the run applies an input. A run that attaches to one the log holds (an idempotent retry) ignores it, and so does one that only stops.
- When applied, the core appends `ui_catalog` **first** in the commit of the message or action it came with. It is written once per digest, with actor `user` and `data` as sent. The current catalog is the highest version recorded (the same version with another digest: the later wins); every digest stays in the log.
- The projection gives the event **no frame**. Every `STATE_SNAPSHOT` says the current one in `thread.uiCatalog` ([state](../schemas/state.md)).
- The delegation to the agent carries the catalog inline when this input made it current, and a reference to the current one otherwise.
