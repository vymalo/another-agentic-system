# Small jobs: titles and descriptions in a person's usage, part 2

Part 2 of [Small jobs: titles and descriptions in a person's usage](7-small-jobs.md).

## Counted once

- The event is written under the key `usage:<task>`, so a retried row does not write it again.
- A total replaces the counts of its task, so a second write of the same job is never added on top.
- A call that failed counts nothing. A call whose answer was declined still counts, because the tokens were spent.
- An endpoint that says no tokens leaves no event. A count is never made up.

## What it keeps and shows

- The event holds counts and labels. It never holds the title or the description.
- It is in no AG-UI frame and in no run's `usage`: it is the person's, not the agent's.
- When the thread is erased the row is kept and names no thread, like every row.
- A crash between the usage commit and the job's own commit leaves the tokens counted. The retried row asks the model again and that call is not counted. The count errs low, never high.
