# A2A extension: UI catalog (v1): 4. In the log (13 of 16)

[All parts](../4-in-the-log.md)

`ui_catalog` produces **no frame**. The projection folds it with the same ledger rule as the core. The
`STATE_SNAPSHOT` carries `snapshot.thread.uiCatalog = {catalogId, version, digest}` of the current catalog, present
only when the thread has one, so the goldens of threads without one do not change. This is how the web decides
whether to send its catalog ([section 3](../the-plan/2-digest-version-and-the-lock-2.md#3-from-the-web-to-the-orchestrator)) and what it does with a surface from a
newer one. The capabilities document lists the extension under `custom` when the live card lists it
([`agui.md`](../../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)). The wire changes are in `agui.md` (the run member, the snapshot field,
the capabilities) and `chat.cstack` (the `ui_catalog` event kind and its fields).
