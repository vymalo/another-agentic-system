# What the assertions rest on

Part of the [pooler end-to-end](README.md). The database's sessions, by the client address the primary sees (a pod keeps its address through a Service), and the pooler's own counters:

- Every session from the orchestrator pod's address is the wakeup's `LISTEN`: direct, as `directUrl` says, with no other connection of its own.
- The sessions from the two pooler pods' addresses are the requests; none is a `LISTEN`.
- While the orchestrator booted, no pooler session ran sqlx's lock, `_sqlx_migrations` or DDL; and, when a sample fell in the half-second of the migration, a session from the orchestrator's own address did.
- The pooler's transactions and parsed prepared statements for the database `orchestrator` rose, and its pool mode for it is transaction (metric value 2).
