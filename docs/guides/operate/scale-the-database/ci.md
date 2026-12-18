# What CI proves

Part of [Scale the database](../scale-the-database.md), after [the check](check.md).

[`pooler-e2e`](../../../../.github/workflows/pooler-e2e.yml) applies the chart's objects to a throwaway kind cluster. It runs CloudNativePG, three instances with the starting resources and a two-pod pooler. It adds the pinned orchestrator image, a mock issuer and a mock agent. Two configuration lines differ from the chart's: `server.environment` and the issuer, as a kind cluster has no CA for https. The script asserts those are the whole difference.

Once a request is served it checks who connected:

- sessions from the orchestrator pod are the wakeup's `LISTEN`;
- sessions from the pooler pods are the requests, none a `LISTEN`, none running the migration lock, `_sqlx_migrations` or DDL;
- the pooler's metrics show transactions and prepared statements for `orchestrator`, in transaction mode.

It runs when the database or orchestrator templates, helpers, validation, `values.yaml`, mocks or scenario change; weekly; on demand.

**Not proven:** production, a failover (the primary is never killed), load, connection counts under load, and the agents' databases. Also the production issuer check, PgBouncer versions other than the operator's default, and a migration as more than evidence when the sampler misses it.
