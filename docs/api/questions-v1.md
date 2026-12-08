---
sidebarTitle: "Questions (v1)"
---

# A2A extension: questions (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/questions/v1`
- **Status:** ⚠️ partial · **proposed (2026-12-06)**, for the owner to accept. The orchestrator's A2A side is built
  (2026-12-07): the events, the interrupt, the answer and its checks. The web has its stepper (2026-12-07, [Questions in the chat](../../web/QUESTIONS.md)). The embedded adapter and the apps are not.
  The shape, the limits and the error codes here are the proposal.
- **Decided in:** [ADR 0129](../architecture/09-architecture-decisions.md) (proposed); the optional-extension pattern is
  [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** this system. **Served by:** agents that ask the person questions (adam-rs agents first). **Used by:**
  the orchestrator and the clients that draw the questions.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

This page is in two parts. This part holds the card, the question set and the limits. The answer, the checks and their
codes, the orchestrator's side, the agent's tool and the helpers on an option are in
[part 2](questions-v1/2-answers-and-helpers.md).

## Purpose

An agent sometimes needs the person to decide before it can go on. With this extension it asks a **question set**: one
to eight questions, each of a fixed kind, with proposed answers where they help. A client draws the set one question a
step, with Back, Skip and Next, a review and Send. The person can always write their own answer, attach files where a
question asks for them, and skip what is optional. The agent gets the answers as data, checked against the set.

Without the extension, an agent that needs input pauses with a line of text, and the person answers with a line of
text. That still works: a client that does not activate the extension, and an agent that does not list it, are
unchanged.

## Words

| Word | Meaning |
|---|---|
| **set** | The questions an agent asks at one pause, with one `askId`. The person answers a set all at once. |
| **question** | One step of the set: a prompt, a kind, and what the answer may be. |
| **option** | A proposed answer of a `single` or `multiple` question. |
| **Other** | The free-form answer beside the options. It is always offered. |
| **explore** | A helper attached to an option, which previews it, digs into it, or runs after it is chosen ([part 2](questions-v1/2-answers-and-helpers.md#9-explore-a-helper-on-an-option)). |
| **description** | An optional explanation, under one name everywhere: on a question (why it is asked), on an option (what it means), and on an answer entry (the person's note on why they answered so). |
| **skip** | A question left unanswered. Only a question that is not required can be skipped. |
| **Not now** | The person skips the whole set. The run goes on without the answers. |

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: the questions extension
  accDescr: A sequence diagram between the client, the orchestrator and the agent. The agent pauses with a question set, the client draws it, the person answers, the orchestrator checks the answer and sends it to the agent.
  autonumber
  participant C as Client (draws the steps)
  participant O as Orchestrator
  participant A as Agent (lists questions/v1)

  O->>A: SendStreamingMessage, A2A-Extensions: questions/v1
  A-->>O: status input-required: a text part and a data part (the set)
  O->>O: check the set, record questions_asked
  O-->>C: RUN_FINISHED, interrupt with the set and its responseSchema
  C->>C: the person answers step by step, then Send
  C->>O: run with resume {answers}
  alt the answer breaks a rule
    O-->>C: 422 {code}, nothing written
  else the answer is well formed
    O->>O: record questions_answered
    O->>A: SendStreamingMessage: the answer data part and a text summary
    A-->>O: working
  end
```

A set, as a client sees it:

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a question set
  accDescr: The states of a question set from the moment the agent asks to the moment the agent reads the answer.
  [*] --> Waiting: questions_asked
  Waiting --> Waiting: a step, Back, Skip, a spike (the set stays open)
  Waiting --> Waiting: resume refused with 422 (fix and send again)
  Waiting --> Answered: Send, the answer is well formed
  Waiting --> Skipped: Not now
  Waiting --> SentBack: Dig deeper on an option
  Waiting --> Answered: a message typed in the composer (answers as words)
  Waiting --> Cancelled: Stop
  Answered --> [*]: the agent reads the answers
  Skipped --> [*]: the agent goes on without them
  SentBack --> [*]: the agent digs, then may ask a new set
  Cancelled --> [*]
```

## 1. The card

An agent that asks question sets lists the extension in its card. It has no `params`: version 1 fixes the limits.

```json
{
  "capabilities": {
    "extensions": [
      { "uri": "https://agents.vymalo.com/a2a/extensions/questions/v1" },
      { "uri": "https://agents.vymalo.com/a2a/extensions/child-sessions/v1", "params": { "agents": [{ "name": "researcher" }] } }
    ]
  }
}
```

The orchestrator reads the live card for every message and caches nothing ([ADR 0008](../architecture/09-architecture-decisions.md)).
An option's `explore` needs `child-sessions/v1` too ([part 2](questions-v1/2-answers-and-helpers.md#9-explore-a-helper-on-an-option)).

## 2. Activation

A client activates the extension on a request with the header `A2A-Extensions`, as for every extension of this system.
The orchestrator activates it on every request to an agent whose live card lists it.

- **Activated:** the agent MAY pause with a set. The answer comes back as a data part.
- **Not activated:** the agent MUST NOT send a set. It pauses with a text question, as a plain A2A agent does, and reads
  the answer as text.

## 3. The question set

The agent pauses with the task state `input-required`. Its status message holds two parts, in this order:

1. **A text part**, readable on its own: the set's title and its questions as numbered lines, with the options. A client
   that ignores the data part shows it, and the person answers in words.
2. **A data part** of media type `application/vnd.vymalo.questions+json`, which holds the set.

```json
{
  "v": 1,
  "askId": "ask-7f3a",
  "title": "Before I book the offsite",
  "intro": "Six quick questions. You can skip the optional ones.",
  "questions": [
    {
      "id": "venue", "kind": "single", "prompt": "Which venue?",
      "options": [
        { "id": "ilomba", "label": "Ilomba Lodge", "description": "Beach, 12 rooms", "recommended": true,
          "attachments": [{ "fileId": "file-<thread>-<sha256>", "mediaType": "image/jpeg", "size": 184320, "filename": "ilomba.jpg" }] },
        { "id": "framotel", "label": "Hotel Framotel", "description": "Town centre, 14 rooms" }
      ]
    },
    { "id": "activities", "kind": "multiple", "prompt": "What should the team do?", "required": false, "max": 3,
      "options": [{ "id": "beach", "label": "Beach clean-up" }, { "id": "falls", "label": "Pirogue trip to the falls" }] },
    { "id": "day", "kind": "date", "prompt": "Which day?", "min": "2026-11-16", "max": "2026-11-27" },
    { "id": "budget", "kind": "number", "prompt": "Budget per person", "min": "20000", "max": "150000", "step": "5000", "unit": "EUR",
      "description": "Travel is not included." },
    { "id": "notes", "kind": "text", "prompt": "Anything I should know?", "required": false, "multiline": true },
    { "id": "guests", "kind": "file", "prompt": "The guest list", "required": false, "mediaTypes": ["text/csv", "image/*"], "maxFiles": 4 }
  ]
}
```

### The set

| Member | Rule |
|---|---|
| `v` | `1`. Any other value refuses the set. |
| `askId` | The agent assigns it: 1 to 64 characters of letters, digits and `- _ . :`. It is unique in the task. |
| `title` | Optional. Plain text, 1 to 80 characters, one line. |
| `intro` | Optional. Markdown, at most 2 KiB, shown before the first question. |
| `questions` | 1 to 8 questions. Their `id`s are unique in the set. |

### A question

| Member | Rule |
|---|---|
| `id` | 1 to 64 characters of letters, digits and `- _ . :`. |
| `kind` | One of the six kinds below. The list is closed: a client that meets another kind refuses the set. |
| `prompt` | Plain text, 1 to 200 characters, one line. |
| `description` | Optional. Markdown, at most 2 KiB, shown under the prompt: why the agent asks, or what the answer changes. |
| `required` | Optional, `true` by default. A required question cannot be skipped. |
| the kind's members | Below. A member another kind defines refuses the set. |

### The kinds

| Kind | The person | Members | The answer holds |
|---|---|---|---|
| `single` | picks one option, or writes Other | `options` (2 to 20) | one option id, or `other` |
| `multiple` | picks several options, and may write Other | `options` (2 to 20); `min` and `max`, whole numbers | option ids, and `other` if written; their count is from `min` to `max` |
| `text` | writes | `multiline` (default `false`), `maxLength` (1 to 2,000, default 2,000) | `value`, a string |
| `number` | types a number | `min`, `max`, `step` and `unit` (1 to 16 characters), all optional | `value`, a decimal string |
| `date` | picks a day | `min` and `max`, optional | `value`, `YYYY-MM-DD` |
| `file` | attaches files | `mediaTypes` (1 to 8, such as `image/*`), `maxFiles` (1 to 4, default 1) | `files`, file ids |

- **Numbers are decimal strings**, such as `"12.5"`: an optional `-`, digits, an optional `.` and digits, at most 30
  characters. A2A carries a data part as a protobuf `Struct`, whose numbers are doubles, so a string keeps the value
  exact. `step` counts from `min`, or from 0 when there is no `min`.
- **`multiple`**: `min` is 1 by default for a required question and 0 for an optional one. `max` is the number of
  options plus one by default (Other counts as one choice). `0 ≤ min ≤ max`, and `max ≥ 1`.
- **Dates** are calendar days with no time and no zone. `min ≤ max`.
- The older kinds map onto these. A yes-or-no and a rating are `single`. A picture choice is `single` with
  attachments. A long list is `single`, and a client adds a search field past 8 options. Ranking is not a kind.

### An option

| Member | Rule |
|---|---|
| `id` | As a question's `id`, unique in its question. |
| `label` | Plain text, 1 to 120 characters, one line. |
| `description` | Optional. Plain text, at most 300 characters. |
| `recommended` | Optional, `false` by default. At most one option of a `single` question is recommended. A client SHOULD choose it at first and mark it. |
| `attachments` | Optional. 1 to 4 file references; a set holds at most 16. |
| `explore` | Optional. A helper on the option: [part 2](questions-v1/2-answers-and-helpers.md#9-explore-a-helper-on-an-option). |

An **attachment** is a file reference of [`file-refs/v1`](file-refs-v1.md): `{fileId, mediaType, size, filename?}`.
`fileId` is `file-<thread>-<sha256>` and MUST name a file of the same thread. A client draws a picture (PNG, JPEG, GIF
or WebP) as a thumbnail and any other file as a chip with its type. It fetches the bytes the way it fetches any file of
the thread ([`files.md`](files.md)), never from a link in the set.

## 4. The limits

| What | Limit |
|---|---|
| Questions a set | 1 to 8 |
| Options of a `single` or `multiple` question | 2 to 20 |
| `title` | 80 characters |
| `prompt` | 200 characters, plain text |
| `intro`, a question's `description` | 2 KiB each, Markdown |
| Option `label` | 120 characters |
| Option `description` | 300 characters |
| Attachments | 4 an option, 16 a set |
| `explore` | 1 an option, 3 a set; `brief` 2 KiB |
| Other, and a `text` answer | 2,000 characters |
| An answer entry's `description` (the person's note) | 2,000 characters, plain text |
| Files of a `file` answer | 1 to 4 (`maxFiles`) |
| A set, as JSON | 64 KiB |
| An answer, as JSON | 16 KiB |

The orchestrator lists these numbers in `getAgentCapabilities`, under `custom["vymalo.questions"]`. It does so for an
agent whose live card lists the extension, so a client can check a draft before it sends it.

## 5. The rest of the contract

[Part 2](questions-v1/2-answers-and-helpers.md) holds the answer, the checks and their codes, and the orchestrator's events
and its 422. It also holds the agent's tool `questions`, the three explore modes, and agents that run in process.
