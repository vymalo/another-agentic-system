# A2A extension: usage (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/usage/v1`
- **Status:** ✅ built · **built on both sides (2026-10-09)**: the orchestrator's and the web's, [ADR 0056](../architecture/09-architecture-decisions.md),
  proven on a fake A2A agent, the goldens, the web's mock server and a WireMock agent; and the agent's, adam-rs ADR 0032 (adam-rs `09291a6`),
  pinned here since 2026-10-09 ([ADR 0014](../architecture/09-architecture-decisions.md), its note of that day), so the coder, the chat
  and the researcher of the stack list the extension, and `dev/greeting-e2e.sh` asserts the coder's greeting call and totals (Coder E2E only).
  The contract was proposed on 2026-10-08 at the owner's request ("token gauge: usage per model call from adam-rs to the orchestrator's log to
  the web, sub-agents counted apart"). **Extended 2026-10-27 with `sandbox`** ([section 5](usage-v1/5-the-sandbox.md): the time a run's commands used in
  the environment they ran in): the agent's side is adam-rs `55bbe9f` (its ADR 0043, issue 126), the orchestrator's side
  [ADR 0056](../architecture/09-architecture-decisions.md) amended the same day (read, logged, projected, counted), proven on the fake agent,
  the goldens and a WireMock agent; *unverified* against a real coder in a real run pod.
