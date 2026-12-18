# The orchestrator's configuration file: Every key (continued) (2 of 16)

[All parts](../every-key-continued-2.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `signup.hook` | `{ url, secret, timeoutMs? }` (issue #295, [the hook](../../signup-hook.md)). **Off by default**. `url` is `https`; `secret`: a reference, 32 bytes or more; `timeoutMs`: 100 to 10000, `3000`. A failing hook means 503 | — | now (issue #295) |
| `killSwitch` | `{}` (issue #295, [the switch](../../kill-switch.md)). **Off by default**: absent, nothing changes. Written: a person with a block gets 403 `person_blocked` | — | now (issue #295) |
| `signup.inviteDays` | days an invitation can be redeemed, 1 to 90 (`mode` is `invite_only`, the only value) | `14` | now (issue #295) |
