# Every key: signup, limits, killSwitch

| Key | Type, default |
|---|---|
| `signup` | `{ mode?, inviteDays?, hook? }` ([the gate](../../signup.md)). **Off by default**. `mode` is `invite_only` (default) or [`verify`](../../signup/verify.md). `invite_only`, even as `{}`: a person with no invitation and no `admin` gets 403 `signup_closed`. Exit 78 with `userClaim: sub` or the edge |
| `signup.hook` | `{ url, secret, timeoutMs? }` ([the hook](../../signup-hook.md)). **Off by default**. `url` is `https`; `secret` a reference, 32 bytes or more; `timeoutMs` 100 to 10000, `3000`. A failing hook means 503. Required with `mode: verify` |
| `signup.inviteDays` | days an invitation can be redeemed, 1 to 90; `14`. Unused with `mode: verify` |
| `limits` | `{ groups?, profiles?, rules? }` ([the limits](../../limits.md)). **Off by default**: absent, nobody is limited. Written, even as `{}`: the rules hold. It replaces `auth.defaultLimits` and `auth.roles.<role>.limits`, which are refused |
| `limits.rules[]` | `{ resource, window?, max, appliesTo?, onExceed?, waitSecs? }` ([the rule](../../limits/rule.md)). At most 200 |
| `limits.profiles.<name>[]` | rules with no `appliesTo`, assigned to a person by an operator. At most 50 profiles; a name is 1 to 64 of `a-z`, `0-9`, `-`, `_` |
| `limits.groups.<name>[]` | the keys of the people in a group. At most 50 groups of 1000 |
| `killSwitch` | `{}` ([the switch](../../kill-switch.md)). **Off by default**. Written: a person with a block gets 403 `person_blocked` |
