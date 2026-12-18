# Signed turns: the mark

Part of [signed turns (v1)](../signed-turns-v1.md). Follows [refusals](refusal-and-mark.md).

**The mark** is the closed member `signed` (proposed):

- `verified` when everything compared matches;
- `unverified` on any mismatch, on refused rows, and when an agent that listed the URI sent no rows;
- absent for an agent that does not list the URI.

The rows arrive with the final message, after the steps' `agent_step` events were logged ([steps](../steps-v1.md)). So the marks are recorded on the `agent_message`. `signed` is for the message (two-valued). A closed map from step id to `verified` or `unverified` covers that task's steps. They are projected as `vymalo.signed` on the AG-UI message and later on those steps.

The orchestrator never hides the text. What a client draws from the mark is the web's decision. A step output the agent shortened for the `steps/v1` bound is compared by its bounded prefix, so a difference beyond the bound is not detected.
