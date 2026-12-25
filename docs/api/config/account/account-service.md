# account: an erase asked by a service

A person may delete their account at the identity provider, not here. The service that runs that deletion then erases them with one call on [the internal listener](../listeners/internal-and-agent-listeners.md). Off by default.

| Key | Type, default |
|---|---|
| `server.internal.eraser` | **secret**, at least 32 bytes, not another caller's; none. The bearer token of that one service. Exit 78 without `account.erase`, or unless people are known by their `sub`: else an erase would find nobody and say it is done. Absent: no such route |

`DELETE /internal/accounts/{account}`, where `account` is the person's `sub`. It is [the same erase](account-erase.md) as the person's own. It needs no `account.delete` and no confirmation, because the service asked the person.

| Answer | Meaning |
|---|---|
| 202, the body of `deleteAccount` | erased, also when nothing was left, so the call can repeat |
| 401 `unauthenticated` | no token, or one nobody holds |
| 403 `person_blocked` | [a block](../../kill-switch.md) stands: an operator decides |
| 404 | any other caller of the listener |
| 409 `account_busy` | a thread works: ask again later |
| 422 `account_not_opaque` | not an account id, such as an e-mail address |
| 503, `Retry-After` | something it needs cannot be reached: ask again |

**Only 202 means erased.** The account is in no log line.
