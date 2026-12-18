# Push notifications (v1): kinds

Part of [Push notifications (v1)](../notifications-v1.md).

`kind` is a closed set. A client meeting an unknown kind shows a generic text and opens the thread. A newer push of the same thread and class replaces the older on the device.

| `kind` | Class | When |
|---|---|---|
| `needs_you` | `needs_you` | A form, confirm, credential, hand-off approval or gate waits; or a team thread went `idle` ([team dispatch](../team-dispatch-v1.md#settling-the-thread)), whose next message withdraws it |
| `checkpoint` | `needs_you` | An agent-team checkpoint ([ADR 0074](../../architecture/09-architecture-decisions.md)) |
| `over_limit` | `needs_you` | The run is parked over the person's limit |
| `done`, `pull_request`, `failed`, `cancelled` | `done` | The job ended; opened a pull request; failed; was cancelled from another device |
| `test` | none | `POST /api/me/devices/{id}/test` |

