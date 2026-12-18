# The orchestrator's configuration file: sharing (12 of 14)

[All parts](../sharing.md)

### `usage`

The usage ledger of the people ([ADR 0065](../../../architecture/09-architecture-decisions.md)) keeps **counts** per person, task and UTC
month, and `GET /api/me/usage` puts a price on a month **when it is read**, with the table below: changing a price re-prices every
month, and the answer names the table that priced it (`prices`, `sha256:` and 16 hex digits of the parsed table, the same whatever
the order of the entries or how a price was written). The section is optional and **an absent section changes nothing about a file
that was valid**: 24 months are kept and nothing is priced. The file is read once at startup, so a change is a restart.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `usage.retentionMonths` | 1 to 1200, `24`. How many UTC calendar months are kept; **the current month is one of them** (24 keeps this month and the 23 before it). A sweep removes older months, 1000 tasks at a time, every hour, in every process that runs workers (`all` and `worker`). The real number is the owner's and the law's (M5) | — | now (ADR 0065, PR 2) |
| `usage.prices.currency` | exactly three upper-case ASCII letters (the shape of an ISO 4217 code; whether it names a currency is not checked); required with `usage.prices`. One currency for the deployment | — | now |
