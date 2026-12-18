# Application

Back to [Orchestrator crates](../05-orchestrator-crates.md).

| Crate | What it is |
|---|---|
| `orch-app` | The thread service `App` (transition and commit loop), the outbox `Dispatcher` and the `InboxWorker`. It implements the narrow traits of the crates below. Uses the ports only. |
| `orch-workers` | The background loops: schedule worker, thread, usage and inbox retention sweeps, file purge. Each is generic over one narrow trait (`ScheduleFirer`, `IdleSweep`, `UsageSweep`, `InboxSweep`, `FilePurge`) that `orch-app` implements. |
| `orch-user-tools` | People's own MCP servers: add, edit, delete, list, the credential and OAuth flow, `UserToolRefusal`. Seam: `UserToolHost`. Who may add a server stays in `App`. |
| `orch-schedules` | A person's schedules: request types, timetable checks, make, list, read, delete, including schedules an agent keeps. Seam: `ScheduleHost`. Rights and firing stay in `App`. |
| `orch-authz` | Roles, permissions, scopes and the policy for whether a person may do this to that. Pure: no I/O, no clock. Seam: `Requester`. `orch-app` re-exports its types. |

The last four depend on `orch-core` and `orch-ports` (`orch-user-tools` also on `orch-cell`), never on `orch-app`.
