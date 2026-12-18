# AG-UI binding: Locale (12 of 14)

[All parts](../locale.md)

**A v1 catalog in the log.** A thread from before the cutover keeps its `ui_catalog` events as they were written, and
nothing is migrated. A v1 document (no `protocolVersion`) is never delivered to an agent — the only document a delivery
carries inline is the one the run carried, and a run that carries a v1 document is refused with 400 — and
`get_ui_catalog` never serves one: a thread whose current catalog is still a v1 one (a run that carried no catalog)
answers the refetch with an error to read, as a thread with no catalog does, because a v1.0 reader refuses a v1
document. Its next run from a v2 screen records version 9, which becomes current by the ledger's rule.
