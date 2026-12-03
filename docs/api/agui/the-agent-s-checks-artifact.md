# AG-UI binding: The agent's checks artifact

This page is part of [AG-UI binding](../agui.md).

## Verification (the gate) (continued)

### The agent's `checks` artifact

The contract the gate reads (`orch_core::recognise_artifact`, ADR 0018). An artifact named `checks` whose data part is a
JSON object:

| Field | |
|---|---|
| `passed` | boolean, required |
| `commit` | the full 40-hex commit the checks ran on, required; they count only when it is the pushed commit (a `branch` artifact) |
| `summary` | one line, optional |
| `findings` | the failing checks, optional. Each is a string, or an object (the coder writes `{check, message}`) |
| `base_commit` | optional full commit hash: the base the failing checks were re-run on, for the note |
| `preexisting` | optional boolean: `true` marks **every** finding of the report as pre-existing (the coder's shape: one command, re-run on the base, fails there too) |

A finding object may carry **`preexisting: true`** (a boolean, exactly) and `base_commit`: the check was re-run on the base
commit of the pushed work (the commit the branch was cut from) and fails there too, so this work did not cause it
([ADR 0018, 2026-10-07](../../architecture/09-architecture-decisions.md)).
What the gate does with it:

| The report | The `agent_checks` result |
|---|---|
| `passed: true` | passed, as before |
| `passed: false`, every finding marked `preexisting: true`, or the report itself marked `preexisting: true` | **passed**, with a `summary` that says which: `<the agent's summary> - failing on the base commit <12 hex> too, so not caused by this work: `yarn check`, ...`; no findings, no rework |
| `passed: false`, some findings marked and some not | failed; the findings are the unmarked ones, then one that names the marked ones as failing on the base too (`leave those`) |
| `passed: false`, nothing marked, or a finding with `preexisting` of another type (`"true"`, `1`) | failed, as before: an agent that says nothing about the base is held to its checks |

A report from an agent that does not know the field (no `preexisting` anywhere) is read exactly as before. More than 20
marked findings are counted ("and N more"), not listed. The mark is the agent's word: like the rest of the agent's checks it is
the agent vouching for itself (the verifier and CI, when required, look at the commit independently). The checks of an
agent that pushed nothing are not read at all: a job with no pushed commit is an answer.

*Unverified (2026-10-07):* that adam-rs's coder writes `preexisting` and `base_commit` this way; the contract above is this
repository's side, written against the description of the change to the coder's `checks` artifact that is in progress.
*Verified 2026-10-08* (adam-rs `bin/adam-coder/src/tools/checks.rs` at `8e1133d`, `ChecksReport`): the coder marks the **report**,
not a finding: `preexisting: true` and `base_commit` beside `passed: false`, its findings strings. The gate reads that mark too
since 2026-10-08 ([ADR 0018](../../architecture/09-architecture-decisions.md)); a report
marked with anything but the boolean `true` is not marked.

### The verifier as a subagent

*Built 2026-09-30 (MVP slice 10).* When the gate requires the verifier, the orchestrator asks another configured agent
to review the commit the worker pushed. The consumer sees that agent as a subagent of its own, named after it, for exactly
as long as its verdict is awaited:

```mermaid
sequenceDiagram
  accTitle: Interaction: the verifier as a subagent
  participant O as Orchestrator
  participant V as Verifier agent (A2A)
  participant U as AG-UI consumer
  O-->>U: SUBAGENT_FINISHED (the worker), STATE_SNAPSHOT verifying
  O-->>U: SUBAGENT_STARTED sub-verify-1 reviewer, ACTIVITY_SNAPSHOT vymalo.check check-1-1-verifier (pending)
  O->>V: the review request, in a context of its own
  V-->>O: artifact verdict, then completed
  O-->>U: ACTIVITY_SNAPSHOT vymalo.check check-1-1-verifier (failed, findings)
  O-->>U: SUBAGENT_FINISHED sub-verify-1 (result passed false)
  O-->>U: ACTIVITY_SNAPSHOT vymalo.rework rework-2, SUBAGENT_STARTED (the worker, attempt 2)
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: the verifier as a subagent
  [*] --> Out: the pending vymalo.check of the verifier source (SUBAGENT_STARTED)
  Out --> Answered: a verdict, passed or failed (SUBAGENT_FINISHED with result passed)
  Out --> Abandoned: another source failed the round, the user wrote, the thread was cancelled (SUBAGENT_FINISHED with result status canceled)
  Out --> Unavailable: the thread was held and only the verifier can have caused it (SUBAGENT_ERROR verifier_failed)
  Answered --> [*]
  Abandoned --> [*]
  Unavailable --> [*]
```

- **Id and name.** The id is `sub-verify-<verification>` (the job's verification counter, which is unique per job), so
  every replica and every replay says the same, and two verifications of one attempt have two subagents. The name is the
  verifier's agent id (the gate's `verifier`), and `metadata["vymalo.actor"]` is an agent actor of that name.
- **Not the worker.** The verifier's own words never appear as the worker's text, status or artifacts: the orchestrator
  reads its stream and keeps only the verdict. Its `SUBAGENT_FINISHED` carries `result: {passed: true|false}`; a finding
  is a finding, not a failure of the subagent, so a verdict is never a `SUBAGENT_ERROR`; a verifier that could not be used
  or was too slow is (see *Unavailable*).
- **Abandoned** covers everything that ends a verification before its verdict: the subagent ends with
  `result: {status: "canceled"}` (the same spelling as a cancelled worker), in the same response as the event that ended
  it. When CI is a required source too, a hold (a timeout, a failure) ends it this way as well, and the interrupt that
  closes the run says why: the log cannot tell which of the two sources the hold was about.
- **Unavailable.** With no CI required, a thread that is held while the verifier is out was held for the verifier: it
  failed, refused the request, asked for input nobody can give, or did not answer in time. The subagent ends with
  `SUBAGENT_ERROR` (`code: "verifier_failed"`, the hold's message), before the interrupt that asks the user what to do.
- **A client that joins** while the verifier is out gets its `SUBAGENT_STARTED` in the preamble (after the worker's, if it
  is open), so the `SUBAGENT_FINISHED` that follows closes something the client knows.
- **The verdict** is the `vymalo.check` card with `source: "verifier"`; `findings` are the verifier's words, untrusted,
  capped at 20 items and 16 KiB, and rendered as text.

The goldens [`verify-verifier-green`](../examples/agui/verify-verifier-green.agui.json) (findings once, then green: attempt
2 of 3, four subagents) and [`verify-verifier-red`](../examples/agui/verify-verifier-red.agui.json) (three attempts, then
`checks_failed`), with their `run-` and `connect-` variants, are this section as streams; the reference client reads all of
them in CI.

Example run input, three attempts lowered to two:

```json
{"threadId": "…", "runId": "…", "messages": [{"id": "…", "role": "user", "content": "fix the login"}],
 "forwardedProps": {"vymalo.gate": {"require": ["agent-checks"], "maxAttempts": 2}}}
```

The goldens [`examples/agui/verify-green.agui.json`](../examples/agui/verify-green.agui.json) (red once, sent back, green:
attempt 2 of 3) and [`verify-red.agui.json`](../examples/agui/verify-red.agui.json) (three attempts, then `checks_failed`)
are this section as streams, with the `run-` and `connect-` variants of the other goldens; the reference client reads
all of them in CI.

## Nested steps

*Built 2026-10-01 (MVP slice 5).* An agent's work has a shape (the agent, a sub-agent it delegated to, their
commands), and the log keeps it as `agent_step` events that carry their **path**, the chain of step ids a step runs
under ([ADR 0025](../../architecture/09-architecture-decisions.md); how an agent reports them is
[`steps-v1.md`](../steps-v1.md)). The projection shows the tree with what AG-UI 1.0 already has: a **sub-agent step is a
subagent** of the run, nested under the one it runs in (`SUBAGENT_STARTED.parentSubagentRunId`), and **every step is an
activity**, `vymalo.step`, attributed to the subagent that encloses it. A client that knows nothing of steps still gets
subagents the protocol defines; one that does draws the tree from the activities' `path`.

```mermaid
sequenceDiagram
  accTitle: Interaction: nested steps
  participant L as Event log
  participant P as Projection
  participant C as AG-UI consumer
  L->>P: agent_step start OpenCode (subagent), path []
  P-->>C: SUBAGENT_STARTED sub-step-3 (in sub-2), ACTIVITY_SNAPSHOT step-3 (@sub-2)
  L->>P: agent_step start npm test (command), path [OpenCode]
  P-->>C: ACTIVITY_SNAPSHOT step-4 (@sub-step-3)
  L->>P: agent_step end npm test, failed, "1 failed"
  P-->>C: ACTIVITY_SNAPSHOT step-4 (failed): the run goes on
  L->>P: agent_step end OpenCode, completed
  P-->>C: ACTIVITY_SNAPSHOT step-3 (completed), SUBAGENT_FINISHED sub-step-3
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: nested steps
  [*] --> Open: start of a sub-agent step (SUBAGENT_STARTED, the activity)
  Open --> Open: update (the activity again)
  Open --> Ended: end completed (SUBAGENT_FINISHED), failed (SUBAGENT_ERROR step_failed), canceled (SUBAGENT_FINISHED canceled)
  Open --> Canceled: the invocation closes first (the activity says canceled, SUBAGENT_FINISHED canceled)
  Open --> Suspended: the invocation suspends (SUBAGENT_FINISHED suspended); its later events only say its activity again
  Suspended --> Ended: the end arrives in a later run (the activity only)
  Suspended --> Canceled: the invocation closes for good (the activity says canceled)
  Ended --> [*]
  Canceled --> [*]
```

| Log event | Frames |
|---|---|
| `agent_step{phase:start, kind:subagent}` | `SUBAGENT_STARTED{subagentRunId:"sub-step-<seq>", name:label, parentSubagentRunId:<enclosing>, metadata:{"vymalo.actor"}}` → the step's `vymalo.step` snapshot (attributed to the **enclosing** subagent: it is the step of the one that runs it) |
| `agent_step{start}` of another kind; any `update` | The `vymalo.step` snapshot, `replace:true`, the same `messageId` for every event of the step. Its children carry the step's own `subagentRunId` |
| `agent_step{end, completed}` of a sub-agent step | The snapshot → every open step subagent that runs under it, **deepest first**, `SUBAGENT_FINISHED{result:{status:"canceled"}}` → `SUBAGENT_FINISHED{subagentRunId}` |
| `agent_step{end, failed}` of a sub-agent step | The snapshot → the descendants as above → `SUBAGENT_ERROR{message: detail ?? "<label> failed", code:"step_failed"}`. The run goes on |
| `agent_step{end, canceled}` of a sub-agent step | The snapshot → the descendants → `SUBAGENT_FINISHED{result:{status:"canceled"}}` |
| A failed `tool` or `command` step | The snapshot only (state `failed`): the run goes on |
| The agent's invocation closes while steps have not ended (`completed`, `failed`, `canceled`, a delivery failure) | Deepest first, each step the snapshot with `state:"canceled"` (no spinner stays) and, for a sub-agent step, `SUBAGENT_FINISHED{result:{status:"canceled"}}`, then the invocation's own closing frames. The core forgot them when the task ended |
| The invocation suspends (`input_required`, `auth_required`) | Each open step subagent, deepest first, `SUBAGENT_FINISHED{outcome:{type:"suspended"}}` (**no** `interruptIds`: the interrupt is the invocation's), then the invocation's. Steps that are not subagents have nothing to suspend. When the run resumes, the step subagents are **not** started again: what the steps say next only says their activities again, attributed to the invocation |
| `job_started`, or a user message that starts the next job | The projection forgets every step |

- **The enclosing subagent** of a step is the nearest ancestor in its `path` whose subagent is open, else the agent's
  invocation. A sub-agent step's `parentSubagentRunId` is its enclosing subagent when it starts (and is said again to a
  client that joins while it is open).
- **Ids.** A step's activity is `step-<seq of its first event>` and its subagent `sub-step-<seq>`; a retry (a step that
  starts again after its end) is a new run of the step with its own seq. Subagent ids are never reused within a run.
