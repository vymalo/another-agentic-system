# Push notifications (v1): kinds

Part of [Push notifications (v1)](../notifications-v1.md).

`kind` is a closed set. A client meeting an unknown kind shows a generic text and opens the thread. A newer push of the same thread and class replaces the older on the device.

| `kind` | Class | Title | When |
|---|---|---|---|
| `needs_you` | `needs_you` | A thread needs you | A form, confirm, credential, hand-off approval, tool approval or gate waits |
| `idle` | `needs_you` | A team is idle | A team thread went `idle` ([team dispatch](../team-dispatch-v1/settling.md)); the next message withdraws it. Owner decision of 2026-12-18 (Q186): until then it was `needs_you` |
| `checkpoint` | `needs_you` | A team checkpoint needs you | An agent-team checkpoint ([ADR 0074](../../architecture/09-architecture-decisions.md)) |
| `over_limit` | `needs_you` | A thread is paused at your limit | The run is parked over the person's limit |
| `done` | `done` | A thread is done | The job ended |
| `pull_request` | `done` | A thread opened a pull request | The job opened a pull request |
| `failed` | `done` | A thread failed | The job failed |
| `cancelled` | `done` | A thread was stopped | The job was cancelled from another device |
| `test` | none | Test notification | `POST /api/me/devices/{id}/test` |

The titles are English. Every client uses these words: the web worker, Android and ntfy. A client in another language translates them one for one and adds no word of the thread. The web test `push-worker.test.ts` checks this table against the worker.
