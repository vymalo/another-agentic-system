# AG-UI streams: gates, catalog and files

Part of [AG-UI streams](ag-ui-streams.md).

- **`verify-green` and `verify-red`** are the gate a viewer reads (ADR 0018, [`agui.md`](../../agui/verification-the-gate/verification-the-gate.md#verification-the-gate)). It is one run for all attempts.
  - `SUBAGENT_FINISHED` comes at each `completed`. `RUN_FINISHED` comes only when the job is done or out of attempts.
  - Every `STATE_SNAPSHOT` has the `job` (`attempt`, `maxAttempts`, `gate`, `sha`).
  - Each source in each verification of each attempt has a `vymalo.check` card (`check-<attempt>-<verification>-<source>`).
  - Then come `vymalo.rework` (`rework-<attempt>`) and the next attempt's subagent (`sub-<seq of the rework>`).
  - Commits are `<attempt as 40 hex digits>`. `expected/verify-green.json` ends `done`, attempt 2.
- **`verify-verifier-green` and `-red`** tell the same story with a verifier agent ([`agui.md`](../../agui/the-agent-s-checks-artifact/the-agents-checks-artifact-3.md#the-verifier-as-a-subagent)). The verifier is a subagent of its own (`sub-verify-<verification>`, named after the agent). The `pending` card of the `verifier` source starts it and its verdict ends it (`SUBAGENT_FINISHED` with `result: {"passed": …}`). The green one has four subagents (worker, verifier, worker, verifier).


More: [CI, catalog and files](agui-catalog-files.md).
