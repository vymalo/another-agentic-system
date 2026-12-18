# account: the procedure

An erase is a [CrateStack procedure](../../chat-rpc.md), not REST (the owner, 2026-12-12); the REST path is the handler behind it.

| Procedure | Handler | Needs | Does |
|---|---|---|---|
| `deleteAccount` | `DELETE /api/accounts/{account}?confirm=` | `account.delete`, the person's own key | erases the account; answers `{status, threadsErased, filesPending, keptUntil?, notErased, identityNote?}` |

`account` is the person's key, as `getMe` answers it in `user`; `confirm` is the same key again. The checks, in order:

1. a role without `account.delete` gets 403 `forbidden`, whatever account it names;
2. a deployment without the section, and every account that is not the caller's, get 404, an administrator included ("no such account" and "not yours", [ADR 0039](../../../architecture/09-architecture-decisions.md));
3. a `confirm` that is not the key gets 400 `confirmation_mismatch`, nothing touched;
4. a person with a standing block of [the kill switch](../../kill-switch.md) gets 403 `person_blocked`, nothing touched. An erase works after the lift, and an administrator is never blocked;
5. a thread of the person that is queued, working or verifying, or has a running ask, gets 409 `account_busy` saying how many threads work. Stop them and ask again.
