# Webhooks: GitHub, not checked

Part of [webhooks: CI results](../webhooks.md), [the GitHub adapter](github-adapter-post-webhooks-github.md).

**Not checked:**

- that the webhook payloads carry the members read here identically to the REST schemas (`check_run.output.summary`, `check_run.check_suite.head_branch`, `check_run.completed_at`, `check_run.pull_requests[].head.repo`, `workflow_run.head_repository`, `workflow_run.run_attempt`);
- that GitHub sends `startup_failure`, and the `null`s the fixtures assume.

A `workflow_run` with no `head_repository` is ignored, so a payload that lacks it makes the route silent rather than wrong.

The fixtures in `orchestrator/crates/surface-webhook/testdata/github` are synthetic, written by hand from the documented schemas. Recording real deliveries (GitHub's "Recent Deliveries" shows the payload) and replacing the files settles this.
