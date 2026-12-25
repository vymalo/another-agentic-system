# account: the counts and the permission

The counts are the usage ledger's rows ([ADR 0065](../../../architecture/09-architecture-decisions.md)) that belong to no thread. Erasing replaces the person's key on them by a pseudonym: an HMAC-SHA256 of the key under the variable. It cannot be turned back without that secret, and the rows hold no thread id or content. The usage sweep removes them after `keepDays`; `usage.retentionMonths` still applies and the shorter wins. Changing the variable does not change pseudonyms already made.

A person needs [`account.delete`](../roles/permissions-granted.md): **no role holds it by default, and the chart does not grant it**. The chart renders the section from [`orchestrator.account.erase`](../../../../deploy/chart/account-erase.md).

```yaml
account:
  erase:
    keepDays: 90
    identityNote: Delete your account at https://id.example.com/account.
    pseudonymKeyEnv: ACCOUNT_PSEUDONYM_KEY
```
