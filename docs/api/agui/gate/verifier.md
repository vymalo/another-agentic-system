# The verifier as a subagent

When the gate requires the verifier, the orchestrator asks another configured agent to review the commit the worker pushed. The consumer sees that agent as a subagent of its own, named after it, for as long as its verdict is awaited.

![States of the verifier's subagent](gate-verifier.svg)

- **Id and name.** `sub-verify-<verification>` (the job's verification counter, unique per job), so two verifications of one attempt have two subagents. The name is the verifier's agent id (the gate's `verifier`); `metadata["vymalo.actor"]` is an agent actor of that name.
- **Not the worker.** The verifier's words never appear as the worker's text, status or artifacts: the orchestrator reads its stream and keeps only the verdict. `SUBAGENT_FINISHED` carries `result: {passed: true|false}`. A finding is not a failure of the subagent, so a verdict is never a `SUBAGENT_ERROR`.
- **Verdict.** The `vymalo.check` card with `source: "verifier"`; `findings` are the verifier's words, untrusted, at most 20 items and 16 KiB, rendered as text.
- **A client that joins** while the verifier is out gets its `SUBAGENT_STARTED` in the preamble (after the worker's, if open).

