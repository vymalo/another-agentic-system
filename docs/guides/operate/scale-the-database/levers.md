# Levers, and what the pooler is for

Part of [Scale the database](../scale-the-database.md). Scale for two different reasons: **more orchestrator processes** (each holds a pool, and Postgres has a fixed connection count) and **surviving a node**. `database.resources` sizes one pod and is neither.

| Value | Effect |
|---|---|
| `database.instances` | `spec.instances`. `3` is a primary and two streaming replicas, each on a `storage.size` volume; CloudNativePG promotes one when the primary is lost |
| `database.resources` | `spec.resources` per PostgreSQL pod; empty renders nothing |
| `database.pooler.enabled` | a CloudNativePG `Pooler` of type `rw` before the primary, and `database.url` points at it |

**On one node replicas are copies, not protection.** CloudNativePG only prefers a node per instance (`enablePodAntiAffinity: preferred`): two replicas on one node survive a lost pod, not a lost node.

Next: [the pooler](pooler.md).
