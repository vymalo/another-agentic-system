# The core objects

Part of the [chart](../README.md). ADR 0041 is the decision.

| Object | What |
|---|---|
| `Deployment` orchestrator | one process, `server.role: all`; **one replica, `Recreate`** (the artifact store is a directory on a ReadWriteOnce volume, [ADR 0032](../../../docs/architecture/09-architecture-decisions.md)); uid 65532, read-only root; probes `/healthz`, `/readyz` (503 until the issuer's keys are fetched); restarts on a new ConfigMap |
| `ConfigMap` orchestrator | `config.yaml` and `agents.yaml`; no secret in it, only `{ file }`/`{ env }` references; `server.environment: production` is not a value. `auth.mode` and `auth.defaultRole` are values, `jwt` and `null` by default (the edge's identity stamp) |
| `PersistentVolumeClaim` | `<fullname>-artifacts`, kept when the release goes (`helm.sh/resource-policy: keep`, Argo `Delete=false,Prune=false`); not rendered with `orchestrator.artifacts.store: s3` |

More: [continued](objects-core-2.md).
