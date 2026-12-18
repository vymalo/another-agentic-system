# The orchestrator's configuration file: The internal listener (the run routes) (12 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

With the feature `agent-local`, the URL the in-process agents' notifier listens on (`url`, or `directUrl` behind a pooler) names its server itself: host, port, user, password, database and `sslmode` (and `sslrootcert` when it verifies). adam-rs's listener reads the URL alone, so a URL that leaves one of them to a `PG*` variable, the password file or the operating system's user is refused at startup ([`orch-agent-adam`](../../../../orchestrator/crates/agent-adam/README.md)); the rest of the orchestrator reads those as sqlx did.

**What must stay direct, and why** (*verified 2026-10-28*):
