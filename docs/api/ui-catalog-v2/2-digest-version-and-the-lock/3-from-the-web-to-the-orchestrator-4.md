# A2A extension: UI catalog (v2): 2. Digest, version and the lock (7 of 15)

[All parts](../2-digest-version-and-the-lock.md)

The web's catalog breaks none of the four, and adam-rs only reads the catalog it is sent, so no client sees a change.

## 4. In the log

v1's [section 4](../../ui-catalog-v1/4-in-the-log/4-in-the-log.md#4-in-the-log), unchanged: the `ui_catalog` event (its data the object of section 3),
the ledger (the current catalog and the newest 32 digests seen; a higher `version` becomes current, an older one never
does), and the delivery (**inline** when the input made the catalog current, a **reference** otherwise, **none** without
a catalog).

The `ui_catalog` events of v1 documents stay in the log of a thread from before the cutover, unchanged; a v2 catalog
becomes current over them by the ledger's rule. **Proposed in C0, for S1 to build or amend:** a v1 document is never
delivered to an agent nor served by `get_ui_catalog`. While such a thread's current catalog is still a v1 document (a run
that carried no catalog), the agent is told as for a thread with no catalog, because a v2 reader refuses a v1 document.
