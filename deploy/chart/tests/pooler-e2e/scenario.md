# The scenario

Part of the [pooler end-to-end](README.md). The orchestrator image is the one `values.yaml` pins, at or after the commit that introduced `database.directUrl`; the script checks with git and stops before spending ten minutes. The configuration is the chart's rendered ConfigMap with **two lines changed**, `server.environment` (`development`) and `auth.jwt.issuer` (the mock issuer's `http://oidc:8080`), because production takes an https issuer only and kind has no CA for one; the script asserts those two lines are the whole difference.

Steps:

0. The pins, the render, and the image knowing `directUrl`.
1. A StorageClass and the operator (chart pinned by SHA-256).
2. A `Cluster` Ready with 3 instances and 2 streaming replicas; the Pooler's 2 pods and configuration (transaction, `max_prepared_statements` 200); a sampler on `pg_stat_activity` every 20 ms.
3. A mock issuer, a mock agent, a curl pod, the orchestrator's Secret.
4. The orchestrator ready: `/healthz`, `/readyz`, and "database.directUrl is set". It migrates and `LISTEN`s over `directUrl`; requests use `url` through the pooler.
5. A thread written, done, renamed, listed and exported, visible on the primary and both replicas.
6. Who connected, and what the pooler counted.
7. The password and secrets are in no object or log; clean-up.
