# The orchestrator's configuration file: Every key (continued) (1 of 16)

[All parts](../every-key-continued-2.md)

## Every key (continued)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `signup` | `{ mode?, inviteDays? }` (issue #295, [the gate](../../signup.md)). **Off by default**: absent, nothing changes. Written, even as `{}`: a person with no invitation and no `admin` gets 403 `signup_closed`. Exit 78 with `userClaim: sub` or the edge | — | now (issue #295) |
| `limits` | `{ groups?, profiles?, rules? }` (issue #282, [the limits](../../limits.md)). **Off by default**: absent, nobody is limited. Written, even as `{}`: the rules hold. It replaces `auth.defaultLimits` and `auth.roles.<role>.limits`, which are refused | — | now (issue #282) |
| `limits.rules[]` | `{ resource, window?, max, appliesTo?, onExceed?, waitSecs? }` ([the rule](../../limits.md#a-rule)). At most 200 | — | now |
| `limits.profiles.<name>[]` | rules with no `appliesTo`, assigned to a person by an operator. At most 50 profiles; a name is 1 to 64 of `a-z`, `0-9`, `-`, `_` | — | now |
| `limits.groups.<name>[]` | the keys of the people in a group. At most 50 groups of 1000 | — | now |
