# Webhooks: which reports count, and reading a request

**Nothing counts unless the gate names it.** A gate that requires `ci` must name at least one check in `ci.required`. That is the check's name for GitHub's `check_run`, the workflow's name for `workflow_run`, and the `name` of a generic report. The orchestrator does not start (exit 78) with a deployment or agent entry that requires `ci` without names (`ORCH_CI_REQUIRED` names them for the deployment). A per-thread request that adds `ci` over a policy with no names is a `400`. Only a named check decides. Every other report is a card.

A process that mounts neither webhook surface refuses `ci` in every layer and per thread: "no CI webhook surface is mounted (ORCH_SURFACES)".

**Reading a request is bounded.** The body is read incrementally up to the route's limit, never sized from the declared `Content-Length`. The whole request must arrive within 10 seconds (`408`, nothing stored). Refusals are logged once per 30 seconds per route at `warn`, with the number held back; others at `debug`.

A failed report sends the job back to the agent with the report's `name`, `conclusion`, `url` and `summary` as findings, until attempts are spent. Every report gets a card of its own, which never replaces another ([`agui.md`](../agui/verification-the-gate/ci-results-vymaloci.md#ci-results-vymaloci)). The gate's verdict is the `vymalo.check` card of source `ci`.
