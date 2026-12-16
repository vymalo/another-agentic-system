# A person's schedules (v1): stopping

This page is part of [A person's schedules (v1)](../schedules-v1.md).

A schedule is `active` or `stopped`. It stops when its **authority** ends, never for a reason of the moment. A stopped schedule stays listed, with its reason and time, until the person deletes it. It has no `nextDue`. It does not start again: a new schedule is a new id.

| `stoppedReason` | When |
|---|---|
| `key_gone` | The API key that made the schedule was revoked. The revoke stops the key's schedules in the same call. If that step fails, the next firing finds no key and stops the schedule itself |
| `key_expired` | A firing finds the key past its expiry |
| `permission_lost` | The firing's message is refused as forbidden: the credential no longer holds `thread.write`, or `agent.invoke` over the agent |
| `person_erased` | The person erased their account. The erase stops all their schedules first, before anything is erased, so a firing in flight makes no thread after it: the erase is refused as busy while a firing claimed before the stop has not written its message. The schedules are then deleted, at the agent first |

A refusal of the moment never stops a schedule. It sets `lastRefusal`, and the next firing that succeeds clears it:

| `lastRefusal` | The firing | The slot |
|---|---|---|
| `allowance` | refused after the claim: the person's allowance is spent | lost, and the next time is armed |
| `agent_unavailable` | refused after the claim: the agent could not be reached | lost, and the next time is armed |
| `other` | refused after the claim for another reason, such as a store | lost, and the next time is armed |
| `blocked` | held before the claim: the kill switch holds the person. An `admin` is never held. A person is judged by the roles the schedule has now | kept: a time that came due in the block is not sent late; the schedule sends again from its next time (see [the kill switch](../kill-switch.md)). An `at` schedule whose time fell in a block is spent without firing once the block lifts, or after 24 hours of the hold, whichever comes first: `nextDue` goes, `lastFired` stays empty and `lastRefusal` keeps this reason |
| `roles_stale` | held before the claim: the person, or the maker of a key that follows them, was not seen within `auth.followRoles.maxAgeHours` | kept: it fires once, late, when the person is seen. An `at` schedule more than 24 hours past its time is spent without firing, and `lastRefusal` keeps this reason |

Two workers never both fire a schedule, and none fires a stopped one. The claim wins only while the schedule is `active` and still armed for the time the worker read. A worker may read a schedule as due and find it stopped before its claim. It does not fire it.

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a schedule
  accDescr: A state diagram of a schedule. It is Active from its creation and fires when due. It becomes Stopped when its key is revoked or expired, when a firing is forbidden, or when the account is erased. A refusal of the moment keeps it Active. A person deletes it from any state.
  [*] --> Active: createSchedule
  Active --> Active: fired, the next time armed
  Active --> Active: held, blocked or roles_stale, no claim
  Active --> Active: refused, allowance or agent_unavailable or other, slot lost
  Active --> Active: an at schedule fired, spent, no next time
  Active --> Stopped: key_gone, the key was revoked
  Active --> Stopped: key_expired, a firing finds the key expired
  Active --> Stopped: permission_lost, the firing is forbidden
  Active --> Stopped: person_erased, the account is erased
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
  W->>O: read the credential again (the key, or the person's current roles)
  alt the key is gone or the owner's row says otherwise
    W->>S: stop, key_gone (no claim, no message)
  else the key is expired
    W->>S: stop, key_expired (no claim, no message)
  else the person, or the maker of a follow key, was not seen lately
    W->>S: record lastRefusal roles_stale (no claim, and an at schedule over 24 hours late is spent unfired)
  else the person is blocked and not an admin
    W->>S: record lastRefusal blocked (no claim, and an at schedule over 24 hours late is spent unfired)
  else the credential is good
    W->>S: claim, only while active and armed for the time read (marks the firing in flight)
    alt lost the race, or stopped meanwhile
      S-->>W: nothing, do not fire
    else claimed
      W->>O: send the prompt as the person
      alt forbidden
        W->>S: stop, permission_lost
      else allowance spent, agent down or another refusal
        W->>S: record lastRefusal, the next time is armed
      else sent
        O-->>W: applied, lastRefusal cleared
      end
    end
  end
```

## The erase of an account

`eraseAccount` stops every schedule of the person (`person_erased`) before it erases anything. A firing that read its schedule earlier loses its claim, because the claim wins only while the schedule is `active`, and makes no thread. The claim marks a firing in flight, in the same statement, until its message is written. If its worker dies, the mark ends after two minutes. The erase checks the marks after the stop. While one is left, the erase is refused as busy (`account_busy`, the answer for a thread that works), with nothing erased. The person tries again a moment later, and the erase then deletes the thread that firing wrote. Step 3 of the erase then deletes the schedules. If the store cannot stop them, the erase stops with nothing erased.

## A stopped schedule the agent keeps

An agent keeps the clock of its own schedule, so stopping the row does not stop the agent. A **reaper** reads the stopped rows whose copy at the agent is not yet deleted. It calls `delete` of `schedules/v1` for each, at the pace of the agent poll. An agent that says it holds no such schedule counts as having deleted it. If the agent is down, the row waits for the next pass and the delete is **retried**. A firing the agent runs meanwhile is **dropped**, not recorded in the person's thread. A schedule made with an API key is never kept by the agent (`agent_schedules_not_for_keys`), so its stop needs no reaper.

The process counts what it stops and holds in `schedules_stopped_total{reason}` and `schedules_held_total{reason}`, every reason listed, and the firings it made in `schedules_fired_total`. All metrics: [Metrics](../metrics.md). A line of the log names the schedule and the reason, never the prompt, the key or the roles.

