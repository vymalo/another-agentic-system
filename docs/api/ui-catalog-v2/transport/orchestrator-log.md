# 4. In the log

v1's [section 4](../../ui-catalog-v1/transport/handshake.md), unchanged: the `ui_catalog` event (its data the object of section 3). The ledger (the current catalog and the newest 32 digests seen; a higher `version` becomes current, an older one never does). And the delivery (**inline** when the input made the catalog current, a **reference** otherwise, **none** without a catalog).

The `ui_catalog` events of v1 documents stay in the log of a thread from before the cutover. A v2 catalog becomes current over them by the ledger's rule. **Proposed for the orchestrator to build or amend:** a v1 document is never delivered to an agent nor served by `get_ui_catalog`. Suppose a thread's current catalog is still a v1 document, because no run carried a catalog. Then the agent is told as for a thread with no catalog. A v2 reader refuses a v1 document.
