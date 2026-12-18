# AG-UI binding: Verification (the gate) (10 of 12)

[All parts](../verification-the-gate.md)

### What a build honours, and what a request may ask

The gate is configured in three layers, from the widest to the narrowest ([ADR 0018](../../../architecture/09-architecture-decisions.md)). First comes the deployment (`ORCH_GATE`, `ORCH_MAX_ATTEMPTS`, `ORCH_MAX_ATTEMPTS_CAP`, `ORCH_VERIFIER`). Then an agent's entry in `AGENTS_FILE` (`gate: {require, maxAttempts, verifier, ci}`). Last comes the run that creates the thread (`forwardedProps["vymalo.gate"]: {require?, maxAttempts?}`). A layer may **add sources, never remove one**. Its `require` is the whole list and must contain the one above's. The `ci.required` names add up. A resolved policy that requires `ci` must name at least one, or the layer is refused. A layer may set the attempts **anywhere within `1..=ORCH_MAX_ATTEMPTS_CAP`**, lower or higher than the layer above's. `ORCH_MAX_ATTEMPTS_CAP` is at most 100. The one removal allowed is the verifier's own entry leaving the `verifier` source out for itself. A run may not choose the verifier or the CI settings. Sources are spelled `agent-checks` in configuration and `agent_checks` in the API. A request accepts both, so the `gate` of `Thread.job` can be sent back as it is. The gate is fixed when the thread is created:
