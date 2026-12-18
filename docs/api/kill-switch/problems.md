# Kill switch: problems

Part of [the kill switch](../kill-switch.md).

| Status | Code | When |
|---|---|---|
| 403 | `person_blocked` | A blocked person starts a thread, sends, forks, imports a thread or erases their account. |
| 403 | `forbidden` | A caller without `admin` switches or lists. |
| 404 | `kill_switch_disabled` | No `killSwitch` section. |
| 404 | none | `unblockPerson` for a person with no standing block. |
| 409 | `already_blocked` | `blockPerson` for a person who has one. |
| 503 | `kill_switch_unavailable` | The store cannot be reached. `Retry-After: 5`. |
