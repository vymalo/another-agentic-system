# A person's schedules (v1): stopping

This page is part of [A person's schedules (v1)](../schedules-v1.md).

A schedule is `active` or `stopped`. It stops when its **authority** ends, never for a reason of the moment. A stopped schedule stays listed, with its reason and time, until the person deletes it. It has no `nextDue`. It does not start again: a new schedule is a new id.

| `stoppedReason` | When |
|---|---|
| `key_gone` | The API key that made the schedule was revoked. The revoke stops the key's schedules in the same call. If that step fails, the next firing finds no key and stops the schedule itself |
| `key_expired` | A firing finds the key past its expiry |
| `permission_lost` | The firing's message is refused as forbidden: the credential no longer holds `thread.write`, or `agent.invoke` over the agent |
| `person_erased` | Reserved for the erase of the account. A later change stops the person's schedules with it |

A refusal of the moment never stops a schedule. It sets `lastRefusal`:

| `lastRefusal` | The firing | The slot |
|---|---|---|
| `allowance` | refused after the claim: the person's allowance is spent | lost, and the next time is armed |
| `agent_unavailable` | refused after the claim: the agent could not be reached | lost, and the next time is armed |
| `other` | refused after the claim for another reason, such as a store | lost, and the next time is armed |
| `blocked` | held before the claim: the kill switch holds the person | kept: it fires once, late, after the lift |
| `roles_stale` | held before the claim: the key follows a maker who was not seen within `auth.followRoles.maxAgeHours` | kept: it fires once, late, when the maker is seen |

Two workers never both fire a schedule, and none fires a stopped one. The claim wins only while the schedule is `active` and still armed for the time the worker read. A worker may read a schedule as due and find it stopped before its claim. It does not fire it.

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a schedule
  accDescr: A state diagram of a schedule. It is Active from its creation and fires when due. It becomes Stopped when its key is revoked or expired, or when a firing is forbidden. A refusal of the moment keeps it Active. A person deletes it from any state.
  [*] --> Active: createSchedule
  Active --> Active: fired, the next time armed
  Active --> Active: held, blocked or roles_stale, no claim
  Active --> Active: refused, allowance or agent_unavailable or other, slot lost
  Active --> Active: an at schedule fired, spent, no next time
  Active --> Stopped: key_gone, the key was revoked
  Active --> Stopped: key_expired, a firing finds the key expired
  Active --> Stopped: permission_lost, the firing is forbidden
  Active --> [*]: deleteSchedule
  Stopped --> [*]: deleteSchedule
```

```mermaid
sequenceDiagram
  accTitle: Interaction: revoke a key, then a firing
  accDescr: A sequence diagram between Person, Orchestrator, Schedule store and Worker. A revoke deletes the key and stops its schedules. If the stop fails, the next firing finds no key and stops the schedule. A firing that is forbidden stops the schedule.
  autonumber
  actor P as Person
  participant O as Orchestrator
  participant S as Schedule store
  participant W as Worker

  P->>O: revokeApiKey
  O->>O: delete the key (404 if it is not the person's)
  O->>S: stop the schedules of the key, key_gone
  alt the store fails
    O-->>P: 204, the key is gone, its schedules stop at their next firing
  else stopped
    O-->>P: 204
  end
  W->>S: schedules due now
  W->>O: read the key again
  alt the key is gone or the owner's row says otherwise
    W->>S: stop, key_gone (no claim, no message)
  else the key is expired
    W->>S: stop, key_expired (no claim, no message)
  else a follow key and its maker was not seen lately
    W->>S: record lastRefusal roles_stale (no claim)
  else the key is good
    W->>S: claim, only while active and armed for the time read
    alt lost the race, or stopped meanwhile
      S-->>W: nothing, do not fire
    else claimed
      W->>O: send the prompt as the person
      alt forbidden
        W->>S: stop, permission_lost
      else allowance spent, agent down or another refusal
        W->>S: record lastRefusal, the next time is armed
      else sent
        O-->>W: applied
      end
    end
  end
```

The process counts what it stops and holds in `schedules_stopped_total{reason}` and `schedules_held_total{reason}`, every reason listed. A line of the log names the schedule and the reason, never the prompt, the key or the roles.

