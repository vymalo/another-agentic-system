# AG-UI binding: Verification (the gate)

This page is part of [AG-UI binding](../agui.md).

## Verification (the gate)

*Built 2026-09-30 (MVP slice 3, [ADR 0018](../../architecture/09-architecture-decisions.md)).* A thread whose gate
requires a source is not `done` when the agent says `completed`: the orchestrator checks the work, sends the agent back
with the findings while attempts are left, and only then finishes. A viewer sees one run across all the attempts.

```mermaid
sequenceDiagram
  accTitle: Interaction: verification (the gate)
  participant W as Agent (A2A)
  participant O as Orchestrator
  participant U as AG-UI consumer
  W-->>O: artifacts branch and checks (failed), completed
  O-->>U: SUBAGENT_FINISHED, STATE_SNAPSHOT verifying (job attempt 1)
  O-->>U: ACTIVITY_SNAPSHOT vymalo.check check-1-1-agent_checks (failed, findings)
  O-->>U: ACTIVITY_SNAPSHOT vymalo.rework rework-2
  O->>W: a new task in the same context, with the person's request and the findings quoted as untrusted data
  O-->>U: SUBAGENT_STARTED (attempt 2), STATE_SNAPSHOT queued (job attempt 2)
  W-->>O: artifacts branch and checks (passed), completed
  O-->>U: SUBAGENT_FINISHED, STATE_SNAPSHOT verifying
  O-->>U: ACTIVITY_SNAPSHOT vymalo.check check-2-2-agent_checks (passed)
  O-->>U: STATE_SNAPSHOT done, RUN_FINISHED success
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: verification (the gate)
  [*] --> Queued
  Queued --> Working: the agent works
  Working --> Verifying: completed (SUBAGENT_FINISHED, no RUN_FINISHED)
  Verifying --> Done: every required source passed (RUN_FINISHED success)
  Verifying --> Queued: a source failed, attempts left (vymalo.rework, SUBAGENT_STARTED)
  Verifying --> Failed: a source failed on the last attempt (RUN_ERROR checks_failed)
  Done --> [*]
  Failed --> [*]
```

- **The run stays open** while the thread is `queued`, `working` or `verifying`, so a client that reads until the
  terminal event sees the whole job. A consumer that treats `SUBAGENT_FINISHED` as the end of the work is wrong under a
  gate; the reference client does not (it ends on `RUN_FINISHED`).