- **Extended 2026-12-06 with `billingId`** ([section 3](#3-the-call-report)): the id the model gateway's ledger bills a call under, read, logged on `model_usage` and projected on `vymalo.usage`. Proven on the core's and the projection's tests and the web's reader. The agent's side, reading the gateway's `usage.billing_id` into the report, is *unverified*: it is not in the pinned agent yet.
- **Extended 2026-12-12 with `toolsBytes` and `toolsTokens`** ([section 3](#3-the-call-report)). They give the size of the tool list the call sent, in JSON bytes and an estimated token count. They are read like `billingId`. The log keeps them on `model_usage` and the projection puts them on `vymalo.usage`. A client cannot see the tools of an agent that loads them on demand, so it can show what the tools cost. The core's, the adapter's and the projection's tests prove them.
- **Extended 2026-12-08 with `responseId`** ([section 3](#3-the-call-report)): the id of the gateway's response for the call. It is read like `billingId`, logged on `model_usage` and projected on `vymalo.usage`, so a client can read the context breakdown. Proven on the core's and the projection's tests. The agent's side is adam-rs #871 (merged 2026-12-08, commit `2bb3e2f`, release 0.26.0 pending): *unverified* against a released agent.
- **Defined by:** the orchestrator. **Used by:** adam agents (the coder, the folder agents).
- The optional-extension pattern is [ADR 0008](../architecture/09-architecture-decisions.md); the step
  ids it refers to are [steps/v1](steps-v1.md)'s.

## Purpose

An agent tells its client how many tokens each model call cost, while it works, and how many the whole task cost
when it ends, so a screen can show how full the model's context is and what a thread has spent, with what each
sub-agent spent counted apart. The counts follow AG-UI 1.0's `TokenUsage` accounting exactly, so the orchestrator
passes them on without converting them (*verified 2026-10-08* in the vendored
`orchestrator/crates/agui-proto/schema/ag-ui-1.0.schema.json`, `$defs.TokenUsage` and `RunFinishedEvent.usage`).

The totals can also say what the run's commands cost in a sandbox, the time they used in the pod, container or dev container they ran in
([section 5](usage-v1/5-the-sandbox.md)), so a limit or a price per person can count more than tokens.

An agent that does not list the extension reports nothing, and the screen shows no gauge for it.

## Who does what

| Part | Does |
|---|---|
| **Agent** | Lists the extension. When a request activated it: after every completed model call, one **call report**; when the task ends, its **totals** in the task's metadata, with the **sandbox** its commands used when it ran any in an environment. Nothing when not activated. |
| **Orchestrator** | Activates it only when the live card lists it. Logs each valid call report once (`model_usage`), attributes it to the agent or to the sub-agent step it names, logs the task's totals when it ends (`model_usage_total`, with the `sandbox` when it is valid), and projects both to AG-UI. Drops an invalid report and counts it; drops an invalid `sandbox` alone and counts it, keeping the totals beside it; never fails a task over one. |
| **Screen** | A ring: how full the context of the agent's **latest** call is (`inputTokens / contextWindow`), and on demand the thread's totals per model, the agent and each sub-agent apart, then what the conversation used this month and its share of the month ([usage in the conversation](usage-v1/6-the-conversations-month.md)). |

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: A2A extension
  accDescr: A sequence diagram, between Orchestrator, Agent (card lists usage/v1), Model, Event log, Screen.
  autonumber
  participant O as Orchestrator
  participant A as Agent (card lists usage/v1)
  participant M as Model
  participant L as Event log
  participant W as Screen

  O->>A: SendStreamingMessage (A2A-Extensions: usage/v1, steps/v1)
  A->>M: call 1
  M-->>A: answer + usage
  A-->>O: working, event metadata {call c1, model, inputTokens, outputTokens, contextWindow}
  O->>L: model_usage (agent, c1)
  O-->>W: CUSTOM vymalo.usage
  A->>M: call 2, inside the sub-agent step tool:c2
  M-->>A: answer + usage
  A-->>O: working, event metadata {call c2, stepId tool:c2, ...}
  O->>L: model_usage (sub-agent tool:c2, c2)
  O-->>W: CUSTOM vymalo.usage (under the sub-agent)
  A-->>O: completed (no totals on the update)
  O->>A: GetTask
  A-->>O: Task, metadata {totals: [...], sandbox?}
  O->>L: model_usage_total
  O-->>W: CUSTOM vymalo.usage_total, RUN_FINISHED usage: [...]
```

## 1. The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/usage/v1",
 "description": "Reports the tokens of each model call and the task's totals.",
 "required": false}
```

Listed exactly (no other version, no trailing slash, no other case). No `params`.

## 2. Activation

The orchestrator names the URI in the `A2A-Extensions` header of `SendStreamingMessage` and `SubscribeToTask`, and in
`message.extensions`, only when the live card lists it. The agent sends call reports **only** on a request that
activated it. The totals are written to the task whether or not a request activated it (they are data on the task,
read by a poll too).

## 3. The call report

After a model call completes (the provider answered, with or without usage), the agent sends a
`TaskStatusUpdateEvent` with `status.state` `working`, **no `status.message`**, and the report in the **event's**
`metadata` under the URI:

```json
"metadata": { "https://agents.vymalo.com/a2a/extensions/usage/v1": {
  "call": "c7",
  "stepId": "tool:call_2",
  "provider": "openai",
  "model": "glm-5.3",
  "inputTokens": 41250,
  "outputTokens": 812,
  "totalTokens": 42062,
  "reasoningTokens": 300,
  "cachedInputTokens": 38000,
  "contextWindow": 131072
}}
```

| Member | Required | Meaning |
|---|---|---|
| `call` | yes | An id unique within the task, at most 128 bytes. A report with a `call` already seen for the task is a repeat (a resubscribe replays recent events) and is ignored. |
| `stepId` | no | The [steps/v1](steps-v1.md) step the call ran under: a sub-agent's step. Absent: the agent's own call. A `stepId` the orchestrator does not know is the agent's own call. |
| `provider`, `model` | `model` yes | Labels, at most 128 bytes each: the provider as the agent knows it (lower case, e.g. `openai`), the model as configured. |
| `inputTokens`, `outputTokens`, `totalTokens` | yes | AG-UI `TokenUsage` accounting: totals; `totalTokens` is the sum of the other two. |
| `reasoningTokens`, `cachedInputTokens`, `cacheWriteInputTokens` | no | Parts of `outputTokens` / `inputTokens`, never additions. Absent when the provider does not say. |
| `contextWindow` | no | The model's context window in tokens, as the deployment configured it. Absent when not configured: the screen then shows totals, not how full. |
| `billingId` | no | The id the model gateway's ledger bills the call under, at most 128 bytes: the gateway returns it in the final usage of every call it debits (`usage.billing_id`). The orchestrator logs it on the `model_usage` event and projects it as `billingId` on `vymalo.usage`, so the desktop app can find what the ledger billed for the call. Absent when the call was not debited. A value that is not a label is left out and the call is still taken. |
| `responseId` | no | The id of the gateway's response for the call, at most 128 bytes. With it a client asks the gateway for the context breakdown of that call (`GET /openai/v1/responses/{id}/context`). The orchestrator logs it on the `model_usage` event and projects it as `responseId` on `vymalo.usage`. Absent when the agent did not say. A value that is not a label is left out and the call is still taken. It belongs to one call: a task's `totals` never carry it. |
| `toolsBytes` | no | The bytes of the tool list the call sent, as JSON. The orchestrator logs it on the `model_usage` event and projects it as `toolsBytes` on `vymalo.usage`. Absent when the agent did not say or sent no tool. A value that is no count is left out and the call is still taken. It belongs to one call: a task's `totals` never carry it. |
| `toolsTokens` | no | An estimate of the tokens of that tool list (the provider's count of the prompt does not split the tools out). Same rules as `toolsBytes`. |
| `urgency` | no | Present only when the call asked for more than the stream (a deferred or bulk call). An object, below. An interactive call has no member. |

The `urgency` member (adam-rs ADR 0098, *verified 2026-12-05* in adam-rs `677692c1`: `docs/reference/extensions.md`, the Usage row; `crates/adam-a2a-runtime/src/usage.rs`, `urgency_report` and its tests) is `{"asked", "mechanism", "note"?}`. Every word is the lower-case, snake_case word of the agent's own type. A value added later follows the same rule, so read each word as text and do not reject one you do not know.

| Member | Required | Values |
|---|---|---|
| `asked` | yes | `interactive`, `deferred`, `bulk`: the level the call asked for. |
| `mechanism` | yes | `stream`, `background`, `tier`, `off_peak`, `batch`: how the call was served. |
| `note` | no | Only when the agent ran the call more immediately, so at more cost, than asked: `{"served", "cause"}`. `served` is a level as in `asked`. `cause` is `ceiling` (the deployment's ceiling is below the level asked), `not_served` (the model client does not serve the level), `retention` (the only mechanism keeps data and the deployment forbids that) or `no_capacity` (a service tier had none, so the call was made again without it). |

```json
"urgency": {"asked": "bulk", "mechanism": "background", "note": {"served": "deferred", "cause": "ceiling"}}
```

The orchestrator reads the report and **ignores `urgency`**. It does not log, project or count the member. A report that carries it is valid (a test in `orchestrator/crates/a2a-mapping`). Showing a call's urgency, or its cost by mechanism, is a later change.

Every count is an integer from 0 to 9007199254740991: a JSON number with no fractional part, `41250.0` included (A2A
metadata is a protobuf `Struct`, so an SDK hands every number back as a double). A report with a missing required member,
a count out of range, a negative or a fractional number (`41250.5`), or `totalTokens` other than the sum is **invalid**:
dropped and counted.
Unknown members are ignored. A call the provider answered without usage is reported with zeros, so the screen knows
a call happened.

## 4. The totals

When the task reaches a terminal state (`completed`, `failed`, `canceled`, `rejected`) or an interrupted one
(`input-required`, `auth-required`), the agent sets the **task's** `metadata` under the URI. The totals are **only on the
task**: the status update that ends or pauses it carries none, and a client does not read them from the last event of a
stream. A streaming client fetches the task (`GetTask`) when it sees that status, or reads them from a `Task` snapshot (a
poll, the first frame of `SubscribeToTask`):

```json
"metadata": { "https://agents.vymalo.com/a2a/extensions/usage/v1": {
  "totals": [
    {"provider": "openai", "model": "glm-5.3", "inputTokens": 512000, "outputTokens": 9100, "totalTokens": 521100,
     "reasoningTokens": 2400, "cachedInputTokens": 470000}
  ]
}}
```

One entry per provider and model, the AG-UI `TokenUsage` shape, covering every model call the task made, its
sub-agents' included (AG-UI's rule for `RUN_FINISHED.usage`). At most 32 entries. A task resumed after
`input-required` reports the totals of all its calls so far: the orchestrator keeps the latest totals of a task, not a
sum of them.

The totals are the record; the call reports are for the live screen and for counting sub-agents apart. When a dropped
stream lost call reports, the totals still hold. The totals may also be **lower** than the sum of the call reports: an
agent leaves out what it could not keep (adam: a retried attempt, a turn a cancel ended, a child canceled before it
answered, remote sub-agents, OpenCode; adam-rs ADR 0032).

**Unknown members are ignored.** The totals object has two members this page defines, `totals` (required) and `sandbox`
([section 5](usage-v1/5-the-sandbox.md), optional). A client reads the members it knows of that object, of each entry of `totals` and of `sandbox`
and each of its entries, and **ignores every other member**: a member an agent adds later (as `sandbox` was) is not a new version of the
extension, and a client that predates it takes the tokens as before. Removing a member or changing what one means is a `v2` URI and file
([ADR 0008](../architecture/09-architecture-decisions.md)). The same rule holds for the call report (section 3).

**The client is not the agent's to say.** The orchestrator writes `clientKind` on the `model_usage` and `model_usage_total`
events it logs. It is the kind of client of the message that started the job, as the edge stamped it
([ADR 0119](../architecture/09-architecture-decisions.md)). It comes from the job, never from the report. The usage ledger
splits a person's month by it.

## More of this page

These sections are on pages of their own:

- [5. The sandbox](usage-v1/5-the-sandbox.md)
- [The members of `sandbox`](usage-v1/sandbox-members.md)
- [What the sandbox figures count](usage-v1/sandbox-counting.md)
- [6. What the orchestrator does](usage-v1/6-what-the-orchestrator-does.md)
- [The ledger of the people](usage-v1/usage-ledger.md)
- [The breakdown route and page](usage-v1/usage-breakdown.md)
- [Usage in the conversation: what it used this month](usage-v1/6-the-conversations-month.md)
- [Small jobs: titles and descriptions in a person's usage](usage-v1/7-small-jobs.md)
- [Checked against](usage-v1/checked-against.md)
