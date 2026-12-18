# A2A extension: usage (v1): 5. The sandbox

This page is part of [A2A extension: usage (v1)](../usage-v1.md).

## 5. The sandbox

An agent whose tools run commands in an environment can say what that cost: the time its commands used. The `sandbox` member of the totals
object says it, **beside `totals`** and in the same place and at the same moments (section 4): in the **task's** metadata, when the task ends
or pauses, **cumulative for the run so far**, for every reader of the task; the orchestrator keeps the latest. It is data on the task like
the totals, so there is no call report for it, no `working` update carries it, and it adds no event, header or card entry: a client that
predates it ignores it (the rule above).

```json
"metadata": { "https://agents.vymalo.com/a2a/extensions/usage/v1": {
  "totals": [ ... ],
  "sandbox": {
    "environment": "kubernetes",
    "usage": [ {"cpuMillis": 250, "memoryBytes": 536870912, "commands": 12, "milliseconds": 81234} ]
  }
}}
```

`totals` is present whenever the object is, `[]` for a run that made no model call, so a run that only ran commands still reports.

### What the four shapes say

| The task's totals object holds | It means |
|---|---|
| `"sandbox": {"environment": "kubernetes", "usage": [entry, ...]}` | The run's commands ran in a pod and were **measured**: one entry per shape of the pod. |
| `"sandbox": {"environment": "kubernetes", "usage": []}` | A pod was asked for and no command ran in it: **a measured zero**. |
| `"sandbox": {"environment": "local"}` or `{"environment": "devcontainer"}` | The commands ran in the agent's own container, or in a dev container, and **nothing was measured**. |
| no `sandbox` | The run asked for no environment (it only read, or only talked). There is nothing to say. |

**No `usage` means not measured, and not measured is never zero**: a client shows no figure for it, never `0`. What says "measured" is the
presence of `usage`, not the environment word. **No `sandbox` means the run asked for no environment**; it is not a zero either.

### The members

| Member | Required | Meaning |
|---|---|---|
| `environment` | yes | Where the commands ran: `kubernetes`, `local` or `devcontainer`, exactly. The list is closed: another word makes the member invalid, and a new environment is a change to this page. |
| `usage` | no | The entries, **at most 8**. Absent: not measured. |
| `usage[].cpuMillis` | no | The CPU the sandbox reserved, in millicores: the run container's request, not its limit. Absent when the pod had neither a request nor a limit for it; that is not zero. |
| `usage[].memoryBytes` | no | The memory the sandbox reserved, in bytes; the same absence. |
| `usage[].commands` | yes | How many commands ran in a sandbox of this shape. |
| `usage[].milliseconds` | yes | The sum of those commands' wall times, in whole milliseconds. |

What is counted:

* **Command time, not the time a pod lives.** The clock starts when the agent starts a command and stops when it has exited; a command
  stopped by a timeout or a cancel counts until it was stopped. A pod's start-up, its idle wait before it is reaped and the tail before it is
  deleted are not counted: the deployment sets those and absorbs them in its price per second.
* **One entry per shape**, a shape being the pair `cpuMillis`, `memoryBytes` the pod reserved (a deployment that changes its pod template
  between two commands of one run adds an entry). Reserved capacity times command time is what the cluster set aside for the run; a client
  that wants CPU-seconds multiplies `cpuMillis / 1000` by `milliseconds / 1000` per entry and sums the entries.
