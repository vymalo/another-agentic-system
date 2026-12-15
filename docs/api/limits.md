# Limits

Limits say what one person may use: jobs at once, messages in a window, tokens in a month, threads, file storage. Off by default: without a `limits` section nobody is limited and nothing is read. A rule can refuse a run, make a job wait for a slot, or defer a run to the turn of its window. A run that reaches the token allowance stops.

This page replaces `auth.defaultLimits` and `auth.roles.<role>.limits`. Both keys are refused now.

## Turn it on

```yaml
limits:
  groups:
    pilots: [ana@example.com]
  profiles:
    free:
      - { resource: runsAtOnce, max: 2, onExceed: queue, waitSecs: 5 }
      - { resource: messages, window: minute, max: 20 }
      - { resource: tokens, window: month, max: 2000000 }
    team:
      - { resource: messages, window: minute, max: 60 }
  rules:
    - { resource: runsAtOnce, max: 4, onExceed: queue }
    - { resource: messages, window: minute, max: 10 }
    - { resource: messages, window: minute, max: 30, appliesTo: { group: pilots } }
    - { resource: tokens, window: month, max: 5000000, appliesTo: { role: user }, onExceed: pause }
    - { resource: threads, max: 500 }
    - { resource: fileStorage, max: 1073741824, appliesTo: { role: user } }
```

`limits: {}` is on and limits nobody until a rule is added.

## A rule

A rule has five parts.

