# Every key: usage

The usage ledger of the people ([ADR 0065](../../../architecture/09-architecture-decisions.md)) keeps **counts** per person, task and UTC month. `GET /api/me/usage` prices a month **when it is read**, with the table below. Changing a price re-prices every month. The answer names the table as `prices`, `sha256:` and 16 hex digits of the parsed table. The digest is the same whatever the order or how a price was written. The section is optional and **absent changes nothing about a valid file**: 24 months are kept and nothing is priced. Read once at startup.

| Key | Type, default |
|---|---|
| `usage.retentionMonths` | 1 to 1200, `24`; UTC calendar months kept, **the current month is one of them**. A sweep removes older months, 1000 tasks at a time, every hour, in every process that runs workers. The real number is the owner's and the law's |
| `usage.prices.currency` | exactly three upper-case ASCII letters (the shape of an ISO 4217 code, not checked as one); required with `usage.prices`; one currency for the deployment |
