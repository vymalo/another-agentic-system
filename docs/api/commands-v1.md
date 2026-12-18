# A2A extension: commands (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/commands/v1`
- **Status:** 🧪 experimental · **proposed (2026-11-19).** The feature is the owner's decision of 2026-11-14 (adam-rs
  [ADR 0044](https://github.com/vymalo/another-adam-rs/blob/1b32453f42d2c7533e081e600c58c1461055b2d3/docs/decisions/0044-paged-tools-a-stable-prompt-prefix-a-plan-skills-commands-and-project-context.md), decision 9, which puts this contract here);
  the shape of this page is proposed with [ADR 0079](../architecture/09-architecture-decisions.md).
  **Built:** on the agent's side, adam-rs — the card entry
  (`crates/adam-a2a/src/extensions.rs`, `COMMANDS_EXTENSION`, `CommandInfo`, `ExtensionConfig::commands`) and the invocation
  and expansion (`crates/adam-a2a-runtime/src/commands.rs`); on the orchestrator's, the reading of the card into a typed
  offer and the AG-UI capabilities document (slice 11 of [ADR 0067](../architecture/09-architecture-decisions.md),
  2026-11-19); the web's `/` menu is built (`web/src/features/commands`, `web/src/features/slash`, proven on the web's mock server). Neither half has run against the other: nothing here was
  proved against a live agent. (Since 2026-11-27 `dev/commands-e2e.sh` is written to prove the card, the capabilities document and the expansion against the real coder; CI has not run it yet.)
