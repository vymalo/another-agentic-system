# Usage: the breakdown route and page, part 2

Part 2 of [Usage: the breakdown route and page](usage-breakdown.md).

| `by` | Member | Order |
|---|---|---|
| `day` | `day`: `YYYY-MM-DD`, UTC | oldest first |
| `kind` | `kind`: one of the eight words | the order of the list |
| `conversation` | `conversation`: `{id, title?}` | most tokens first, then id |
| `agent` | `agent`: the agent's id | most tokens first, then id |

The ledger keeps no title. For the conversation cut the orchestrator reads each `title` from the thread itself, only from the caller's own thread. The tasks of erased threads are one group with no `conversation` member. A thread that cannot be read has an `id` and no `title`. No content is in an answer.

**The Usage page** (`/usage`, `web/src/features/me`) draws it as a table of tokens and sandbox time, with no chart. A person picks a cut: conversation (first), agent, kind of work or day. The cut is kept when the month changes. A titled conversation links to its thread. Erased threads show as "Deleted conversations" and an unreadable title as "Untitled conversation". When `more` is true the page says the rest are left out.
