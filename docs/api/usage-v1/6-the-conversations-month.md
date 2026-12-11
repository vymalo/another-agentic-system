# Usage in the conversation: what it used this month

This page is part of [`usage-v1`](../usage-v1.md). It says what the token ring's details show of the ledger
([section 5](5-the-sandbox.md#5-the-sandbox) has the ledger and the breakdown route). It adds no route, no field and no event.

The details of the ring end with what this conversation used in the current UTC month, as the ledger counts it. They show tokens in and out,
the sandbox's commands and time, the tasks, and the share of the person's tokens that month ("12 % of your tokens this month").

## Where the figures come from

The web reads two cuts of `getMyUsageBreakdown` when the details open, and not before:

| Read | Gives |
|---|---|
| `by=conversation&limit=200` | the conversation's own group: its tokens, sandbox commands and time, unmeasured tasks |
| `by=kind` | the month's tokens: at most eight groups, never cut short, so their `totalTokens` add up to the month |

The share is the group's `totalTokens` over that sum.

## What the details say

| Case | Words |
|---|---|
| A group and a month with tokens | the share, rounded to a whole percent |
| A share above zero that rounds to none | "less than 1 %" |
| A month with no tokens | "No tokens were used this month": no percent, because there is no month to take a share of |
| No group, and `more` is false | "Nothing of it is counted this month." |
| No group, and `more` is true | it is not among the 200 conversations that used most, so its share is small |
| The read is slow, fails or has no route | a loading line, an alert with "Try again", or "This deployment does not report usage by month." |

The sandbox keeps the rule of the ledger: a task whose sandbox was not measured is counted apart and adds no time.

## Whose figures

The figures are the person's own, so the details show them only for a thread the person owns (`Thread.owner` is the signed-in user).
For any other thread the web neither asks nor draws them. A reader of a shared thread never reads the owner's month.

The ring's own tables count the whole thread. This section counts the tasks of the month, so the two differ for a thread that began in an earlier month.
