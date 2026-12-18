# Questions: 11. In-process agents

Part of [questions (v1)](../questions-v1.md).

Adam can run inside the app instead of behind A2A. On the desktop the orchestrator embeds adam's engine through the `embedded` feature of `orch-agent-adam` ([#889](https://github.com/vymalo/another-agentic-system/pull/889)). A phone runs adam later, the same way.

There is no A2A hop, so the set and the answer pass as typed values of the crate `adam-questions`, never as data parts. Everything else is the same. The checks and codes are the same. So are the `questions_asked` and `questions_answered` log events. The interrupt to the app carries the set in `metadata["vymalo.questions"]` with the same `responseSchema`. The desktop and phone stepper is the cloud's, drawn from the same values.

The embedded adapter MUST:

1. map the engine's "needs input" that carries a question set to `questions_asked` and the interrupt;
2. hand the checked answer, as the crate's typed value, to the paused run, and record `questions_answered`;
3. start an explore helper as a child run on the same engine, under the tier section 9 gives its mode.

The phone's local loop has no orchestrator but keeps the same checks, outcomes and explore modes. See the [status](in-process-status.md).
