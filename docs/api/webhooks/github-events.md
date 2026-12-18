# Webhooks: GitHub events accepted

Part of [webhooks: CI results](../webhooks.md), [the GitHub adapter](github-adapter-post-webhooks-github.md).

Only these events with `action` = `completed` become a report. Every field is read from the payload, and nothing else is trusted.

| `X-GitHub-Event` | Read | Becomes |
|---|---|---|
| `check_run` | `check_run.head_sha`, `check_run.check_suite.head_branch`, `check_run.conclusion`, `check_run.name`, `check_run.html_url`, `check_run.output.summary`, `check_run.id`, `check_run.completed_at`, `check_run.pull_requests[].head.repo`, `repository.html_url` | a report named by the check's name |
| `workflow_run` | `workflow_run.head_sha`, `.head_branch`, `.conclusion`, `.name`, `.html_url`, `.id`, `.run_attempt`, `.updated_at`, `.head_repository`, and `repository.html_url` | a report named by the workflow's name |

Both give the same report as the generic body: `repository` from `repository.html_url`, `sha` from `head_sha`, `branch` from `head_branch`, then `name`, `conclusion`, `url`, `summary`.

[How each member is read](github-event-members.md).
