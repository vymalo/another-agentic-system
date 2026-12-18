# Database, secrets and the chat agent

Part of the [chart](../README.md). ADR 0041 is the decision.

| Object | What |
|---|---|
| `ObjectStore` + `ScheduledBackup` (CNPG), `ExternalSecret`, a plugin on the `Cluster` | **off by default** (`backup.enabled`): continuous backups of that cluster to S3 by the barman-cloud plugin; a restore is a new cluster: [`examples/restore-cluster.yaml`](../examples/restore-cluster.yaml) to try it, [`examples/restore-cutover.yaml`](../examples/restore-cutover.yaml) to replace a lost one |
| `Database` (CNPG) ×1 | `agent`, owned by the role `agent` (the chat agent's runs); one more per coder in `sharedDatabase.coders` (or `coder`, with the older `sharedDatabase.coder.enabled`) |
| `ExternalSecret` ×4 | `ssegning-aws` / `prod/another-agentic/env`: the properties; the fourth makes the chat agent's database Secret, and one more each coder's (`sharedDatabase.coders`) |

More: [continued](objects-data-2.md).
