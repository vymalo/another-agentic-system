# Limits

Limits say what one person may use: jobs at once, messages in a window, tokens in a month. Off by default: without a `limits` section nobody is limited and nothing is read.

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
```

`limits: {}` is on and limits nobody until a rule is added.

## A rule

A rule has five parts.

| Key | Meaning |
|---|---|
| `resource` | `runsAtOnce`, `messages` or `tokens`. |
| `window` | `minute`, `hour` or `day` for `messages`; `month` for `tokens`. None for `runsAtOnce`. The minute, hour and day slide back from now. The month is the UTC calendar month. |
| `max` | The most the person may use in the window. At least 1. |
| `appliesTo` | `{ role: name }`, `{ group: name }` or `{ person: key }`. Absent: everybody (the default level). |
| `onExceed` | `refuse` (default), `queue` or `pause`. |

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
| `messages` | Before a message is written. | 429 `over_limit`. `Retry-After` is when the oldest message leaves the window. | Not offered. | Same as `refuse`. |
| `tokens` | Before work that starts an agent. | 403 `allowance_spent`. | Not offered. | 429 `over_limit`. `Retry-After` is the turn of the UTC month. |

An `over_limit` answer carries `limit`, `inUse` and `max`. The names of `limit` are `runs_at_once`, `messages_per_minute`, `messages_per_hour`, `messages_per_day` and `tokens_per_month`. A job that found no room never fails: nothing was written, and the same message works once a slot frees.

A store that cannot answer refuses the person (503 `limits_unavailable`, `Retry-After: 5`). The check never lets someone through because it could not look.

## Meters

Each resource sits behind a meter that reads one kind of use and knows no other. A new resource is a new meter and one more variant of the resource enum. Three are built. Runs at once: the store admits under the person's lock, so there is nothing to read first. Messages: a query over the log. Tokens: the usage ledger. Sandbox CPU, sandbox memory, thread count and file storage are later meters and are not built.

## Problems

| Status | Code | When |
|---|---|---|
| 429 | `over_limit` | A message, a job or a paused resource is over its rule. `Retry-After` is set. |
| 403 | `allowance_spent` | Tokens over a rule with `refuse`. |
| 403 | `forbidden` | A caller without `admin` assigns, unassigns or lists. |
| 404 | `limits_disabled` | The deployment has no `limits` section. |
| 404 | (none) | `unassignProfile` for a person with no profile. |
| 400 | (none) | `assignProfile` with a bad key or a profile the file does not define. |
| 503 | `limits_unavailable` | The store of assignments cannot be reached. |

The procedures are in [`profiles.cstack`](../../orchestrator/schema/chat/profiles.cstack) and listed in [the reference](reference.md).
