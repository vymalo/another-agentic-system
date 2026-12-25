# Kill switch: a block asked by a service

Part of [the kill switch](../kill-switch.md). An operator's staff may work in a console of their own. Its service then blocks a person with one call on [the internal listener](../config/listeners/internal-and-agent-listeners.md). Off by default.

| Key | Type, default |
|---|---|
| `server.internal.blocker` | **secret**, at least 32 bytes, not another caller's; none. The bearer token of that one service. Exit 78 without `killSwitch`, or unless people are known by their `sub`: else a block would stop nobody. Absent: no such route |

| Route | Does |
|---|---|
| `POST /internal/blocks` | the same block as `blockPerson` |
| `POST /internal/blocks/lift` | the same lift as `unblockPerson` |

The body is `{"person","by","reason"}`, all text. `person` is the person's `sub`. `by` is the staff member, for [the record](operators.md): it authorises nothing. The service holds no role, and the token does nothing else.

| Answer | Meaning |
|---|---|
| 200 `{"changed": true}` | blocked, or lifted |
| 200 `{"changed": false}` | the person was in that state already. A repeated block stops the jobs again, so ask again after a failure |
| 400 | a reason over 500 characters, or `by` is the person |
| 401 `unauthenticated` | no token, or one nobody holds |
| 404 | any other caller of the listener |
| 422 `invalid_block`, `account_not_opaque` | not that body, or `person` is no account id |
| 503, `Retry-After` | the store cannot be reached: ask again |

The service cannot tell that a person holds `admin`. Such a block is recorded and [does not stop them](operators.md).
