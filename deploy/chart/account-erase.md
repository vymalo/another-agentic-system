# Erasing an account in the chart

`orchestrator.account.erase` renders `account.erase` of the orchestrator's configuration (ADR 0098, [the keys](../../docs/api/config/account.md)).

Off by default: no `account` key and no property asked of the AWS secret. Add the property to the AWS secret first. An ExternalSecret that asks for a missing property stops the whole Secret from syncing.

| Value | Renders |
|---|---|
| `pseudonymKeyProperty` | The variable `ACCOUNT_PSEUDONYM_KEY`, read from the orchestrator's Secret. At least 32 characters |
| `keepDays` | `keepDays`, 1 to 36500. `null` is not written |
| `identityNote` | `identityNote`, one line of at most 500 characters. Empty is not written |

The section alone lets nobody erase anything. The chart gives no role `account.delete`.

## A service that erases by account id

`orchestrator.internal.eraser` names the one service that may call `DELETE /internal/accounts/{accountId}`. The route is on the internal port, which no edge serves.

| Value | Renders |
|---|---|
| `tokenProperty` | `server.internal.eraser`, a file. At least 32 bytes, not another caller's |
| `namespace`, `matchLabels` | The NetworkPolicy's rule for the internal port. An empty selector stops the render |

It needs `orchestrator.internal.enabled`, `account.erase` and `auth.userClaim: sub`. It also needs an image that knows the key. An older image exits with 78.

Layer `tests/internal.values.yaml`, `tests/account-erase.values.yaml` and `tests/eraser.values.yaml` to try both.
