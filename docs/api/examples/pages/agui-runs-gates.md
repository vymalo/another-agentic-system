# AG-UI streams: run responses for gates, forks and sends

Part of [run responses](agui-runs.md).

| File | POSTs | Ends in |
|---|---|---|
| `run-verify-green` | `verify-red-once fix the login` with `forwardedProps["vymalo.gate"] = {"require": ["agent-checks"]}`: one response for two attempts | success, `job.attempt` 2 |
| `run-verify-red` | `verify-red fix the login`, same gate | `RUN_ERROR` `checks_failed` |
| `run-verify-verifier-green` | `verify-reviewed fix the login`; `plain` requires the verifier in its own entry, so the run asks for nothing: one response for two attempts and verifications | success, `job.attempt` 2 |
| `run-verify-verifier-red` | the same, a verifier that never passes | `RUN_ERROR` `checks_failed` |
| `run-fork` | `echo one`, a fork (`POST /api/threads/{id}/fork {after}`), then one POST on the fork with `msg-1` (the copy's) and `msg-2` `echo two`: job 2, every snapshot has `forkedFrom` | success |
| `run-steer` | `steerable refactor the parser`, then while it works a POST `msg-2` with `forwardedProps["vymalo.send"] = "steer"` (ADR 0036): two responses, the first ending at the message (`SUBAGENT_FINISHED` suspended, `RUN_FINISHED` success), the second (`run-2`) ending with the one job | success, success |
| `run-stop-and-send` | `slow refactor the parser`, then `msg-2` with `vymalo.send = "interrupt"`: the first ends at the message; the second shows the cancelled task, the job boundary and all of job 2 | success, success |