- **A client that joins** (a connect stream with a cursor inside an open run) gets, after the invocation's
  `SUBAGENT_STARTED`, a `SUBAGENT_STARTED` for every open step subagent, parents first, so what follows closes only things
  it knows. Step subagents that were suspended are not in the preamble.
- **Nesting stays whole**: a subagent never ends while one that runs in it is open, and nothing is open when a run ends
  (the property tests check it over random logs, including suspension and resume).
- **Attribution.** `metadata["vymalo.actor"]` on a step's frames is the actor that reported it: the agent, or, for a step
  the orchestrator reports itself (a relayed tool call, an agent it asked), the actor it names.
- **Untrusted text.** `label` and `detail` come from an agent. The core cuts them (200 and 1000 characters) and drops
  control characters; a client draws them as text.
- **Input and output** ([ADR 0030](../../architecture/09-architecture-decisions.md),
  [`steps-v1.md`](../steps-v1/3-the-report.md#input-and-output)). The `vymalo.step` content gains `input` (an object, with the start),
  `output` (`{text, truncated?, bytes?, error?}`, with the end) and `ioDropped`, **as logged**: the snapshot of an event says
  the step as it stands, so the snapshot of the end carries the input that came with the start as well as the output. They
  are additive: a client that ignores them draws the step as before. A step's `input` and `output` are untrusted text,
  already cut and redacted by the core; a client draws them as text and does not parse `output.text`.
- **The goldens** [`steps`](../examples/agui/steps.agui.json) (a sub-agent step with a command that fails, and the sub-agent
  completing) and [`steps-ask`](../examples/agui/steps-ask.agui.json) (a step waiting when the agent asks: the step subagent
  suspends with the invocation, and its end is said in the next run) are this section as streams; the reference client reads
  them in CI.
