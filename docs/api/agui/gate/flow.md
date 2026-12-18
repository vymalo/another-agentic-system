# Gate flow and states

![A failed first attempt, a rework, a passed second attempt](gate-sequence.svg)

![States of a gated thread](gate-states.svg)

- **The run stays open** while the thread is `queued`, `working` or `verifying`, so a client reading to the terminal event sees the whole job. Treating `SUBAGENT_FINISHED` as the end of the work is wrong under a gate; the reference client ends on `RUN_FINISHED`.
- **`verifying`** is projected from the agent's `completed` on a gated thread; the log has no `thread_state` for it. An agent that pushed nothing (no `branch` artifact, none refused, no earlier attempt's commit) gave an answer: the gate does not apply, the thread is `done` at once, with no `verifying` and no card.
- **`vymalo.rework`** is the orchestrator telling the agent to try again. The delegation is a **new A2A task in the same context** (the first is completed); the core writes the prompt (`verify.rs`).
- **A hold** (CI or the verifier did not answer in time, or the verifier was unreachable: `error{retryable:true}` then `thread_state{blocked}` while verifying) projects as any blocked thread: the `vymalo.error` activity, then `RUN_FINISHED` with an `interrupt` outcome (id `int-<seq of the thread_state>`, reason `input_required`, the error as message) that the user answers with a message or a `resume`. It is not `delivery_failed`.
- **Running out of attempts** is `RUN_ERROR` with `code: "checks_failed"`; the message names the source and the last findings. It is not `agent_failed`: the work did not pass.
- **`job.sha`** is the commit the agent pushed (its last `branch` artifact of the attempt), as `Thread.job.sha`; a check's own `commit` is not used for it.
