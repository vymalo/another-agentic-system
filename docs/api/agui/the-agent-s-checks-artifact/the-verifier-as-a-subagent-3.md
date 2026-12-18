# AG-UI binding: The agent's checks artifact (5 of 14)

[All parts](../the-agent-s-checks-artifact.md)

- **Id and name.** The id is `sub-verify-<verification>` (the job's verification counter, which is unique per job), so
  every replica and every replay says the same, and two verifications of one attempt have two subagents. The name is the
  verifier's agent id (the gate's `verifier`), and `metadata["vymalo.actor"]` is an agent actor of that name.

- **Not the worker.** The verifier's own words never appear as the worker's text, status or artifacts: the orchestrator
  reads its stream and keeps only the verdict. Its `SUBAGENT_FINISHED` carries `result: {passed: true|false}`; a finding
  is a finding, not a failure of the subagent, so a verdict is never a `SUBAGENT_ERROR`; a verifier that could not be used
  or was too slow is (see *Unavailable*).

- **Abandoned** covers everything that ends a verification before its verdict: the subagent ends with
  `result: {status: "canceled"}` (the same spelling as a cancelled worker), in the same response as the event that ended
  it. When CI is a required source too, a hold (a timeout, a failure) ends it this way as well, and the interrupt that
  closes the run says why: the log cannot tell which of the two sources the hold was about.
