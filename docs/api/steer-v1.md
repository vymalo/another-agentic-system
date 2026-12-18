# A2A extension: steer (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/steer/v1`
- **Status:** ✅ built · The orchestrator's side is the `steer` outbox row, the adapter that activates the extension, and the fallback. The adam-rs side is [another-adam-rs#75](https://github.com/vymalo/another-adam-rs/pull/75).
- **Decided in:** [ADR 0036](../architecture/09-architecture-decisions.md); the optional-extension pattern is [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** the orchestrator. **Used by:** agents that can read a message while a task runs (adam-coder and `adam-agent` first).

## Purpose

A person sees an agent going the wrong way and writes "you were wrong since line 1". The A2A specification does not say what an agent does with a message for a `working` task, and a terminal task refuses every message. This extension promises: **a message that names a running task is added to that task's input, and the agent reads it at its next step.**

The orchestrator uses it for **Send** while a job runs. **Stop & send** is plain A2A (`CancelTask`, then a new task referencing the cancelled one).

An agent whose card does not list the extension is unchanged: the orchestrator keeps the message and sends it after the turn ([ADR 0036](../architecture/09-architecture-decisions.md)).

## More

- [The card and activation](steer-v1/activation.md)
- [The message](steer-v1/message.md) and [what the agent does](steer-v1/agent.md)
- [Refusals](steer-v1/refusals.md); [security, conformance, checks](steer-v1/security.md)
