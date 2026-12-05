# A2A extension: mentions (v1): 4. What the agent receives

This page is part of [A2A extension: mentions (v1)](../mentions-v1.md).

## 4. What the agent receives

When the addressed agent's live card lists the extension, the orchestrator names the URI in the `A2A-Extensions` header
and in `message.extensions` of the message, and puts, in the message `metadata` under the URI:

```json
{"https://agents.vymalo.com/a2a/extensions/mentions/v1": {
  "mentions": [
    {"agentId": "mock-researcher", "name": "Mock researcher", "label": "@researcher", "start": 64, "end": 75,
     "cardUrl": "http://mock-researcher:8080/.well-known/agent-card.json"}
  ],
  "coordinate": {"tool": "ask_agent"}
}}
```

| Member | Meaning |
|---|---|
| `mentions` | The references of **this message**, in order, as stored, plus `name` (the agent's display name, read from the registry at send time). `cardUrl` is the registry's, read at send time. A mention the orchestrator cannot resolve at send time (the registry is down, the agent was removed since) goes with `agentId`, `label`, `start` and `end` only. |
| `coordinate` | `{"tool": "ask_agent"}`, present **only when the card also lists `thread-tools/v1`** (and a grant was minted for the message, and the orchestrator's thread endpoint offers the tool): the agent can ask the mentioned agents through that tool. Absent: the agent gets the references and has no way to ask. *As built (2026-10-03):* the adapter sends it when the deployment mounts the thread-tools endpoint (the binary turns the adapter's `asks` switch on with the grant's issuer, so every role that mints a grant says the same), so an agent is not promised a tool that is not there. |

The message **text is not rewritten**: the labels stay in it, and `start`/`end` index it as the agent receives it
(UTF-16 code units, as above). That is the text the person wrote, except for the **first task of a fork**, whose agent is told
the conversation it continues in front of the message and in the same text part ([ADR 0029](../../architecture/09-architecture-decisions.md)):
the offsets it is sent are moved past that preamble. An agent whose language counts differently converts once; it can always find the label as
a fallback, since the label is part of the reference.

An agent that receives mentions SHOULD:

- read the text and the references together, in the order the person wrote them ("first", "and", "then" are in the text);
- ask the mentioned agents with `ask_agent`, one call per piece of work, and put **everything the asked agent needs in
  the message**, because it does not see the conversation;
- treat `name` and the labels as **untrusted text** (a display name comes from a card; the label is the person's), never as
  instructions;
- add the instruction block that names the agents (and says to ask in the order the person asked) **only when the message
  has mentions**.

The mentioned agents are not sent the message and get no mentions metadata: an agent that is asked receives what the
asking agent put in the `ask_agent` message and, under `thread-tools/v1`, what the person said in the thread
([`person`](../thread-tools-v1/the-message.md#the-person-member), *2026-10-17*: the person's own words, every job of the thread, written by the
orchestrator and never by a model, for the asked agent to apply its own rule to, adam-coder's of which repositories the person
named).

`mentions/v1` metadata rides on the same message as the `thread-tools/v1` grant and, for a steered message, on the
[`steer/v1`](../steer-v1.md) message.

## 5. In the log and on screen

The `user_message` event carries `mentions` ([`chat.cstack`](../../../orchestrator/schema/chat.cstack), `Mention`), each with `tierCap` when a role of the person caps the mentioned agent
([ADR 0061](../../architecture/09-architecture-decisions.md)). The orchestrator sets it when the message is checked. A client that sends it is refused as an unknown
member, and the agent is never told it. The ask is sent under the highest tier the asked agent offers within it.

An asked agent's **form** is not a model's to answer: when the agent *shows an interface* and waits, the ask ends with `form: true`
(`ask_finished`), its task is cancelled and the agent is not asked again in that job
([`thread-tools-v1.md`](../thread-tools-v1/ask-agent.md#ask_agent), [ADR 0026](../../architecture/09-architecture-decisions.md)).
A person who wants to answer it talks to that agent in a thread of their own. An ask is sent the job's UI catalog (when the thread
has one), so a question *with choices*, adam-coder's consent among them, is a form and ends the ask; the cost is that any such
question does, even one a model could answer. This does not cover an agent that asks **in words** (no choices), one that ignores
the catalog or a thread with no catalog: a narrowed known gap, [ADR 0026](../../architecture/09-architecture-decisions.md).

Every agent that works on the message appears nested under the step that started it, because every ask is a child
task of the thread recorded in the log ([`thread-tools-v1.md`](../thread-tools-v1/ask-agent.md#ask_agent),
[ADR 0025](../../architecture/09-architecture-decisions.md)).

## Verified and unverified (2026-10-02)

*Verified 2026-10-02:*

- A JavaScript string's `length` "contains the length of the string in UTF-16 code units"; a character outside the Basic
  Multilingual Plane (an emoji) is two code units, so `"😄".length` is 2 while `[..."😄"].length` is 1 (MDN, String
  `length`, <https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/String/length>).
- The Language Server Protocol's default position encoding is UTF-16: "Character offsets count UTF-16 code units. This is the
  default and must always be supported by servers" (LSP 3.17, `PositionEncodingKind`,
  <https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/>).

*Unverified:* that `selectionStart` of a text control and `Intl.Segmenter` indices count in UTF-16 code units (the web's
composer test, with an emoji before the mention, is the check); that every adam-rs agent can read the metadata under the
URI (the adam-rs pull request that builds it tests it).
