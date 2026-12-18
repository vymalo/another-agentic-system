# Golden event transcripts: The event transcripts, part 2

Part 2 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `verify-green.events.json` | `verify-red-once`, on the fake agent and under a gate that requires the agent's own checks (the test world gives `plain` `gate: {require: [agent-checks]}`, like an `AGENTS_FILE` entry): the checks fail, `check_result` and `rework`, the agent goes again in a new task, the checks pass (ADR 0018) | `done`, attempt 2 of 3 |
| `verify-red.events.json` | `verify-red`, the same gate: three attempts whose checks all fail, two `rework`s, then the `error` and `thread_state: failed` | `failed`, `checks_failed` |
| `verify-verifier-green.events.json` | `verify-reviewed`, under a gate that requires a **verifier agent** (the test world gives `plain` `gate: {require: [verifier], verifier: reviewer}`, and `reviewer` is a fake verifier): the worker pushes and finishes, the verifier's `verdict` has findings (`check_result` pending then failed, `rework`), the worker goes again in a new task, the verifier passes it (ADR 0018, slice 10) | `done`, attempt 2 of 3 |

Next: [part 3](the-event-transcripts-3.md).
