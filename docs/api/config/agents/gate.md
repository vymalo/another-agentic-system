# Every key: gate

The deployment's layer of the verification gate ([ADR 0018](../../../architecture/09-architecture-decisions.md)). It has the member names of an agent entry's `gate` in the agents file, plus the keys only a deployment has.

| Key | Type, default | Replaces |
|---|---|---|
| `gate.require` | list of `ci`, `agent-checks`, `verifier`; `[]` | `ORCH_GATE` |
| `gate.maxAttempts` | 1 to the cap, `3` | `ORCH_MAX_ATTEMPTS` |
| `gate.maxAttemptsCap` | 1 to 100, `10` | `ORCH_MAX_ATTEMPTS_CAP` |
| `gate.verifier` | an agent id, none | `ORCH_VERIFIER` |
| `gate.verifierTimeoutSecs` | ≥ 1, `1800` | `ORCH_VERIFIER_TIMEOUT_SECS` |
| `gate.verifierWatchSecs` | ≥ 1, `5` | `ORCH_VERIFIER_WATCH_SECS` |
| `gate.ci.required` | list of check names, `[]` | `ORCH_CI_REQUIRED` |
| `gate.ci.timeoutSecs` | ≥ 1, `3600` | `ORCH_CI_TIMEOUT_SECS` |
