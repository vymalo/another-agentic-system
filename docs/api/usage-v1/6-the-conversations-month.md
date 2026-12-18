# Usage in the conversation: what it used this month

Part of [usage (v1)](../usage-v1.md). What the token ring's details show of the [ledger](usage-ledger.md). It adds no route, field or event.

The details of the ring end with what this conversation used in the current UTC month, as the ledger counts it. They show tokens in and out,
the sandbox's commands and time, the tasks, and the share of the person's tokens that month ("12 % of your tokens this month").

## Where the figures come from

The web reads two cuts of `getMyUsageBreakdown` when the details open, and not before:

| Read | Gives |
|---|---|
| `by=conversation&limit=200` | the conversation's own group: its tokens, sandbox commands and time, unmeasured tasks |
| `by=kind` | the month's tokens: at most eight groups, never cut short, so their `totalTokens` add up to the month |

The share is the group's `totalTokens` over that sum.

Continues in [part 2](6-the-conversations-month-2.md).