* **A sub-agent's commands are counted with its parent's**, as its tokens are. **Commands that run at the same time are summed**
  (a sub-agent's beside its parent's, all in the run's one pod), so `milliseconds` can exceed the time the run took. A client never reads
  it as the run's duration.
* **Every count is an integer from 0 to 9007199254740991**, a JSON number with no fractional part: `81234.0` is valid, as for the token
  counts in section 3.
* **It can be lower than what the cluster ran**: it counts the commands the agent kept (a call that failed and was tried again reports the
  try that was kept), whole milliseconds truncated, and the requests of the pod template, not of the pod a namespace's defaults admitted
  (adam-rs ADR 0043, "What the number misses").

The price of a CPU-second or a GiB-second is the deployment's and belongs to the usage record, not to this contract: it only reports the
numbers.

### Invalid

A `sandbox` is **invalid** when it is not an object; when `environment` is missing, is not a string or is not one of the three words; when
`usage` is not an array or has more than 8 entries; when an entry is not an object or lacks `commands` or `milliseconds`; or when a count is
not a whole number from 0 to 9007199254740991 (a negative, a fraction such as `1.5`, a string). `null` is the same as absent. Unknown members
of `sandbox` and of its entries are ignored.

**An invalid `sandbox` is dropped on its own.** The `totals` beside it are valid tokens, so the orchestrator takes them, logs them without a
`sandbox` and counts the drop; a fault in the newer member never loses the tokens. (Totals that are themselves invalid are dropped whole, as
before.)

## 6. What the orchestrator does

| Input | Event logged | AG-UI |
|---|---|---|
| a valid call report | `model_usage` {job, agent, task, call, path (the step path of `stepId`, empty for the agent), the counts, `contextWindow`, `billingId`, `responseId`, `toolsBytes`, `toolsTokens`} | `CUSTOM` `vymalo.usage` with the same members plus `by` (who spent it: `{kind: agent, subagent or ask, name}`) and `at`, under the run (or the sub-agent's run when `path` names an open one) |
| a valid `totals` on a task that ended or paused | `model_usage_total` {job, agent, task, path (only for an ask), totals, sandbox (only when the agent sent a valid one)} | `CUSTOM` `vymalo.usage_total`, whose `value` holds the event's data, `sandbox` included, and `RUN_FINISHED.usage` / `RUN_ERROR.usage` of that run: the latest totals of its task, **the tokens alone** (AG-UI's `TokenUsage` has no member for a sandbox); a run that resumes a task (after a question, or after a message sent while it worked ended the earlier run) says only what the task added since an earlier run said it, as AG-UI requires |
| valid `totals` beside an invalid `sandbox` | `model_usage_total` as above, **without** `sandbox`; counted in `usage_reports_dropped_total{reason="sandbox_invalid"}` | the same without `sandbox` |
| an asked agent's (ADR 0026) reports and totals | the same, on the ask's task, with the path `["ask-<n>"]` | under the ask's sub-run (`sub-ask-<n>`), and left out of the asking run's `RUN_FINISHED.usage`: AG-UI's own rule, an agent invoked as a separate run reports its own usage |

The orchestrator's own model calls (thread titles, descriptions) are not reported by an agent here. [Small jobs](7-small-jobs.md) counts them.

**What becomes of the figures after the log** ([ADR 0065](../../architecture/09-architecture-decisions.md)). The `model_usage` and
`model_usage_total` events are also folded into the **usage ledger of the people**. The fold runs in the transaction that logs them.
The ledger keeps one row per task, in the UTC month and on the UTC day of the latest event that changed it. The row outlives the thread.
A total replaces the task's counts and its `sandbox` whole, by the rule of section 4. It is never added to the calls or to an earlier total.
A call adds only while the task has no total.

A person reads their month at `GET /api/me/usage?month=YYYY-MM` ([`getMyUsage`](../../../orchestrator/schema/chat.cstack)), **priced with
the table of the deployment** (`usage.prices`, [`config.md`](../config/sharing/usage.md#usage)). The answer holds the tokens per provider and model.
It holds the sandbox time per shape, with the price of each line. It ends with a total that says whether it is complete. A `sandbox` that was
**not measured** (section 5: `local`, `devcontainer`) is never priced and makes the total incomplete: not measured is not zero. Prices are
not in the ledger and not in this contract. They are the deployment's, applied when the month is read.

**The kind of work and the day** (ADR 0065, amended 2026-12-11). Each row also holds a UTC day and a kind of work. The kinds are a closed set:
`agent` (the thread's agent), `sub_agent`, `asked_agent`, `title`, `description`, `embedding`, `memory_refinement` and `speech`. A task is
`asked_agent` when the `path` of its events starts with `ask-`. A `model_usage_total` that names a `kind` of small job has that kind. Every other task is
`agent`. `sub_agent`, `embedding`, `memory_refinement` and `speech` are **reserved**: no row has one yet. A task's total covers its sub-agents and
replaces its calls, so a row cannot hold a sub-agent apart.

**Small jobs** (ADR 0065, amended 2026-12-12) are a title and a description the orchestrator asks a model for. They count for the thread's owner as rows of their own: [small jobs](7-small-jobs.md).

The store reads a person's month cut by day, by kind, by conversation or by agent (`UsageLedger::breakdown`). Each cut adds up to the month.
A task counts whole on the day of its latest event. A task that runs past midnight UTC therefore moves to the later day.

**The breakdown route** (`getMyUsageBreakdown`, ADR 0065 amended 2026-12-11). A person reads the same month cut one way at
`GET /api/me/usage/breakdown?month=YYYY-MM&by=day|kind|conversation|agent&limit=N`. It follows `getMyUsage`. It is the caller's own data and has no owner parameter. It asks for an identity and no role. Its answer is never cached (`Cache-Control: no-store`).

| Query key | Meaning |
|---|---|
| `by` | Required. `day`, `kind`, `conversation` or `agent`. Any other word is a 400. |
| `month` | `YYYY-MM`, UTC. The current month when absent. A malformed month is a 400. |
| `limit` | Whole number from 1 to 200, 50 when absent. Any other number is a 400. |

The answer is `{month, by, groups, more}`. `more` is true when groups beyond `limit` exist. Each group holds `tasks`, the token counts of
`getMyUsage`'s client lines summed over every provider and model, `sandboxCommands`, `sandboxMilliseconds` and `unmeasuredTasks`. A task whose
sandbox was not measured is counted in `unmeasuredTasks` and adds no time: not measured is not zero. The groups of any cut add up to the month
of `getMyUsage`. A group names what it is a group of in one member, the one `by` names:

| `by` | Member | Order of the groups |
|---|---|---|
| `day` | `day`: `YYYY-MM-DD`, UTC | oldest first |
| `kind` | `kind`: one of the eight words above | the order of the list above |
| `conversation` | `conversation`: `{id, title?}` | most tokens first, then by id |
| `agent` | `agent`: the agent's id | most tokens first, then by id |

The ledger keeps no title. For the conversation cut the orchestrator reads each `title` from the thread itself, and only from a thread that is
the caller's own. The tasks of erased threads are **one** group with no `conversation` member and no other member: they have no thread and no
title. A thread that cannot be read has an `id` and no `title`. No content is in an answer.

**The Usage page** (`/usage`, `web/src/features/me`) draws this route under the month's models and sandbox. A person chooses a cut:
conversation (the first), agent, kind of work or day. The page shows the cut as a table of tokens and sandbox time, with no chart, and keeps the
cut when the month changes. A conversation with a title links to its thread. The group of erased threads is drawn as "Deleted conversations", and a
thread with no readable title as "Untitled conversation". When `more` is true the page says that the rest are left out.

## Verified and unverified (2026-12-05, `urgency`)

- *Verified 2026-12-05* by reading adam-rs at `677692c1`. The sources are `crates/adam-a2a-runtime/src/usage.rs` (`urgency_report` and its
  three tests), `crates/adam-model/src/urgency.rs` (the `as_str` of `Urgency`, `Mechanism` and `Downgrade`) and `docs/reference/extensions.md`
  (the Usage row). The member and its words are those of section 3. An interactive call has no member, and the card does not change.
- *Verified 2026-12-05* by a test (`a_report_with_an_urgency_member_is_read_and_the_member_is_ignored` in `orchestrator/crates/a2a-mapping`):
  a report with the member reads as the same report without it.
- *Unverified*: a real agent run that serves a deferred or bulk call, end to end through this stack (no mock sends the member).

## Verified and unverified (2026-10-27, `sandbox`)

- *Verified 2026-10-27* by reading adam-rs at `55bbe9f` (`docs/decisions/0043-sandbox-time-as-usage.md`,
  `crates/adam-a2a-runtime/src/usage.rs`, `totals_metadata`): the agent writes `sandbox` beside `totals` in the totals object, in the four shapes
  of section 5, `totals` always there, entries at most 8 with integer counts; the card does not change.
- *Verified 2026-10-27* by a test that passes on the code before this change (`unknown_members_beside_the_totals_and_inside_their_entries_are_ignored`
  in `orchestrator/crates/core/src/usage.rs`): the orchestrator read the totals member by member and ignored the ones it did not know, so a
  build that predates `sandbox` takes the tokens as before.
- *Verified 2026-10-27* by reading `web/src/features/chat/lib/usage.ts` (`parseTotal`): the web reads `totals` of a `vymalo.usage_total` and
  ignores `sandbox`; no screen draws it.
- *Unverified*: a real coder in a real run pod writing these figures (adam-rs ADR 0043 says its tests run the commands as local processes
  under fakes), and any gateway or SDK that changes the numbers on the way (the SDK hands metadata numbers back as whole doubles, which the
  parse accepts).

## Verified and unverified (2026-10-08)

- *Verified* (the vendored AG-UI 1.0 schema): `TokenUsage`'s members and accounting; `RUN_FINISHED.usage` and
  `RUN_ERROR.usage` are arrays of it, one entry per provider and model, sub-agents' calls included.
- *Verified* (`a2a-lf` 0.3.1, `event.rs`): `TaskStatusUpdateEvent` has an optional `metadata` map beside `status`, so a
  report needs no message.
- *Reported* by the adam-rs side's builder (2026-10-09, merged as `09291a6`, *unverified* here): the SDK hands metadata numbers
  back as whole doubles on JSON-RPC and REST, and adam keeps the totals on the task only, written on `completed`, `failed`,
  `canceled`, `input-required` and `auth-required`.
- *Unverified*: which OpenAI-compatible gateways send `prompt_tokens_details.cached_tokens` and
  `completion_tokens_details.reasoning_tokens`; an agent that does not get them leaves the parts out.
