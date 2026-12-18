---
sidebarTitle: Scale the database
---

# Scale the database, and pool its connections

Give the one Postgres cluster more instances. So it survives a lost node, and put a pooler in front of it when several orchestrator processes share it. Values: `database.instances`, `database.resources`, `database.pooler.*`; all keys and refusals are in the [chart's README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#scaling-the-database-issue-290).

**Proof (2026-11-28).** Read from `templates/cnpg-pooler.yaml`, `values.yaml`, `_validate.tpl` and the [orchestrator's side](../../api/config/the-internal-listener-the-run-routes/database-behind-a-pooler.md#database-behind-a-pooler). **No cluster command or `helm template` ran for this page.** `pooler-e2e` on kind passed on `main` on 2026-11-27 (run 45838381839); [CI scope](scale-the-database/ci.md). **Unverified:** production, a failover, real load, and the resource numbers (a starting point).

`my-` names are placeholders; the chart fixes `another-agentic` as the prefix: Secret `another-agentic-db-app`, pooler `another-agentic-db-pooler`, Service `another-agentic-db-rw`, orchestrator `another-agentic-orchestrator`.

![The orchestrator's requests, dispatcher and sweeps go through the pooler, in transaction mode, to the primary. Migrations, LISTEN, backfill and rewrap go direct to the cluster.](scale-the-database/connections.svg)

1. [Levers](scale-the-database/levers.md) and [the pooler](scale-the-database/pooler.md)
2. [What never goes through the pooler](scale-the-database/urls.md)
3. [How the Deployment builds the two URLs](scale-the-database/env.md)
4. [Cost, and turning it on](scale-the-database/turn-on.md)
5. [Check it](scale-the-database/check.md) and [what CI proves](scale-the-database/ci.md)
