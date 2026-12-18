# Webhooks: GitHub response codes

Part of [webhooks: CI results](../webhooks.md), [the GitHub adapter](github-adapter-post-webhooks-github.md).

| Code | When | Stored? |
|---|---|---|
| `202 Accepted` | A validly signed `check_run` or `workflow_run` with `action` = `completed`. Also a repeat of the same report, and every event or action not stored: another action, another event (`check_suite` too), an unnamed workflow, a fork's run, an event past the maximum age. These are acknowledged so GitHub does not retry or flag them. | Only the first kind, once |
| `204 No Content` | `ping`, validly signed (sent when the webhook is created). Not parsed. | No |
| `401 Unauthorized` | `X-Hub-Signature-256` missing, or matching no configured secret | No |
| `408 Request Timeout` | The request did not arrive within 10 seconds | No |
| `413 Content Too Large` | The body is over 5 MiB | No |
| `400 Bad Request` | Validly signed but no `X-GitHub-Event`; or an accepted event that is not JSON, has no `action`, or lacks a member it is read from (`repository.html_url`, the commit, the check's name, the run's id, its date). An RFC 9457 problem. | No |

GitHub expects a `2xx` within 10 seconds. The route stores the report and answers, and the worker does the rest, so a busy orchestrator does not become failed deliveries.

[What was checked against GitHub's documentation](github-checked-against.md).
