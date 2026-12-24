# Limits: a rule

Part of [Limits](../limits.md).

## A rule

| Key | Meaning |
|---|---|
| `resource` | `runsAtOnce`, `messages`, `tokens`, `threads`, `fileStorage`, `sandboxCpu`, `sandboxMemory` or `sandboxTime`. |
| `window` | `minute`, `hour` or `day` for `messages`; `month` for `tokens`; `day` or `month` for `sandboxTime`; none for the others. Minute, hour and day slide back from now. The month is the UTC calendar month. The day of `sandboxTime` is the UTC calendar day. |
| `max` | The most the person may use in the window, at least 1. Threads for `threads`, bytes for `fileStorage`, seconds for [`sandboxTime`](sandbox-time.md). The [sandbox](sandbox.md) rules cap one run instead. |
| `appliesTo` | `{ role: name }`, `{ group: name }` or `{ person: key }`. Absent: everybody (the default level). |
| `onExceed` | `refuse` (default), `queue` or `pause`. `threads`, `fileStorage`, `sandboxCpu`, `sandboxMemory` and `sandboxTime` take `refuse` only. `pause` defers the run to the turn of the window ([held runs](held-runs.md)). |

A rule is identified by its target, resource and window: write it once. Another window of the same resource is another rule.

## The most specific rule wins

For each resource and window, the most specific level holds: person, then group, then role, then default. A more specific rule replaces a less specific one for the same resource and window, not another window. Two rules at one level (two roles, two groups) leave the lower `max`.

An administrator is exempt. A person whose roles hold `admin` is held to no default rule and to no rule of a role without `admin`. A rule that names their `admin` role, their group or their key applies.