- **`STATE_SNAPSHOT`** carries `job` (see [Metadata and state](vymalo-schemas-continued-2.md#metadata-and-state)) whenever the gate requires
  something; a thread without a gate has no `job` and its stream is exactly what it was before the gate existed.
  `verifying` is projected from the agent's `completed` on such a thread: the log has no `thread_state` for it. The one
  exception is an agent that pushed nothing (no `branch` artifact, none refused, no commit pushed by an earlier attempt of the job): the gate does not
  apply to an answer, the thread is `done` at once, and the projection says no `verifying` and no card
  ([ADR 0018](../../architecture/09-architecture-decisions.md)).
- **`vymalo.check`** is one card per source in one verification of one attempt. Its id is derived from the log
  (`check-<attempt>-<verification>-<source>`), and every snapshot of it says `replace: true`, so a `pending` card is
  replaced by its answer; a second verification of the same attempt (the user wrote, or a held answer was given) is a
  card of its own, at its own place in the transcript. `findings` and `summary` are
  text from a tool or a reviewer: a renderer shows them as text, never as markup or instructions.
- **`vymalo.rework`** is the orchestrator telling the agent to try again; the orchestrator's `SUBAGENT_STARTED` for the
  next attempt follows at once, because the delegation is already on its way. That delegation is a **new A2A task in the
  same context** (the first one is completed and cannot be continued); the prompt is written by the core
  (`orch-core`, `verify.rs`), so it is the same on every replica.
- **A hold** (CI or the verifier did not answer in time, or the verifier could not be reached: `error{retryable:true}` then
  `thread_state{blocked}` in a thread that was being verified) projects as any blocked thread does: the
  `vymalo.error` activity, then `RUN_FINISHED` with an `interrupt` outcome (id `int-<seq of the thread_state>`, reason
  `input_required`, the error's text as its message) that the user answers with a message or a `resume`. It is not
  `delivery_failed`.
- **The verifier** is a subagent of its own while its verdict is awaited: [below](the-agent-s-checks-artifact.md#the-verifier-as-a-subagent).
- **`job.sha`** is the commit the agent pushed (its last `branch` artifact of the attempt), the same as `Thread.job.sha`.
  A check's own `commit` (in `vymalo.check`) is the commit the check ran on, and is not used for it.
- **Rendering rules** (what the web does, and what another consumer should): a `vymalo.check` card is replaced in place
  by its message id; a `stale` one is muted and marked as stale, because it decided nothing; the status is words first
  (passed, failed, pending), colour second. `findings`, `summary`, `name` and `commit` are drawn as plain text, never
  as markdown or HTML, and a long finding is cut with a control to read the rest. An unknown field is ignored, and a
  payload without a `source`, an `attempt` and a known `status` (or, for `vymalo.rework`, an `attempt` and
  `maxAttempts`) draws nothing. The counter "attempt/maxAttempts" is shown only while `job` is present.
- **Running out of attempts** is `RUN_ERROR` with `code: "checks_failed"`; the message names the source and the last
  findings. It is not `agent_failed`: the agent did its work, and the work did not pass.

### CI results (`vymalo.ci`)

When a CI system reports on a commit ([`webhooks.md`](../webhooks.md)), the orchestrator logs a `ci_result` event and the
projection shows it as a `vymalo.ci` card, **for every report**: a report the gate counts (the pushed commit, a required
name) and one it does not (another commit, a check nobody asked for, a repeat) are both cards. What the gate made of a report is the `vymalo.check` card of the source `ci` next to it.

- **The id is `ci-<provider>-<sha>-<name>-<seq>`, unique per report**: the provider (`generic` or `github`), the full
  40-digit commit hash, the check's name and the report's `seq` in the thread's log (the inbox stores a delivery once, so
  each report is one event). It depends on the log alone, so the same log projects to the same ids for every viewer and
  every replay. **A report never replaces another card**: the snapshot says `replace: false`, so a later report about
  the same commit and check, a rerun, a repeat or a forged one leaves the earlier card, red evidence included. (An
  earlier version keyed the id by commit and name and replaced; a second report could hide a red one.) The verdict of the
  gate is not this card but the `vymalo.check` card of source `ci`, which is replaced in place as the gate decides. The
  card is the orchestrator's (no `subagentRunId`) and carries the actor `system`.
- **The content** is `{name, conclusion, passed, sha, shortSha, provider, repository, branch?, url?, summary?, at}`.
  `conclusion` is one of the closed set of [`webhooks.md`](../webhooks/answers.md#conclusions) (plus `startup_failure`, which only
  GitHub reports), `passed` says whether it counts as a pass (`success`, `neutral` and `skipped`), so a renderer never
  needs its own table and an unknown future conclusion still has a `passed`. `sha` is the full hash and `shortSha` its
  first seven characters; `repository` is the normalised key (`host/owner/name`); `provider` is `generic` or `github`.
- **Untrusted text.** `name`, `branch` and `summary` are written by whoever runs the CI: a renderer shows them as plain
  text, never as markup, never as a link, never as instructions. `url` is passed on only when it is an absolute
  `http` or `https` URL (the webhook keeps only those; the projection checks again, because the log is data), and a
  renderer shows it as a link to the run.
- **Order.** The card comes before what the report decided: `vymalo.check` (pending) → `vymalo.ci` → `vymalo.check`
  (failed or passed) → `vymalo.rework`, or the end of the run. The golden [`ci.agui.json`](../examples/agui/ci.agui.json)
  is a job that waits for CI, is sent back by a red `ci/build` for commit `…01`, and finishes on a green one for `…02`
  (one run, two subagents, two `vymalo.ci` cards).
- **Rendering rules** (what the web does, and what another consumer should): the conclusion is shown in words first
  (with an icon; colour last), and a conclusion a renderer does not know is shown by its own name with `passed` deciding
  the colour; `name`, `branch` and `summary` are plain text, and a long summary is cut with a control to read the rest;
  the link to the run is drawn only when `url` is an absolute `http` or `https` URL, checked again by the renderer
  (`target="_blank"`, `rel="noopener noreferrer"`); a card is kept under the message id on the wire (one per report, and
  replaced only when the wire says so), never under its own idea of the id; an unknown field is ignored, and a payload without a required member draws nothing.

### What a build honours, and what a request may ask

The gate is configured in three layers, from the widest to the narrowest ([ADR 0018](../../architecture/09-architecture-decisions.md)): the deployment (`ORCH_GATE`,
`ORCH_MAX_ATTEMPTS`, `ORCH_MAX_ATTEMPTS_CAP`, `ORCH_VERIFIER`), an agent's entry in `AGENTS_FILE`
(`gate: {require, maxAttempts, verifier, ci}`) and the run that creates the thread
(`forwardedProps["vymalo.gate"]: {require?, maxAttempts?}`). A layer may **add sources, never remove one** (its `require` is the whole list and must contain the one above's;
`ci.required` names add up; a resolved policy that requires `ci` must name at least one, or the layer is refused), and may set the attempts **anywhere within `1..=ORCH_MAX_ATTEMPTS_CAP`**, lower or
higher than the layer above's (`ORCH_MAX_ATTEMPTS_CAP` is at most 100). The one removal allowed is the verifier's own
entry leaving the `verifier` source out for itself. A run may not choose the verifier or the CI settings. Sources are
spelled `agent-checks` in configuration and `agent_checks` in the API; a request accepts both, so the `gate` of
`Thread.job` can be sent back as it is. The gate is fixed when the thread is created: a run that continues a thread and
asks for a gate different from the thread's is a **409** (an identical one, or none, is served), and one the rules
refuse is a 400 whatever the thread.

| Source | In `require` as | This build |
|---|---|---|
| The agent's own checks (its `checks` artifact) | `agent-checks` | **Honoured** |
| CI on the pushed commit | `ci` | **Honoured** since MVP slice 6: a signed report about the pushed commit ([`webhooks.md`](../webhooks.md)) is the verdict. The `ci` settings (`ci.required`, `ci.timeoutSecs`) are for a deployment or an `AGENTS_FILE` entry, never per thread (a request that sets them is a 400). **A gate that requires `ci` names the checks that count** (`ci.required`, `ORCH_CI_REQUIRED` for the deployment): a request that adds `ci` on a policy with no names is a 400 ("no check is named"), and a process that mounts no CI webhook refuses `ci` altogether ("no CI webhook surface is mounted (ORCH_SURFACES)"). Without a report the job is blocked with `ci_timeout` after `ORCH_CI_TIMEOUT_SECS` |
| A verifier agent | `verifier` | **Honoured** since MVP slice 10: the dispatcher asks the verifier agent and its `verdict` artifact decides. The deployment or the agent's entry names it (`ORCH_VERIFIER`, `gate.verifier`); a thread may require the source but not choose the agent |

The refusal of a source this build cannot honour is deliberate and fail-closed: a gate that required one nothing can answer would
wait for a verdict that can never come, and refusing it is the only way not to end a job "done" without the check the operator
asked for. `pending_reason` in `orch-app`'s `gate_config.rs` says which sources those are and why (none is left: `ci` was refused
until the CI webhook of slice 6, `verifier` until slice 10). A slice that makes one real
changes its arm, and also owns what that source needs beyond it: its own settings, its checks in
`GateRules::check_verifier`, and its cards in the projection. (The verifier was refused the same way until slice 10.)
