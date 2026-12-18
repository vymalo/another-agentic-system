# The orchestrator's configuration file: account (2 of 7)

[All parts](../account.md)

The counts are the rows of the usage ledger of [ADR 0065](../../../architecture/09-architecture-decisions.md) that belong to no thread. Erasing the account replaces the person's key on them by a pseudonym: a keyed hash (HMAC-SHA256) of the key under the variable `pseudonymKeyEnv` names. The pseudonym is not the key and cannot be turned back into it without that secret. The rows hold no thread id and no content.

The usage sweep removes the rows once `keepDays` have passed. `usage.retentionMonths` still applies to them, and the shorter period wins. Changing the variable does not change the pseudonyms already made. The rows they name go at the end of `keepDays`.

A person needs the permission [`account.delete`](../roles-and-permissions/every-key-continued.md#roles-and-permissions). **No role holds it by default**, and the chart does not grant it. A deployment lists it for the roles it chooses.

```yaml
account:
  erase:
    keepDays: 90
    identityNote: Delete your account at https://id.example.com/account.
    pseudonymKeyEnv: ACCOUNT_PSEUDONYM_KEY
```
