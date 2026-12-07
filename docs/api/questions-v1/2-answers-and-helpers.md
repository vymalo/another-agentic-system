# Questions (v1), part 2: answers, checks and helpers

This page is part of [A2A extension: questions (v1)](../questions-v1.md). It holds the answer, the checks and their
codes, and the orchestrator's side. It also holds the agent's tool, the helpers on an option and agents that run in
process.

## 6. The answer

The client answers a set **once**, with all its questions. There are three outcomes.

**Answered.** One entry a question, in any order:

```json
{
  "askId": "ask-7f3a",
  "answers": [
    { "id": "venue", "choices": ["ilomba"], "description": "Half the team asked for the beach." },
    { "id": "activities", "choices": ["beach", "falls"], "other": "Football on the beach" },
    { "id": "day", "value": "2026-11-20" },
    { "id": "budget", "value": "45000" },
    { "id": "notes", "skipped": true },
    { "id": "guests", "files": ["file-<thread>-<sha256>"] }
  ]
}
```

**Not now.** The person skips the whole set. The run goes on, and the agent decides what to do without the answers.

```json
{ "askId": "ask-7f3a", "skipped": true }
```

**Sent back to dig deeper.** The person pressed Dig deeper on an option whose `explore` is `investigate`
([section 9](#9-explore-a-helper-on-an-option)). `answers` holds the drafts so far, which may be incomplete; the
agent may offer them again in its next set.

```json
{
  "askId": "ask-7f3a",
  "investigate": { "question": "venue", "option": "framotel" },
  "answers": [{ "id": "day", "value": "2026-11-20" }]
}
```

### An entry

| Member | For | Rule |
|---|---|---|
| `id` | every entry | A question of the set, once. |
| `choices` | `single`, `multiple` | Option ids of that question, each once. |
| `other` | `single`, `multiple` | The Other text, 1 to 2,000 characters. On `single`, `choices` is then empty or absent. |
| `value` | `text`, `number`, `date` | A string, as the kind says. |
| `files` | `file` | File ids of this thread. |
| `skipped` | a question that is not required | `true`, and no other member but `id`. |
| `description` | every entry but a skipped one | Optional. The person's own note on why they answered so: plain text, 1 to 2,000 characters. It is not the answer: a `text` question's answer is `value`. |
| `explored` | `single`, `multiple` | Optional. The child sessions the person started from this question's spikes. The agent may read their reports. |

An answered set has one entry for each question. A missing optional question counts as skipped. `skipped` at the top
and `investigate` exclude each other, and exclude a complete `answers`.

### What the agent receives

The orchestrator sends the agent the answer as the next message of the task, with two parts:

1. a text part that sums the answers up in words, for a log and for a model that reads text only;
2. a data part of media type `application/vnd.vymalo.questions-answer+json`, which holds the answer.

A file named in `files` reaches the agent as a file reference of [`file-refs/v1`](../file-refs-v1.md), under that
extension's rules.

## 7. The checks and their codes

The same checks run on the device as the person moves on, in the orchestrator before it writes anything, and in the
agent. They come from one Rust crate, `adam-questions` of adam-rs, which also generates the JSON Schema and holds the
test vectors. The orchestrator answers a `resume` that breaks a rule with **422** and a body `{code, question?, detail}`,
and writes nothing. The codes are a closed list:

| Code | When |
|---|---|
| `not_pending` | `askId` is not the set the thread waits on, or the set was already answered |
| `too_large` | the answer is over 16 KiB as JSON |
| `unknown_question` | an entry names a question the set does not hold, or names one twice |
| `missing_required` | a required question has no entry |
| `cannot_skip` | a required question is skipped |
| `too_few` | fewer choices than `min`, or a `single` with neither a choice nor Other |
| `too_many` | more choices than `max`, or a `single` with two |
| `not_offered` | a choice that is not an option of its question, or a member the kind does not take |
| `text_too_long` | Other, or a `text` value, over its limit |
| `description_too_long` | an entry's `description` over 2,000 characters |
| `not_a_number` | a `number` value that is not a decimal string |
| `below_min` | a number or a day before `min` |
| `above_max` | a number or a day after `max` |
| `off_step` | a number that is not `min` plus a whole number of `step`s |
| `not_a_date` | a `date` value that is not a real day in `YYYY-MM-DD` |
| `wrong_type` | a file whose media type `mediaTypes` does not allow |
| `file_not_in_thread` | a file id of another thread, or of no file |
| `too_many_files` | more files than `maxFiles` |

`question` names the question when there is one. `detail` is a sentence for the person, such as "Above the most, 150 000".

## 8. The orchestrator

| Step | What the orchestrator does |
|---|---|
| The agent pauses with a set | It checks the set. It records `questions_asked {askId, set}` in the thread's log. The interrupt of `RUN_FINISHED` carries the set in `metadata["vymalo.questions"]` and a `responseSchema` generated for that set ([`agui.md`](../agui.md)). |
| The set breaks a rule | It records a warning and shows the status message's text part as one `text` question, so the person can still answer in words. |
| The agent pauses with no set | Any A2A agent's `input-required` becomes a set of one required question, `{id: "answer", kind: "text", multiline: true}`, with the agent's message above it. The answer goes back to the agent as text. |
| A run with `resume` `{answers}` | It checks the answer (section 7). A refused answer is 422 with its code. Else it records `questions_answered {askId, outcome, answers}` and sends the agent the answer (section 6). |
| A new user message on a waiting thread | It answers the set as words, as today. |
| A child-session `start` on a waiting thread | It starts the helper and leaves the set waiting (section 9). |
| `getAgentCapabilities` | It lists the limits under `custom["vymalo.questions"]` when the live card lists the extension. |

The chat API's schemas carry the set and the answer as JSON, so they do not change shape.

The `responseSchema` of an interrupt is generated from the set by `adam-questions`. Each entry's schema takes the
question's `prompt` as its `title` and the question's `description` as its `description`. It declares the optional
`description` member of an entry, the person's note, with its 2,000-character limit.

## 9. Explore: a helper on an option

An option of a `single` or `multiple` question may carry one helper:

```json
{ "id": "iso", "label": "Follow ISO 8601", "recommended": true,
  "explore": { "mode": "spike", "agent": "planner", "brief": "Show the change to week() that follows ISO 8601." } }
```

| Member | Rule |
|---|---|
| `mode` | `spike`, `implement` or `investigate`. The list is closed. |
| `agent` | A helper in the card's `child-sessions/v1` `agents`. |
| `brief` | Plain text, 1 to 2 KiB: what the helper does. The question and the option's label go with it. |

A set holds at most 3 explores, one an option. An explore whose `agent` the live card does not list, or a card without
`child-sessions/v1`, is **dropped**, and the option stays (fail closed, [ADR 0008](../../architecture/09-architecture-decisions.md)).

| Mode | Who starts the helper | When | Access tier | The report goes to |
|---|---|---|---|---|
| `spike` | the person, with Preview | before choosing. The set stays open. Choosing the option never starts it | `plan`, always | the person, in the helper's child thread |
| `implement` | the agent that asked | after the answer that chose the option is recorded. The client shows "If you choose this, …" and no button | the tier of the answer's message ([`access-tier-v1.md`](../access-tier-v1.md)) | the agent that asked |
| `investigate` | the agent that asked, when the person presses Dig deeper | the answer is sent back with `investigate` (section 6), and the set closes | `plan`, always | the agent that asked, which may ask a new set |

- A **spike** is a person's `start` of [`child-sessions/v1`](../child-sessions-v1.md), with `keepOpen: false`, the
  option's `brief` as its text and the tier `plan`. It counts against the helper's own limits. A refusal shows on the
  button. Pressing Preview again opens the same session.
- The agent MUST start an **implement** helper when the answer names its option. It starts it before its model reads
  the answer, and tells the model the session's id.
- An **investigate** helper reads and reports; it changes nothing. When its round ends, the agent reads the report and
  MAY ask a follow-up set.
- The client counts the previews and digs of a set, at most 3.

## 10. The agent's tool

An adam-rs agent's model asks through one tool, `questions`, with the arguments `{title?, intro?, questions[]}`. They
are the set of section 3 without `v` and `askId`, which the agent adds. The tool checks the set with `adam-questions` and returns a
check's error to the model to fix, before anything pauses. It replaces adam's older ask tool, its `Choices` form and its
plain-text fallback, in one hard cutover: no agent keeps the older tool.

## 11. In-process agents

adam can run inside the app instead of behind A2A. On the desktop the orchestrator embeds adam's engine through the
`embedded` feature of `orch-agent-adam` ([#889](https://github.com/vymalo/another-agentic-system/pull/889)). A phone
runs adam later, the same way. There is no A2A hop, so the set and the answer pass as **typed values** of the crate
`adam-questions`, never as data parts. Everything else stays the same:

- The same checks, from the same crate, with the same codes.
- The same events in the thread's log: `questions_asked` and `questions_answered`.
- The same interrupt to the app: the set in `metadata["vymalo.questions"]` and the same `responseSchema`.

So the stepper on the desktop and the phone is the cloud's stepper, drawn from the same values.

The embedded adapter MUST:

1. map the engine's "needs input" that carries a question set to `questions_asked`, and the interrupt;
2. hand the checked answer, as the crate's typed value, to the paused run, and record `questions_answered`;
3. start an explore helper as a child run on the same engine, under the tier section 9 gives its mode.

The phone's local loop has no orchestrator. It reads the same types from the engine and keeps the same rules: the same
checks, the same three outcomes and the same explore modes.

**Status.** Items 1 and 2 are built, on adam-rs v0.25.0, whose `adam-engine` gives a host the set and takes a typed
answer. `EngineAgentClient` lists `questions/v1` on its card. It reads `RunInfo::questions` (and
`EngineEvent::QuestionsAsked`) of a waiting run with the same reading the A2A mapping uses, and says it as one
`questions_asked` update before the `input_required` status, once for each `askId`. A set that breaks a rule is dropped,
and the words stay as one text question. The answer reaches the run through `Engine::answer_questions_with_files`, with
the files it names as file parts and no A2A part. The engine checks it again with the same crate. A refusal of the
engine is the same closed code, in `AgentError::AnswerRefused`, and the run keeps waiting. The 422 itself comes from the
orchestrator's check, before anything is written, as for an A2A agent. Not now resumes the run. A message that is both
an answer and anything else as data, an answer with no waiting task, and an answer that carries a model pick are
refused, never dropped. Item 3, the explore helper, is not built yet.

## Open points

- ❓ **A spike while the thread waits.** The orchestrator takes a new user message on a waiting thread as the answer
  ([the inbound table](../agui/inbound-ag-ui-core-input-continued.md)). That a child-session `start` sent then is not
  taken as the answer is *unverified*. Section 8 requires it; the orchestrator's slice proves it with a test first.
- ❓ **Files an agent made.** An attachment names a file id of the thread. Whether the files an agent stores get ids in
  the same space as a person's uploads is *unverified*. Until then, an agent attaches only files that have an id.
