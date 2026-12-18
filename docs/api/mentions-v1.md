# A2A extension: mentions (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/mentions/v1`
- **Status:** ✅ built · **contract accepted (2026-10-02, on the owner's delegation); the orchestrator's side is built (2026-10-02,
  MVP slice 10):** the checks, the `user_message` event and the job's mentioned set, the metadata to an agent that lists the
  URI, the capabilities key and the projection. The owner may revisit anything here. **Built 2026-10-03 (PR-21, [#132](https://github.com/vymalo/another-agentic-system/pull/132)):** `ask_agent`
  and, with it, the `coordinate` member (below). **Built 2026-10-03:** the web's composer (#129) and the web's drawing of asked
  agents (PR-22, [#134](https://github.com/vymalo/another-agentic-system/pull/134)); the agent side that asks the mentioned agents is adam-rs's generic MCP client calling `ask_agent` (the scenario
  `dev/mentions-e2e.sh` runs the chat agent of the pinned image, on a scripted model).
- **Decided in:** [ADR 0026](../architecture/09-architecture-decisions.md) and its status note (the
  references, who coordinates: option A); the optional-extension pattern is
  [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** the orchestrator. **Used by:** agents that coordinate other agents (`adam-agent` and adam-coder first).
  Coordination itself is the tool [`ask_agent`](thread-tools-v1/ask-agent.md#ask_agent) of `thread-tools/v1`.

## Purpose

The owner's example: "Help me understand football in Europe from 2011 till 2019. @researcher first check for data from
that period and @browser you look for pictures to illustrate this experiment. And then @coder will plot the whole
thing." The orchestrator has no model, so it cannot read "first … and … then"; the addressed agent can. What the
orchestrator can do is make sure **who was meant** is not a guess: the composer sends **structured references**, the
orchestrator checks them against the registry before anything is written, and the addressed agent receives them.

An agent whose card does not list the extension gets the message text as it is, with the labels in it, and nothing else;
the web says so before the person sends. The rest of this page is for agents that do list it.

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: A2A extension
  accDescr: A sequence diagram, between Web (composer), Orchestrator, Agent registry, Event log, Addressed agent (lists mentions/v1, thread-tools/v1), Mentioned agent.
  autonumber
  participant W as Web (composer)
  participant O as Orchestrator
  participant R as Agent registry
  participant L as Event log
  participant A as Addressed agent (lists mentions/v1, thread-tools/v1)
  participant B as Mentioned agent

  W->>O: message text + forwardedProps["vymalo.mentions"] [{agentId, label, start, end, cardUrl}]
  O->>O: shape, labels, offsets, overlaps (400 or 422, nothing written)
  O->>R: resolve each agentId, check the person may invoke it (422, 503)
  O->>L: user_message {text, mentions}
  O->>O: the job's mentioned set gains the agents
  O->>A: message, metadata mentions/v1 {mentions: [{agentId, name, label, start, end, cardUrl}], coordinate: {tool: ask_agent}}
  A->>A: reads the text and the references: who does what, in which order
  A->>O: thread-tools: tools/call ask_agent {agent: "mock-researcher", message}
  O->>B: a child task on the same thread, steps nested under the asking step
  B-->>O: its answer
  O-->>A: the tool result
  A-->>O: completed, the answers combined
```

A mention goes through these, from the composer to the agent:

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: A2A extension
  [*] --> Chosen: the person picks an agent from the list after "@"
  Chosen --> Dropped: the label is edited away or the text changes it: no reference at send
  Chosen --> Sent: the message goes with start and end recomputed in the text as it is
  Sent --> Refused: malformed (400), a bad label or offsets, an unknown or moved agent, an agent the person may not invoke (422), the registry down (503)
  Sent --> Recorded: the reference is in user_message.mentions
  Recorded --> PlainText: the addressed agent does not list mentions/v1: the label stays in the text
  Recorded --> Delivered: the addressed agent lists it: metadata under the URI
  Delivered --> Asked: the agent calls ask_agent for it (a mentioned agent only)
  Asked --> [*]
  Dropped --> [*]
  Refused --> [*]
  PlainText --> [*]
```

## 1. The card

The agent lists the extension in `capabilities.extensions`:

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/mentions/v1",
 "description": "Reads the agents a person mentioned in a message, and asks them.",
 "required": false}
```

The orchestrator reads the card on **every send** (never cached) and fails closed: the extension is used when the URI is
listed exactly (no other version, no trailing slash, no other case). It carries no `params`. The AG-UI capabilities
document lists the URI under `custom`, so the composer can warn before sending ([`agui.md`](agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)).

## 2. A mention

A **reference** is an object with exactly these members:

| Member | Required | Meaning |
|---|---|---|
| `agentId` | yes | The id the registry gives the agent ([ADR 0022](../architecture/09-architecture-decisions.md)). The identity of the mention: **the label is never read as one**. An id that is an **alias** of an agent ([ADR 0049](../architecture/09-architecture-decisions.md)) is accepted and written as the agent's own id: a person who types `@coder` for the agent now called `adam` mentions `adam` (the label stays what they typed). |
| `label` | yes | The text shown for it, as it stands in the message: `@` and 1 to 63 more characters, at most 64 UTF-16 code units in all. A person may see `@researcher` for the agent `mock-researcher`. |
| `start`, `end` | yes | Where the label sits in the message `text`: **UTF-16 code units**, `start` inclusive, `end` exclusive, `0 <= start < end <= length`. |
| `cardUrl` | no | The agent's card URL as the composer saw it in the agent list. When given it must equal the registry's, which catches an agent that moved between the list and the send. |

### Offsets are UTF-16 code units

`text[start:end]` counted in **UTF-16 code units** is the label. This is what a JavaScript string indexes
(`String.prototype.slice`, `selectionStart`, `Intl.Segmenter`): the web composes the message in a JS string, and it is the
only producer. Counting in code points (`Array.from`) would need a conversion at the place where a mistake is silent (an
emoji before the mention moves every later offset by one); counting in UTF-8 bytes would need an encoder for nothing. Rust
reads it with `str::encode_utf16` or by adding `char::len_utf16`, which is a loop, not a risk. It is also the default of
the Language Server Protocol, for the same reason ([verified](mentions-v1/4-what-the-agent-receives.md#verified-and-unverified-2026-10-02)).

- An offset **must not fall inside a surrogate pair** (a code unit that is a low surrogate preceded by a high one): a
  reference whose `start` or `end` does is refused (422).
- Offsets are **not** moved to grapheme boundaries: a label that begins or ends inside a combining sequence is the
  producer's problem, and the label check below catches a wrong one.
- `text-stream/v1` counts UTF-8 bytes because its producers are Rust agents; the two are different contracts for different
  producers, and neither is the other's default.

## 3. Where a mention enters, and what is checked

The web sends, on the run that carries the user message (AG-UI,
[`agui.md`](agui/reasoning/inbound-ag-ui--core-input.md#inbound-ag-ui--core-input), [Mentions](agui/forks/mentions.md#mentions)):
`forwardedProps["vymalo.mentions"] = [reference, …]`. Before **anything** is written the orchestrator checks:

| Check | Refused as |
|---|---|
| The member is an array of at most 16 references, each exactly the members above, of the right types | **400** |
| `label` begins with `@` and has 2 to 64 UTF-16 code units; `text[start:end]` equals it (in UTF-16 code units); `start < end`; offsets not inside a surrogate pair | **422** |
| References sorted by `start` and not overlapping | **422** |
| Every `agentId` is known to the live registry (`Ok(None)` is unknown) | **422** "unknown agent '<id>' in mentions" |
| `cardUrl`, when given, equals the registry's | **422** "the card of '<id>' moved; refresh the agent list" |
| The person's role may invoke the agent (`agent.invoke`, [ADR 0033](../architecture/09-architecture-decisions.md)) | **422** "you may not use '<id>'" |
| No reference names the thread's own agent (the one that reads the message) | **422** "an agent cannot be mentioned in its own thread" |
| The registry cannot answer | **503**, retryable; nothing is written |

The checks run in the order of the table, and for each reference in the order of the array, with one exception: **the
person's roles are asked before the registry** (what a person may invoke does not depend on the registry, as for the
thread's own agent), so a person whose role names some agents only is told "you may not use '<id>'" for any id outside
them, listed or not, and learns nothing of what the registry lists. An `agentId` that cannot be an agent's id
(`^[a-z0-9][a-z0-9-]{0,62}$`, the form every source holds its ids to) is unknown without asking the registry. A reference
the run carries when it has **no message** to put it on (an A2UI action, a cancel, an attach to a run) is checked for its shape
(400) and ignored with a warning.

The `agent.invoke` rule is also checked when the agent is asked ([`ask_agent`](thread-tools-v1/ask-agent.md#ask_agent)), because a
role can change between the message and the ask.

A reference that passes is stored **as sent** in the `user_message` event (`mentions`, omitted when empty), shown on the
message as chips (`TEXT_MESSAGE_START.metadata["vymalo.mentions"]`) and added to the **job's mentioned set**: the agents
the addressed agent may ask in this job. The set belongs to the job: the next job starts with the mentions of its own
message. A message sent while a job runs ([ADR 0036](../architecture/09-architecture-decisions.md)) adds its
mentions to the running job's set, and an agent that lists the extension receives them with that message. A Stop & send
carries its mentions to the next job: the text that job starts with is the stopping messages joined by a blank line, so each
message's references are moved by the UTF-16 length of what stands in front of it (at most 16 references are kept in all; the
`user_message` events keep each reference as its own message was sent).

## More of this page

These sections are on pages of their own:

- [4. What the agent receives](mentions-v1/4-what-the-agent-receives.md#4-what-the-agent-receives)
- [5. In the log and on screen](mentions-v1/4-what-the-agent-receives.md#5-in-the-log-and-on-screen)
- [Verified and unverified (2026-10-02)](mentions-v1/4-what-the-agent-receives.md#verified-and-unverified-2026-10-02)
