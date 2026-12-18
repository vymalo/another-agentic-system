# Small jobs: titles and descriptions in a person's usage

Part of [usage (v1)](../usage-v1.md). How the orchestrator's own model calls for a thread count in the person's [usage](usage-ledger.md). It adds one member to an existing event and no route.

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

Continues in [part 2](7-small-jobs-2.md).