| Key | Meaning |
|---|---|
| `resource` | `runsAtOnce`, `messages`, `tokens`, `threads` or `fileStorage`. |
| `window` | `minute`, `hour` or `day` for `messages`; `month` for `tokens`. None for `runsAtOnce`, `threads` and `fileStorage`. The minute, hour and day slide back from now. The month is the UTC calendar month. |
| `max` | The most the person may use in the window. At least 1. A number of threads for `threads`, bytes for `fileStorage`. |
| `appliesTo` | `{ role: name }`, `{ group: name }` or `{ person: key }`. Absent: everybody (the default level). |
| `onExceed` | `refuse` (default), `queue` or `pause`. `threads` and `fileStorage` take `refuse` only. `pause` defers the run to the turn of the window: see [A run a limit holds](#a-run-a-limit-holds). |

A rule is identified by its target, resource and window. Write it once. A second rule for another window of the same resource is another rule.

## The most specific rule wins

For each resource and window, the rule at the most specific level holds: person, then group, then role, then default. A more specific rule replaces a less specific one for the same resource and window. It does not touch another window.

Two rules at one level (two roles of a person, two groups) leave the lower `max`.

An administrator is exempt. A person whose roles hold `admin` is held to no default rule and to no rule of a role that does not hold `admin`. A rule that names their role (if that role holds `admin`), their group or their key applies.

## Profiles

A profile is a named bundle of rules, such as `free` or `team`. An operator assigns one to a person. Its rules then count at the person's level, so they win over a group, a role and the default. One profile per person. A profile that the file no longer defines is ignored, and the person falls back to the levels below.

| Procedure | Who | Does |
|---|---|---|
| `assignProfile` | `admin` | Body: `person` (their key, normally the e-mail) and `profile`. Replaces the profile the person had. Answers 204. |
| `unassignProfile` | `admin` | Body: `person`. Answers 204, or 404 for a person with no profile. |
| `listProfileAssignments` | `admin` | The profile names the file defines and the newest 500 assignments. |

The person's key is in the body, never in the path. Erasing an account deletes the assignment of that person. An assignment that an operator made stays: it records an operator's act.

## What happens at the limit

Every check runs before anything is written and before any agent is asked.

| Resource | Checked | `refuse` | `queue` | `pause` |
|---|---|---|---|---|
| `runsAtOnce` | In the commit that starts the job, under the person's lock. | 429 `over_limit` at once. | Waits `waitSecs` (default 5) for a slot, then 429 `over_limit`. | Not offered. |
| `messages` | Before a message is written, and never again for that run. | 429 `over_limit`. `Retry-After` is when the oldest message leaves the window. | Not offered. | The message is accepted and the run starts when the oldest message leaves the window. |
| `tokens` | Before work that starts an agent, and at each safe point of the run. | 403 `allowance_spent`. The run stops at the next safe point once the allowance is spent. | Not offered. | The message is accepted and the run starts at the turn of the UTC month. The run stops at the next safe point once the allowance is spent. |
| `threads` | Before a thread is written: a new thread or a fork. | 429 `over_limit` at once. | Not offered. | Not offered. |
| `fileStorage` | Before an uploaded file is kept. | 429 `over_limit` at once. | Not offered. | Not offered. |

An `over_limit` answer carries `limit`, `inUse` and `max`. The names of `limit` are `runs_at_once`, `messages_per_minute`, `messages_per_hour`, `messages_per_day`, `tokens_per_month`, `threads` and `file_storage_bytes`. `inUse` and `max` count threads for `threads` and bytes for `file_storage_bytes`. A job that found no room never fails: nothing was written, and the same message works once a slot frees.

A `pause` rule defers only a message that starts a run. Some messages cannot wait, and `pause` refuses them as `refuse` does. These are a message to a run that is already queued or working, a Stop & send, a click on a card and a fork.

A store that cannot answer refuses the person (503 `limits_unavailable`, `Retry-After: 5`). The check never lets someone through because it could not look.

## A run a limit holds

A limit holds a run in two ways. Both leave the reason in the thread's log as a `run_limited` event, and both tell the person.

**Deferral (`pause`).** Take a person over a `pause` rule of `messages` or `tokens`, whose message starts a run. The orchestrator accepts the message now. It writes the message and the thread is `queued`. The log gets a `run_limited` event with `action: deferred`, the limit and `until`, the time the run starts. Over several `pause` rules, `until` is the latest turn.

The run starts when the window turns. For `tokens` that is the start of the next UTC month. For `messages` it is when the oldest message in the window leaves it. The job keeps the turn, so a restart or a second replica changes nothing. The delegation waits in the outbox until `until`, and the outbox claim is once only, so the run starts once. A person can stop a deferred run as any queued run. While the thread waits, the AG-UI `STATE_SNAPSHOT` carries `deferredUntil` and a `vymalo.limit` activity gives the same facts.

**Stop mid-run.** A run keeps the token allowance its person had when their last message was accepted. That is the lowest `tokens` rule that held for them, `refuse` or `pause`. After each model call the agent reports, the dispatcher reads the meter. When the person's use reaches the allowance, the dispatcher stops the run at that safe point. A safe point falls between two model calls, never in the middle of one.

The log gets a `run_limited` event with `action: stopped`, the limit, the use, the allowance and `until`, the turn of the window. The task is then asked to cancel as the person's Stop asks it, and the thread ends `cancelled`. The stop is asked once for a run. The person sees a `vymalo.limit` activity, and the run ends with a `RUN_ERROR` whose `code` is `allowance_spent` (rule `refuse`) or `over_limit` (rule `pause`).

A stopped thread resumes as any stopped thread does: the next message starts the next job. That message meets the same rules as any message. Over a `refuse` rule it gets a refusal. Over a `pause` rule it is deferred to the turn of the month.

Only `tokens` reads use during a run. The other resources are checked when a message or job starts. A job that a Stop & send starts keeps the allowance of the person's last message.

```mermaid
sequenceDiagram
    accTitle: Interaction: a run held by a limit
    accDescr: A message over a refuse rule is refused, over a pause rule it is deferred and starts when the window turns, and a running job that reaches the token allowance is stopped at the next safe point.
    participant P as Person
    participant A as Orchestrator
    participant S as Store
    participant D as Dispatcher
    participant G as Agent
    P->>A: message
    A->>S: read the meters
    alt over a refuse rule
        A-->>P: 429 over_limit or 403 allowance_spent
    else over a pause rule
        A->>S: commit message, run_limited deferred, delegation (job.deferredUntil)
        A-->>P: accepted, thread queued, deferredUntil
        D->>S: claim the delegation
        D->>S: not due: wait until the window turns
        Note over D,S: the window turns (the clock port)
        D->>S: claim the delegation again, once
        D->>G: send the run
    else under every rule
        A->>S: commit message and delegation
        D->>G: send the run
    end
    G-->>D: model call reported
    D->>S: read the token meter
    alt allowance reached
        D->>S: commit run_limited stopped, cancel request
        D->>G: cancel the task
        G-->>D: canceled
        D->>S: thread cancelled
        D-->>P: RUN_ERROR over_limit or allowance_spent
    else under the allowance
        D->>S: apply the update
    end
```

```mermaid
stateDiagram-v2
    accTitle: Lifecycle: a run held by a limit
    accDescr: A queued run may be deferred to the turn of its window, runs, and may be stopped by a limit and resumed by the next message.
    [*] --> queued: message accepted
    queued --> queued: over a pause rule, run_limited deferred
    queued --> working: window turned, run sent
    working --> working: safe point, under the allowance
    working --> working: safe point, allowance reached, stop asked (run_limited stopped)
    working --> cancelled: task canceled after the limit stop
    working --> done: task completed
    working --> failed: delivery failed
    queued --> cancelled: person stops a deferred run
    cancelled --> queued: next message, within the rules or deferred
    done --> queued: next message, within the rules or deferred
    failed --> queued: next message, within the rules or deferred
    queued --> [*]: refused, nothing written (refuse rule)
```

## Meters

Each resource sits behind a meter that reads one kind of use and knows no other. A new resource is a new meter and one more variant of the resource enum. Three are built. Runs at once: the store admits under the person's lock, so there is nothing to read first. Messages: a query over the log. Tokens: the usage ledger. Threads: a count of the person's threads in the store, archived ones included. File storage: the bytes of the files the person uploaded, read from the person-files store.

A thread and a file have no window and no moment when room frees: they fall only when the person erases something. `Retry-After` on these two is a fixed 60 seconds.

A deferred job is an unfinished job: it counts against `runsAtOnce` until it ends.

Two things the meters do not count. The files an agent hands over (artifacts) belong to a thread, not to a person's upload, and are not counted. A fork copies the files its messages name: the copy counts, but a fork is never refused for it. The same upload twice is one file and adds nothing. Two requests at once may both pass a `threads` or `fileStorage` rule by one item. These two are read before the write, not admitted inside it.

Sandbox CPU and sandbox memory are later meters and are not built: they wait for the run pod to report its size class.

## Problems

| Status | Code | When |
|---|---|---|
| 429 | `over_limit` | A message, a job, a thread or a file is over its rule, and the rule does not wait. A `pause` rule answers 429 only to a message that cannot wait. `Retry-After` is set. |
| 403 | `allowance_spent` | Tokens over a rule with `refuse`. |
| 403 | `forbidden` | A caller without `admin` assigns, unassigns or lists. |
| 404 | `limits_disabled` | The deployment has no `limits` section. |
| 404 | (none) | `unassignProfile` for a person with no profile. |
| 400 | (none) | `assignProfile` with a bad key or a profile the file does not define. |
| 503 | `limits_unavailable` | The store of assignments cannot be reached. |

The procedures are in [`profiles.cstack`](../../orchestrator/schema/chat/profiles.cstack) and listed in [the reference](reference.md).
