# Golden event transcripts: The event transcripts, part 3

Part 3 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `verify-verifier-red.events.json` | `verify-reviewed`, the same gate, a verifier that rejects every commit: three attempts, two `rework`s, then the `error` and `thread_state: failed` | `failed`, `checks_failed` |
| `ci.events.json` | `verify-ci` on the fake agent (it pushes a `branch` artifact and leaves the checking to CI), under a gate that requires CI (`plain` has `gate: {require: [ci]}`), with the test playing the CI system through `App::receive` and the inbox worker: a red `ci/build` for commit `…01` (`ci_result`, `check_result` failed, `rework`), the agent goes again and pushes `…02`, a green `ci/build` for it (ADR 0017) | `done`, attempt 2 of 3 |
| `a2ui.events.json` | `ui`, on an agent whose card lists the A2UI v1.0 extension: a surface in two artifacts (`ui_surface` twice), the question, then the user's action through the AG-UI run route (`ui_action`) and the answer | `done` |

Next: [part 4](the-event-transcripts-4.md).
