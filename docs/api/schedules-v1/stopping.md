# Schedules: stopping

Part of [a person's schedules (v1)](../schedules-v1.md).

A schedule is `active` or `stopped`. It stops when its authority ends, never for a reason of the moment. A stopped schedule stays listed with its reason and time until the person deletes it. It has no `nextDue` and never restarts: a new schedule is a new id.

| `stoppedReason` | When |
|---|---|
| `key_gone` | The API key that made it was revoked. The revoke stops the key's schedules in the same call. If that fails, the next firing finds no key and stops the schedule. |
| `key_expired` | A firing finds the key past its expiry. |
| `permission_lost` | The firing's message is refused as forbidden: no `thread.write`, or no `agent.invoke` over the agent. |
| `person_erased` | The person erased their account ([the erase](erase-and-reaper.md)). |

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a schedule
  [*] --> Active: createSchedule
  Active --> Active: fired, next time armed
  Active --> Active: held or refused, no stop
  Active --> Stopped: key_gone, key_expired, permission_lost, person_erased
  Active --> [*]: deleteSchedule
  Stopped --> [*]: deleteSchedule
```

Two workers never both fire a schedule, and none fires a stopped one. The claim wins only while the schedule is `active` and still armed for the time the worker read. A worker that read it as due and finds it stopped does not fire it.

A refusal of the moment never stops a schedule: see [refusals](refusals.md).
