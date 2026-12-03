# Webhooks: CI results: GitHub adapter (POST /webhooks/github)

This page is part of [Webhooks: CI results](../webhooks.md).

## GitHub adapter (`POST /webhooks/github`)

Configure a repository (or organisation) webhook with the payload URL
`https://<orchestrator>/webhooks/github`, content type `application/json`, the secret set to a value
in `WEBHOOK_GITHUB_SECRETS`, and the events **Check runs** and **Workflow runs**. Do **not** subscribe to *Check
suites*: a suite is named by the app that ran it (`github-actions`), not by a check, so a route that took it would
name every check of that app alike (a delivery of it is acknowledged and stored nowhere).

### Request

| Header | Use |
|---|---|
| `X-Hub-Signature-256` | `sha256=` + hex `HMAC-SHA-256(secret, raw body)`. Checked first. Missing or wrong: `401`, nothing stored |
| `X-GitHub-Event` | Selects the parser for the body below. **Not signed**: whoever holds a captured delivery can change it, so the body has to be what that event's parser demands (a `check_run` header on a `workflow_run` body is a `400`) |
| `X-GitHub-Delivery` | Unique per delivery, and not signed: only logged. The idempotency key comes from the signed body (below) |

For a GitHub delivery the signature is over the body alone (no timestamp). With the same secret and
body as the example above:

```sh [terminal]
printf '%s' "$BODY" | openssl dgst -sha256 -hmac "$SECRET" -r | cut -d' ' -f1
# 3f7810292c8978124166e4004b825bbb80dbd5b64b72ddecd8099f832ba345d0
```

