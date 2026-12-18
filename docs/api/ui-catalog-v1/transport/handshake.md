# The handshake and the log

A thread's catalog moves only forward: older catalogs stay in the log and never become current. The figure is v2's; v1 is the same with no `protocolVersion`.

![The handshake](../../ui-catalog-v2/handshake.svg)

## 4. In the log

- **The event** `ui_catalog` : its data is the object of [web to orchestrator](intake.md) (`catalogId`, `version`, `digest`, `catalog`, camelCase), its actor the user. It is appended **first** in its commit, before the `user_message` or `ui_action`, and only when the digest is new to the thread.
- **The ledger.** The thread's job ledger keeps the current catalog (`catalogId`, `version`, `digest`) and the newest 32 digests seen . A catalog is **recorded** when its digest is not among those seen. It becomes **current** when the thread has none, its `version` is higher, or the version is equal and the digest differs. The later wins, and the lock makes that not happen. An older version never becomes current. The core and the projection apply the same rule, so a replay agrees with the live run.
- **Delivery.** When an input delegates to an agent it is told: **inline** when the input carried a catalog that became current. A **reference** to the current one otherwise; **none** when the thread has no catalog. A redelivery and the verification gate's rework prompt are references. A request to the verifier carries none. "Inline" means "this input made it current", so it needs no record of what each agent has seen. A lost delivery is healed by [the refetch](refetch.md).
