# Small jobs: titles and descriptions in a person's usage

This page is part of [`usage-v1`](../usage-v1.md). It says how the model calls the orchestrator makes for a thread count in the person's usage
([section 5](5-the-sandbox.md#5-the-sandbox) has the ledger). It adds one member to an existing event and no route.

## What counts

The orchestrator asks a model for a thread's title and, when a job ends, for its description. These calls serve the thread's owner, so their tokens
are that person's usage. Embeddings and a memory refinement are kinds of the set too, and the orchestrator makes neither yet. Nothing else counts:
the platform's own compute (operators, proxies, storage) counts for no one, and a suggestions call is not a kind of the set.

When the model endpoint says the tokens of a call, the orchestrator logs one `model_usage_total` for the job:

| Member | Value |
|---|---|
| `agent` | `orchestrator` |
| `task` | the job's own id: `title:<outbox row id>` or `description:<outbox row id>` |
| `kind` | `title` or `description`. Only a small job names a `kind`. An agent's total has none. |
| `totals` | one entry per model, summed over the calls of the job |

A job that asks the model twice (the language check asks again once) is one row. The row is of that kind, in the usage of the thread's owner.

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
