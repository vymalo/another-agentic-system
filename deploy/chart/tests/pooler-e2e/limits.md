# What the pooler end-to-end does not prove

Part of the [pooler end-to-end](README.md). The netcup cluster; a failover (the primary is never killed); a load; a count of connections under one; the agents' own databases (this deployment has none); the production issuer check (two lines change); PgBouncer versions other than the operator's default (1.25.2 in CloudNativePG 1.30.1); and the migration as more than evidence when the sampler misses it. A migration of an empty database takes a fraction of a second; the script then says so and relies on the orchestrator's log line and the listener.
