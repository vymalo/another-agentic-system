# The handshake

![The handshake: web, orchestrator, event log and agent](../handshake.svg)

A thread's catalog moves only forward. A thread whose current catalog is a v1 document (version 8 or lower) moves to 9 on its next run with no migration, and its v1 catalogs stay in the log. The same digest again records nothing; a later v2 catalog becomes current by [the ledger's rule](../transport/orchestrator-log.md); an older version is kept in the log and never becomes current.
