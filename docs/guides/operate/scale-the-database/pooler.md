# The pooler

Part of [Scale the database](../scale-the-database.md), after [the levers](levers.md).

A PgBouncer in transaction mode lets every orchestrator replica keep a small pool while the database sees few connections.

- **Mode is not a value.** The chart writes `transaction`: the connections use `SET LOCAL` and transaction-scoped advisory locks. Session mode needs no pooler; statement mode breaks transactions. `pool_mode` among the parameters is refused.
- **`max_prepared_statements` must be above 0** (PgBouncer 1.21+). `tokio-postgres` names statements `s0`, `s1`… in every process, so two replicas collide unless PgBouncer keeps them across server connections. The collision was observed with sqlx's names (PgBouncer 1.22.0); that `s0` collides the same way is *unverified*. The chart writes `200` and refuses 0, a missing key or a non-integer.
- **Sizes.** `default_pool_size` is server connections per pod per user and database; `max_client_conn` the client connections a pod accepts. The orchestrator uses about `pooler.instances` × `default_pool_size` (2 × 20 = 40); with the migrations', listeners', agents' and operator's connections it must stay well below `max_connections` (PostgreSQL default 100; CloudNativePG sets none).
