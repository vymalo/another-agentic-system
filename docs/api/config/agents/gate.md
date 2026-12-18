# The orchestrator's configuration file: agents (3 of 15)

[All parts](../agents.md)

### `gate`

The deployment's layer of the verification gate ([ADR 0018](../../../architecture/09-architecture-decisions.md)),
with the same member names as an agent entry's `gate` in the agents file, plus the keys only a deployment has.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `gate.require` | list of `ci`, `agent-checks`, `verifier`; `[]` | `ORCH_GATE` | now |
| `gate.maxAttempts` | 1 to the cap, `3` | `ORCH_MAX_ATTEMPTS` | now |
| `gate.maxAttemptsCap` | 1 to 100, `10` | `ORCH_MAX_ATTEMPTS_CAP` | now |
| `gate.verifier` | an agent id, none | `ORCH_VERIFIER` | now |
| `gate.verifierTimeoutSecs` | ≥ 1, `1800` | `ORCH_VERIFIER_TIMEOUT_SECS` | now |
| `gate.verifierWatchSecs` | ≥ 1, `5` | `ORCH_VERIFIER_WATCH_SECS` | now |
| `gate.ci.required` | list of check names, `[]` | `ORCH_CI_REQUIRED` | now |
| `gate.ci.timeoutSecs` | ≥ 1, `3600` | `ORCH_CI_TIMEOUT_SECS` | now |
