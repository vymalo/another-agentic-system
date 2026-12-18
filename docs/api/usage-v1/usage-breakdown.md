# Usage: the breakdown route and page

Part of [usage (v1)](../usage-v1.md).

`getMyUsageBreakdown` (ADR 0065, amended 2026-12-11): `GET /api/me/usage/breakdown?month=YYYY-MM&by=day|kind|conversation|agent&limit=N`. It is the caller's own data, with no owner parameter. It needs an identity and no role. The answer is never cached (`Cache-Control: no-store`).

| Query key | Meaning |
|---|---|
| `by` | Required: `day`, `kind`, `conversation` or `agent`. Any other word is 400. |
| `month` | `YYYY-MM`, UTC, the current month when absent. A malformed month is 400. |
| `limit` | A whole number from 1 to 200, 50 when absent. Any other is 400. |

The answer is `{month, by, groups, more}`. `more` is true when groups beyond `limit` exist. Each group holds `tasks`, the token counts of `getMyUsage`'s client lines summed over every provider and model, `sandboxCommands`, `sandboxMilliseconds` and `unmeasuredTasks`. A task whose sandbox was not measured counts in `unmeasuredTasks` and adds no time. The groups of any cut add up to the month. One member, the one `by` names, says what a group is of:

Continues in [part 2](usage-breakdown-2.md).
