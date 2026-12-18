# Gate policy

The gate is configured in three layers, widest to narrowest (ADR 0018):

1. Deployment: `ORCH_GATE`, `ORCH_MAX_ATTEMPTS`, `ORCH_MAX_ATTEMPTS_CAP`, `ORCH_VERIFIER`.
2. Agent entry in `AGENTS_FILE`: `gate: {require, maxAttempts, verifier, ci}`.
3. Run that creates the thread: `forwardedProps["vymalo.gate"]: {require?, maxAttempts?}`.

A layer may **add sources, never remove one**. Its `require` is the whole list and must contain the one above's. The `ci.required` names add up; a policy that requires `ci` must name at least one or the layer is refused. A layer may set the attempts **anywhere within `1..=ORCH_MAX_ATTEMPTS_CAP`**, lower or higher than the layer above. Only the verifier's own entry may leave out the `verifier` source, for itself. A run may not choose the verifier or the CI settings.

Sources are `agent-checks` in configuration and `agent_checks` in the API; a request accepts both.

## The `vymalo.gate` key

Read on every run. It may add sources and change attempts within the range. **400**, with the reason in `detail`, for a `require` that leaves out a source the layers above require, attempts outside the range, a source or setting this build cannot honour, `verifier` or `ci` per thread, an unknown member or a malformed value. Nothing is created. The gate is fixed in the thread's job.

On a run that continues a thread the member is checked the same way, then compared with the thread's gate: one that would change it is **409**; one that says what the thread has (either spelling), or none, is served.

[Sources this build honours](policy-sources.md).