- **Decided in:** [ADR 0079](../architecture/09-architecture-decisions.md), and adam-rs
  [ADR 0044](https://github.com/vymalo/another-adam-rs/blob/1b32453f42d2c7533e081e600c58c1461055b2d3/docs/decisions/0044-paged-tools-a-stable-prompt-prefix-a-plan-skills-commands-and-project-context.md) decision 9; the optional-extension pattern is
  [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** this system. **Served by:** agents that hold prompt templates of their own (adam-rs agents, from their
  `commands/` folder). **Used by:** the orchestrator, to list them to the web; the web, to draw a `/` menu and insert the text.

## Purpose

An agent knows how it wants to be asked for some things: review a change, explain a file, run the tests. Those are its own
prompt templates, and a person should be able to pick one instead of remembering its wording. The extension is how the agent
says which ones it serves, and how a message invokes one.

It is deliberately small. The card lists names, descriptions and hints. A message invokes a command **as text** — `/<name>`
and the arguments — and the agent expands the template where the message arrives. Nothing is negotiated per message, nothing is
stored, and a client that does not know the extension talks to the agent exactly as before: a `/`-prefixed word it did not
offer is plain text.

An agent whose card does not list the extension is unchanged, and so is a client that never reads the card.

## Who does what

| Part | Does |
|---|---|
| **Agent** | Lists the extension with the commands it serves, sorted by name, each with a description and an optional argument hint. Reads `/<name>` at the start of a message (or the metadata form, when the request activated the extension), expands its own template, and refuses a name it does not serve or an expansion that does not fit. Says nothing about it in the answer beyond what the template says. |
| **Orchestrator** | Reads the card live and carries the offer in the AG-UI capabilities document, so the web can draw its menu before anything is sent. **Sends nothing for this extension**: no activation, no metadata, no expansion. The command is the person's text, which it logs and sends like any other message. |
| **Web** | Draws a `/` menu from the capabilities document when, and only when, the agent's card lists the extension with well-formed params. Inserts the text a person picks into the composer. Sends it as the message's text, as typed. |

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: A2A extension
  accDescr: A sequence diagram, between Person, Web (composer), Orchestrator, Event log, Agent (card lists commands/v1).
  autonumber
  actor P as Person
  participant W as Web (composer)
  participant O as Orchestrator
  participant L as Event log
  participant A as Agent (card lists commands/v1)

  W->>O: capabilities of the agent
  O->>A: read the card (live, never cached)
  A-->>O: commands/v1 with the commands it serves
  O-->>W: the list, under the extension's URI
  W->>W: the slash menu lists them, nothing is sent yet
  P->>W: picks review and types the arguments
  W->>W: inserts /review and the arguments
  P->>W: sends
  W->>O: POST run, the message's text as typed
  O->>L: user_message with the text
  O->>A: SendStreamingMessage, no activation of commands/v1
  A->>A: reads /review, expands its own template
  A-->>O: the answer the template asked for
  O->>L: agent_message
```

One message, as the agent reads it:

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: A2A extension
  [*] --> Plain: the text does not begin with a name the agent serves
  [*] --> Invoked: "/name" at the start, or metadata[URI].command with the extension activated
  [*] --> Literal: "//name" for a name the agent serves
  Literal --> Stored: "/name", one slash dropped, nothing expanded
  Invoked --> Expanded: the agent substitutes $ARGUMENTS, $1 to $9 and $$
  Invoked --> Refused: a name it does not serve, arguments over 4 KiB, an expansion over 32 KiB or blank (invalid params)
  Invoked --> Unavailable: a remote command whose source cannot be asked (unavailable, not invalid params)
  Invoked --> Plain: a message carrying a form's answer is never a command
  Expanded --> Stored: the expanded text is the message the agent works on
  Plain --> Stored
  Refused --> [*]: nothing is written
  Unavailable --> [*]: nothing is written
  Stored --> [*]
```

## 1. The card

The agent lists the extension in `capabilities.extensions`:

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/commands/v1",
 "description": "Serves prompt templates a message can invoke by name.",
 "required": false,
 "params": {"commands": [
   {"name": "explain", "description": "Explains a file."},
   {"name": "review", "description": "Reviews a change.", "argumentHint": "<repo>"}
 ]}}
```

| Param | Meaning |
|---|---|
| `commands` | Required. A non-empty array of commands, each an object with `name`, `description` and an optional `argumentHint`. |
| `commands[].name` | Required. The word a message invokes: not empty, without whitespace, and never starting with the `/` that invokes it. `[a-z0-9_-]` is adam's own shape; the contract does not fix an alphabet beyond those rules. |
| `commands[].description` | Required. A string that is not blank: what the command does, for the person to read (untrusted card text, drawn as text). |
| `commands[].argumentHint` | Optional. A string shown after the name in the composer, so a person knows what to type (`<repo>`, a sentence). Absent when the command takes nothing. |

`required` stays `false`: a client that does not know the extension must still be able to talk to the agent.

The list is **sorted by name, each name once**. A card that lists them out of order, or a name twice, is still read: a client
sorts and keeps the **first** entry of a name. Unknown members of the entry and of the params are ignored.

The orchestrator reads the card on **every request for the capabilities document** (never cached, ADR 0008) and fails closed: the
extension is used when the URI is listed exactly (no other version, no trailing slash, no other case) **and** `params` are
well-formed as above. A card with bad `params` — no `commands`, an empty array, an entry that is not an object, a missing or
empty `name` or `description`, a name with whitespace or a leading `/`, an `argumentHint` that is not a string — is a card that
does not list it. The capabilities document then carries no key at all
([`agui.md`](agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)), so the web draws no menu; it never guesses.

## 2. Activation

The extension is activated by naming its URI in the `A2A-Extensions` request header and, on a message, in
`message.extensions`, as for any extension (ADR 0008).

**The text form needs no activation.** A message whose text begins with `/<name>` for a name the agent serves is the invocation
whether or not the extension is activated, because the text is the person's own and is sent as it stands. That is why the
orchestrator activates nothing: it does not read the text as a command, so it has nothing to announce.

Activation buys the **metadata form** ([section 3](#3-the-invocation)) and nothing else: a request that did not activate the
extension has its `metadata[<uri>]` ignored, so a client cannot name a command without having said it understands one.

## 3. The invocation

A message invokes a command in one of two ways.

**The text form** — any message, activated or not:

| The text | The agent reads |
|---|---|
| `/review acme/widgets` | `review` with the arguments `acme/widgets` (the rest of the text, trimmed). |
| `/review` | `review` with no arguments. |
| `/review\nacme/widgets` | the same as the first line: the name ends at whitespace, the rest is the arguments, trimmed. |
| `/tmp is full` | plain text: `tmp` is not a command the agent serves, so nothing is invoked. |
| `//review` | the literal text `/review`: one slash is dropped and nothing is expanded. This is how a person writes a command's name without invoking it. |
| `please /review it` | plain text: the name is only read at the **start** of the message. |

A `/word` that is not a served name is plain text and reaches the agent as it was written. Only `//name`, for a **served**
name, is the literal escape; `//word` for anything else is plain text too.

**The metadata form** — only when the request activated the extension:

```json
{"message": {
  "role": "user",
  "messageId": "msg-01936f1c-7a2e-7000-8000-00000000004b",
  "contextId": "01936f1c-3b00-7000-8000-000000000001",
  "parts": [{"text": "acme/widgets"}],
  "extensions": ["https://agents.vymalo.com/a2a/extensions/commands/v1"],
  "metadata": {"https://agents.vymalo.com/a2a/extensions/commands/v1": {"command": "review", "arguments": "acme/widgets"}}
}}
```

| Member | Meaning |
|---|---|
| `command` | Required. A name the agent serves, matched exactly. Unknown members are ignored. |
| `arguments` | Optional. The argument text, as the person typed it. Absent or `null`: none. Not a string: refused. |

**A name the agent does not serve is refused** with an A2A `invalid params` error before anything is written, in both forms when
the message carries the metadata member. A `/word` in the text that is not served is not a refusal: it is plain text.

**A message that carries a form's answer is never a command.** An A2UI `action` part is a person's click on a form, and its text
is not read as `/name`; a metadata command beside it is `invalid params`. So a value a person typed into a form can never become
an invocation by accident.

The two forms expand the same template. **The metadata member wins**: a message that carries it is that command, whatever its
text begins with. A client uses one form; the orchestrator uses the text form only ([section 5](commands-v1/4-the-expansion.md#5-the-orchestrator)).

## More of this page

These sections are on pages of their own:

- [4. The expansion](commands-v1/4-the-expansion.md#4-the-expansion)
- [5. The orchestrator](commands-v1/4-the-expansion.md#5-the-orchestrator)
- [6. The web](commands-v1/4-the-expansion.md#6-the-web)
- [7. Security](commands-v1/4-the-expansion.md#7-security)
- [What this does not do](commands-v1/4-the-expansion.md#what-this-does-not-do)
- [Conformance](commands-v1/4-the-expansion.md#conformance)
- [Verified and unverified (2026-11-19)](commands-v1/4-the-expansion.md#verified-and-unverified-2026-11-19)
