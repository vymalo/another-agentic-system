# Webhooks: members of a GitHub report

Part of [webhooks: CI results](../webhooks.md), [the GitHub adapter](github-adapter-post-webhooks-github.md).

| Member | `check_run` | `workflow_run` |
|---|---|---|
| `name` | `name` (required, cut to 256 bytes) | `name`. A run whose name is `null` or blank is acknowledged (`202`) and not stored. |
| `branch` | `check_suite.head_branch` | `head_branch` |
| `url` | `html_url`, if `http(s)` (stored as parsed) | same |
| `summary` | `output.summary`, cut to 16 KiB, absent when blank | none |
| idempotency key | `check_run:<id>:<completed_at>` | `workflow_run:<id>:<run_attempt>` |
| dated by | `completed_at` | `updated_at` |

Conclusions use the closed list. A value outside it, or a missing one, counts as `failure`, so an unknown outcome never passes. `startup_failure`, which GitHub can report for a run that could not start, is kept as its own conclusion and fails.

`check_suite` is `202` and not stored, because it names an app, not a check.
