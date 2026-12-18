# Event transcripts: gates and surfaces

Part of [golden event transcripts](../README.md).

| File | Script | Ends in |
|---|---|---|
| `verify-green.events.json` | `verify-red-once` under a gate requiring the agent's own checks (`plain` has `gate: {require: [agent-checks]}`): checks fail (`check_result`, `rework`), the agent goes again in a new task, passes (ADR 0018) | `done`, attempt 2 of 3 |
| `verify-red.events.json` | `verify-red`, same gate: three failing attempts, two `rework`s, then `error` and `thread_state: failed` | `failed`, `checks_failed` |
| `verify-verifier-green.events.json` | `verify-reviewed` under a gate requiring a verifier (`gate: {require: [verifier], verifier: reviewer}`, a fake): the worker pushes, the verifier's `verdict` has findings (`check_result` pending then failed, `rework`), the worker goes again, the verifier passes it (ADR 0018, slice 10) | `done`, attempt 2 of 3 |
| `verify-verifier-red.events.json` | the same gate, a verifier that rejects every commit: three attempts, two `rework`s, `error`, `thread_state: failed` | `failed`, `checks_failed` |
| `ci.events.json` | `verify-ci` (pushes a `branch` artifact, leaves checking to CI) under `gate: {require: [ci]}`, the test playing CI through `App::receive`: red `ci/build` for `…01` (`ci_result`, `check_result`, `rework`), the agent pushes `…02`, green `ci/build` (ADR 0017) | `done`, attempt 2 of 3 |

More: [A2UI surfaces](transcripts-surfaces.md).
