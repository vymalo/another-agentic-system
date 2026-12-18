# The client of a request

Back to [How the orchestrator works](../orchestrator.md).

The edge stamps each request it verified with the kind of client (`x-edge-kind`: `phone`, `desktop`, `web`, `agent`) and the signing device (`x-edge-device`). Only the edge authenticator reads them ([ADR 0119](../architecture/09-architecture-decisions.md)), so usage can be split by client.

| Where | Kind | Device |
|---|---|---|
| Thread (creating request or fork) | job ledger, `Thread.clientKind` | job ledger |
| Each job's first message (a Stop & send's held text too) | job ledger | job ledger |
| Log: `user_message`, `model_usage`, `model_usage_total` | `clientKind` | never |
| Usage ledger, `getMyUsage` | `usage_tasks.client_kind`, `clients` | never |
| Telemetry: request span, `/metrics` | `client_kind`, label `client` (`unknown` for none) | never |

- The core writes the kind on a usage event from the job's ledger, never from the agent's report.
- A kind outside the four is recorded as absent; a reader treats an unknown kind as absent.
- The device is a pseudonymous id bound to the person's account, so it is personal data. It stays in the job ledger, and the export takes it out.
