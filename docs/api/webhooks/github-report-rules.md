# Webhooks: rules for a GitHub report

Part of [webhooks: CI results](../webhooks.md), [the GitHub adapter](github-adapter-post-webhooks-github.md).

**The idempotency key comes from the signed body**, not from `X-GitHub-Delivery`. GitHub keeps that header on a redelivery, but it is not signed, so anyone can change it on a captured request. A redelivery, or a replay under any id, is the same report and is stored once. A different check run, or the same run completing again later, is another.

**A report must be dated within `WEBHOOK_GITHUB_MAX_AGE_SECS`** (default 86400, at least 1) of the orchestrator's clock. An older event is acknowledged (`202`) and not stored. The date is the signed `completed_at`, or `updated_at` for a workflow run. A captured delivery is not replayable for ever. A missing or unreadable date is `400`.

**A report of a fork's code is acknowledged (`202`) and not stored.**

- A `workflow_run` whose `head_repository` is not the `repository` (by id, or by full name when there is no id), or has none.
- A `check_run` any of whose `pull_requests[].head.repo` is not the `repository`.

Such a run used code the repository does not hold, under a name the fork chose. Its `head_sha` is not a commit the agent pushed to this repository.

`X-GitHub-Event` is read after the signature is good, and a missing event is `400`. Only `X-Hub-Signature-256` decides `401`. An event this page does not list is `202` whatever its body, and is not parsed.