(That body is the generic shape; it is used here only to show the computation. GitHub signs its own
payloads.) GitHub's own documented vector, *verified 2026-09-30*
(<https://docs.github.com/en/webhooks/using-webhooks/validating-webhook-deliveries>): secret `It's a Secret to Everybody`,
payload `Hello, World!` (no newline) gives
`sha256=757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17`. Both are unit tests of `signature.rs`.

### Events accepted

Only the events below, and only with `action` = `completed`, become a report. Every field is read
from the payload; nothing else is trusted.

| `X-GitHub-Event` | Read | Becomes |
|---|---|---|
| `check_run` | `check_run.head_sha`, `check_run.check_suite.head_branch`, `check_run.conclusion`, `check_run.name`, `check_run.html_url`, `check_run.output.summary`, `check_run.id`, `check_run.completed_at`, `check_run.pull_requests[].head.repo`, `repository.html_url` | a report named by the check's name |
| `workflow_run` | `workflow_run.head_sha`, `workflow_run.head_branch`, `workflow_run.conclusion`, `workflow_run.name`, `workflow_run.html_url`, `workflow_run.id`, `workflow_run.run_attempt`, `workflow_run.updated_at`, `workflow_run.head_repository`, `repository.html_url` | a report named by the workflow's name |

Both normalise to the same report as the generic body: `repository` from
`repository.html_url`, `sha` from `head_sha`, `branch` from `head_branch`, then `name`,
`conclusion`, `url`, `summary`. Conclusions use the closed list above; a value outside it (or a
missing one) counts as `failure`, so an unknown outcome never passes. As built:

| Member | `check_run` | `workflow_run` |
|---|---|---|
| `name` | `name` (required, cut to 256 bytes) | `name`; **a run whose name is `null` or blank is acknowledged (`202`) and not stored** |
| `branch` | `check_suite.head_branch` | `head_branch` |
| `url` | `html_url`, if `http(s)` (stored as parsed) | `html_url`, if `http(s)` (stored as parsed) |
| `summary` | `output.summary`, cut to 16 KiB, absent when blank | none |
| idempotency key | `check_run:<id>:<completed_at>` | `workflow_run:<id>:<run_attempt>` |
| dated by | `completed_at` | `updated_at` |

**`check_suite` is not accepted** (it is `202`, not stored): it names an app, not a check, so it cannot be told from the
next suite of the same app, and "the app" is not what a gate names.

**The idempotency key is made of the signed body**, not of `X-GitHub-Delivery` (which GitHub changes on a redelivery
and which anyone can change on a captured request): a redelivery, or a replay under any id, is the same report and is
stored once. A different check run, or the same run completing again later, is another.

**A report must be dated within `WEBHOOK_GITHUB_MAX_AGE_SECS`** (default 86400, at least 1) of the orchestrator's clock:
an event whose signed `completed_at` (`updated_at` for a workflow run) is older is acknowledged (`202`) and not stored,
so a captured delivery is not replayable for ever. A missing or unreadable date is a `400`.

**A report of a fork's code is acknowledged (`202`) and not stored.** A `workflow_run` whose `head_repository` is not
the `repository` (by id, or by full name when there is no id) or has no `head_repository`, and a `check_run` any of whose
`pull_requests[].head.repo` is not the `repository`, ran code the repository does not hold, under a workflow or check
name the fork chose. Its `head_sha` is not a commit the agent pushed to this repository.

`startup_failure`, which GitHub can report for a workflow run that could not start, is kept as its own conclusion (it
fails); any other value outside the list, and `null`, is `failure`. `X-GitHub-Event` is read after the signature is
good: a missing event is `400`. Only `X-Hub-Signature-256` decides `401`. An event this page does not list is `202`
whatever its body (it is not parsed).

### Response codes

| Code | When | Stored? |
|---|---|---|
| `202 Accepted` | A `check_run` or `workflow_run` with `action` = `completed`, validly signed. Also a repeat of the same report, and every event or action that is not stored: another action, another event (`check_suite` included), an unnamed workflow, a fork's run, an event older than the maximum age (those are acknowledged so GitHub does not retry or flag them) | Only the first kind, once |
| `204 No Content` | `ping` (sent when the webhook is created), validly signed. Not parsed | No |
| `401 Unauthorized` | `X-Hub-Signature-256` missing, or matching no configured secret | No |
| `408 Request Timeout` | The request did not arrive within 10 seconds | No |
| `413 Content Too Large` | The body is over 5 MiB | No |
| `400 Bad Request` | Validly signed, but no `X-GitHub-Event`; or an accepted event that is not JSON, has no `action`, or lacks a member it is read from (`repository.html_url`, the commit, the check's name, the run's id, its date). An RFC 9457 problem | No |

GitHub expects a `2xx` within 10 seconds; the route stores the report and answers, and the worker
does the rest, so a busy orchestrator does not turn into failed deliveries.

### Verified and unverified (2026-09-30)

- *Verified*: `X-Hub-Signature-256` is `sha256=` plus the hex HMAC-SHA-256 of the raw payload,
  compared in constant time. <https://docs.github.com/en/webhooks/using-webhooks/validating-webhook-deliveries>
- *Verified*: the headers `X-GitHub-Event` and `X-GitHub-Delivery`; payloads are capped at 25 MB;
  the events and their actions. <https://docs.github.com/en/webhooks/webhook-events-and-payloads>
- *Verified*: a receiver should answer with a `2xx` within 10 seconds.
  <https://docs.github.com/en/webhooks/using-webhooks/best-practices-for-using-webhooks>
- *Verified*: the check-run `conclusion` values are `success`, `failure`, `neutral`, `cancelled`,
  `skipped`, `timed_out`, `action_required`, `stale`. <https://docs.github.com/en/rest/checks/runs>
- *Verified in the REST schemas* (check suites, workflow runs): `head_sha`, `head_branch`,
  `conclusion`, `repository.html_url`.
- *Verified 2026-09-30* (the REST page for workflow runs, <https://docs.github.com/en/rest/actions/workflow-runs>):
  `html_url`, `head_sha` and `head_branch` (string or null), `name` (string or null) and `conclusion` (string or null) of
  a workflow run; it lists no values for `conclusion`, and `startup_failure` appears nowhere on it.
- *Verified 2026-09-30* (<https://docs.github.com/en/webhooks/webhook-events-and-payloads>): the `ping` payload has
  `zen`, `hook_id` and `hook`; the `workflow_run` payload has `workflow` and `workflow_run`. The same page names
  `check_suite` and `check_run` as objects and documents **none of their members**.
- *Unverified*: that the webhook payloads carry the members read above identically to the REST schemas, for both
  events (`check_run.output.summary`, `check_run.check_suite.head_branch`, `check_run.completed_at`,
  `check_run.pull_requests[].head.repo`, `workflow_run.head_repository` and `workflow_run.run_attempt` are not on any
  page read), that GitHub sends `startup_failure`, and the `null`s the fixtures assume. A `workflow_run` with no
  `head_repository` is ignored, so a payload that lacks it makes the route silent rather than wrong. **Slice 9 could not record real
  deliveries**: the fixtures in `orchestrator/crates/surface-webhook/testdata/github` are *synthetic*, written by hand
  after the documented schemas (their README says so). Recording a few (GitHub's "Recent Deliveries" shows the payload)
  and replacing the files is the check that settles this; the route's tests then say what differs.
