# Steer: security, conformance and checks

## Security

A steered message is the person's own text, as trusted as the one that started the job. Its thread-tools token is minted for this message, one thread and one caller. An agent MUST NOT treat activation as authority for anything the person's messages could not do. The orchestrator steers only the thread's current task, only for a person with `thread.write` ([ADR 0033](../../architecture/09-architecture-decisions.md)), never a verifier's or an asked agent's task.

## Conformance

The `FakeAgent` word `steerable` plays the agent side; the adam-rs pull request tests the real one. Activated, a message for a working task is delivered and read at the next step. Not activated, it is refused. A terminal task refuses. The same `messageId` twice is read once. An HTTP round trip's first event is the working task. A message arriving during the final answer is answered, not dropped.

## Verified against the A2A specification

*Verified 2026-10-02* ([specification](https://a2a-protocol.org/latest/specification/)): a message to a terminal task gets `UnsupportedOperationError`. A message to a `working` task is **not defined**. A stream that returns a task "MUST begin with the Task object". Agents "may utilize the `messageId` to detect duplicate messages". Extensions are activated by the `A2A-Extensions` header and `message.extensions`.

*Unverified:* that adam-rs keeps "never lost" for a message arriving during its final model call (its pull request tests it).
