# The orchestrator's configuration file: account (3 of 7)

[All parts](../account.md)

#### The procedure

The account is erased by a [CrateStack procedure](../../chat-rpc.md), not by REST (the owner's decision of 2026-12-12). The REST path below is the handler behind it.

| Procedure | Handler | Needs | Does |
|---|---|---|---|
| `deleteAccount` | `DELETE /api/accounts/{account}?confirm=` | `account.delete`, and the person's own key | Erases the account. Answers `{status, threadsErased, filesPending, keptUntil?, notErased, identityNote?}` |

`account` is the person's key, as `getMe` answers it in `user`. `confirm` is the same key again. The order of the checks is the order of this list.
