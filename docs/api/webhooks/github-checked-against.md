# Webhooks: GitHub, checked against

Part of [webhooks: CI results](../webhooks.md), [the GitHub adapter](github-adapter-post-webhooks-github.md).

**From GitHub's documentation** ([webhooks](https://docs.github.com/en/webhooks/webhook-events-and-payloads), [REST checks](https://docs.github.com/en/rest/checks/runs), [workflow runs](https://docs.github.com/en/rest/actions/workflow-runs)):

- `X-Hub-Signature-256` is `sha256=` plus the hex HMAC-SHA-256 of the raw payload, compared in constant time.
- The headers are `X-GitHub-Event` and `X-GitHub-Delivery`. Payloads are capped at 25 MB. A receiver should answer `2xx` within 10 seconds.
- The check-run `conclusion` values are `success`, `failure`, `neutral`, `cancelled`, `skipped`, `timed_out`, `action_required`, `stale`.
- A workflow run has `html_url`, `head_sha`, `head_branch` (string or null), `name` (string or null) and `conclusion` (string or null). The page lists no `conclusion` values and never mentions `startup_failure`.
- The `ping` payload has `zen`, `hook_id` and `hook`. The `workflow_run` payload has `workflow` and `workflow_run`. The page names `check_suite` and `check_run` as objects and documents none of their members.

[What is not checked](github-not-checked.md).
