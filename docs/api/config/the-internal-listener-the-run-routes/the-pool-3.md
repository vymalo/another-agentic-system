# The orchestrator's configuration file: The internal listener (the run routes) (19 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

The in-process agents' pool (`transport: local`, feature `agent-local`) is its own, sized from `agents.localConcurrency`; it takes the **wait**, the **idle timeout** and the **lifetime** from `database.pool` and not the size or the minimum. The `directUrl` connections (the migrations, the `LISTEN`, a command's session, the agents' two-connection direct pool) are not pooled by these settings.

Not proven here: other poolers (Pgpool-II, Supavisor), PgBouncer versions other than 1.22.0 and 1.26.1 (the chart's `Pooler` runs the operator's default, 1.25.2 in CloudNativePG 1.30.1), and a real load: the suites run on a pooler with a few connections, and measure nothing.
