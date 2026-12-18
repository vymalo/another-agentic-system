# 6. The refetch and 7. AG-UI

## 6. The refetch

The agent asks for the thread's current catalog with the tool `get_ui_catalog` of the per-thread MCP endpoint, the **thread tools** ([contract](../../thread-tools-v1.md)). It should expose the tool to its model. The answer is the newest version the thread recorded, so a chat that crossed UI versions gives the agent the newest components.

## 7. In AG-UI

`ui_catalog` produces **no frame**; the projection folds it with the core's ledger rule. `STATE_SNAPSHOT` carries `snapshot.thread.uiCatalog = {catalogId, version, digest}` of the current catalog, present only when the thread has one (so goldens of threads without one do not change). The web uses it to decide whether to send its catalog and what to do with a surface from a newer one. The capabilities document lists the extension under `custom` when the live card lists it ([capabilities](../../agui/reading-a-shared-thread/capabilities-document.md)). The wire changes are in [AG-UI](../../agui.md) and `chat.cstack` (the `ui_catalog` event kind).
