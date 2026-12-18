# Frames: the verifier

| Log event | Context | Frames |
|---|---|---|
| `check_result{source:"verifier", status:"pending"}` | the verifier is asked, right after the `completed` that started the verification | `SUBAGENT_STARTED{subagentRunId:"sub-verify-<verification>", name:<the verifier's agent id>}` (`metadata["vymalo.actor"]` an agent actor) → the `vymalo.check` snapshot (pending) |
| `check_result{source:"verifier", status:"passed"\|"failed"}` | the verdict | The `vymalo.check` snapshot (same id, `replace:true`) → `SUBAGENT_FINISHED{subagentRunId:"sub-verify-<verification>", result:{passed}}` |
| A verification that ends without a verdict: `rework` (another source failed the round), a `user_message` or `ui_action` (abandoned), `thread_state{cancelled}`, `done`/`failed`, or `thread_state{blocked}` after `error{retryable:true}` when CI is also required | the verifier's subagent is still open | `SUBAGENT_FINISHED{subagentRunId:"sub-verify-<verification>", result:{status:"canceled"}}`, before the frames of the event that ended it |
| `thread_state{blocked}` after `error{retryable:true}` (a timeout, or a verifier that could not be used) | the verifier's subagent is open and the gate does not require CI, so the hold can only be the verifier's | `SUBAGENT_ERROR{subagentRunId:"sub-verify-<verification>", message:<the error's>, code:"verifier_failed"}`, before the interrupt that closes the run |
