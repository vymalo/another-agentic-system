# A2A extension: locale (v1): 6. The orchestrator

This page is part of [A2A extension: locale (v1)](../locale-v1.md).

## 6. The orchestrator

The client sends the tag on the run that carries the message: `forwardedProps["vymalo.locale"] = "fr-FR"`. `null` or no
member: no hint, nothing activated. Before **anything** is written the orchestrator checks:

| Check | Refused as |
|---|---|
| The member is a string that is a BCP 47 tag | **400** "vymalo.locale must be a BCP 47 language tag, for example en-GB" |

That is the only check. There is no cap, no role, no card read at this point: a hint is never a reason to refuse a message, and
the card is read at the send, as it is for every other extension.

| The message is | Its locale |
|---|---|
| the person's message in the web: a first message, a follow-up, a Stop & send (the held text of it included) | the tag the run named |
| a **steer** into a running task, and the delegation a refused steer becomes | the tag the run named |
| a **fork's first message** (`POST /api/threads/{id}/fork`'s `locale`, or a run's `vymalo.locale` when the fork is made by it) | the tag the request names, as its `tier` is |
| an **edit** (`replace`) that names none | the tag of the message it replaces, as its `tier` is |
| a **redelivery** of a message that never reached the agent | the tag its `user_message` recorded: the log is the state |
| a message from the **MCP surface**, and a person's **start of a child session** | none: neither request has a member for one |
| the orchestrator's own: a rework of the gate, a verifier's task, an `ask_agent` child task | none: the screen's language is not the core's, and a child task is the agent's own business |
| an **A2UI action** | none: an action is a gesture on a surface, not a message of a screen |

**The log records it, and nothing else does.** The `user_message` carries `locale` (omitted when the message names none), so
an export shows what the agent was told and a replay sends the same message. **The projection adds nothing**: no
`vymalo.locale` on a frame, no activity, no badge. That is the one place this extension does not copy the tier, and
deliberately: the tier is shown in the interface, a locale need not be — but both are recorded, because **the log is the
state**, and a hint that changes the agent's words must be replayable. Everything that continues a message continues its
hint: a redelivery carries it, a fork's first message and an edit carry their own or the replaced one's, and a message that
names none carries none.

**At the send**, the dispatcher puts the row's tag on the request and the adapter reads the card again for that very call: a
card that lists the extension gets the tag, a card that does not list it — or lists it badly — gets the plain message. The
dispatcher does not fail the job for a locale, and the adapter never refuses a message over one.

## 7. Security

- **A hint is not a boundary, and not a promise.** The agent may ignore it; the orchestrator cannot see inside a task and does
  not try. Nothing is enforced, so nothing can be enforced *wrongly*.
- **It never grants anything.** A locale changes no tool, no credential, no tier, no scope, no audience. An agent that reads
  it as a permission has a defect.
- **The agent's own words never fill a high-risk string.** This is the rule of this extension, and it is a **client rule, not a
  prompt**. A model that writes German barely must not be able to produce the text of a consent screen, the label of a button
  that spends money, or the wording of a payment. So:
  - a **trusted component**'s label and its fields are the client's own reviewed strings, per language, and the agent names the
    component and never its words ([`trusted-components-v1.md`](../trusted-components-v1.md));
  - **payments, consent and any legal text** are the client's static, reviewed strings, translated by people, never by the
    agent, whatever language the hint names;
  - everything the agent writes is drawn as the person's text — Markdown, sanitized — and never as interface chrome.
- **The tag is untrusted input.** It is validated (a length bound, ASCII only, the grammar's productions), refused rather than
  passed through, and never used to build a path, a key or a query. It travels in one metadata member and in one header.
- **What the log holds is the tag, and only the tag.** The `user_message` records it — a BCP 47 tag the validator bounded and
  checked, never a free string — so an export and a fork carry it, as they carry the tier. It is not shown in the interface,
  it is not a title, a description or a search word (the search index folds the messages' text, not their members), and it is
  never used to build a path, a key or a query.

## What the build changes

| Place | Change |
|---|---|
| Orchestrator | the closed, validated `LocaleHint` and `LocaleListing` (`crates/core/src/locale.rs`), the card read and the activation (`crates/agent-a2a/src/locale.rs`), `locale` on `SendRequest` and on the `delegate`/`steer` outbox rows, the `forwardedProps` key and its **400** (`crates/app/src/locale.rs`, `crates/surface-agui`), the scenario `dev/locale-e2e.sh` |
| [`agui.md`](../agui.md) | the inbound key, and the statement that nothing of it is projected |
| [`extensions.md`](../extensions.md), [`README.md`](../README.md) | the row |
| Web | the tag the page is drawn in, `document.documentElement.lang`, on the run that carries a message (`web/src/features/locale/lib/locale.ts`, `web/e2e/locale.spec.ts`), and **the picker** of the deployment's `ui.languages`, the choice kept in the browser and `<html lang>` following it before the first paint (ANR-957) |
| adam-rs | reads the tag and answers in it (**built**, *verified 2026-11-27*: at `9f90f1e` `crates/adam-service/src/config.rs:366` reads `DEFAULT_LOCALE` and `serve` lists `locale/v1` with it; the stack's `chat` sets it) |

## Conformance

What a build is tested for (the orchestrator's `dev/locale-e2e.sh` plays the client and a WireMock agent plays the agent
side):

- a card that does not list the URI gets no header, no `message.extensions` and no metadata, and the request is what it is
  today, for a message that names a locale as for one that names none;
- a message that names no locale activates nothing, on an agent that lists it, and carries no member at all;
- a card that lists the URI with a `locale` that is not a tag offers nothing, and a message to it is sent plain;
- a tag that is not a BCP 47 tag is **400** and nothing is written; a tag is accepted whatever the case of its subtags;
- the tag reaches the agent in the metadata under the URI, with the URI in the header and in `message.extensions`;
- the log records it **once**, on the `user_message` (omitted when the message names none), an export of the thread holds it
  there and nowhere else, and the AG-UI stream has no `vymalo.locale` and no activity for it;
- a redelivery carries the tag its `user_message` recorded, a fork's first message carries the one its request names, and an
  edit that names none carries the replaced message's.

## Verified and unverified (2026-11-22)

*Verified 2026-10-01* against the A2A specification, as recorded in
[`steps-v1.md`](../steps-v1/3-the-report.md#verified-and-unverified-2026-10-01) and not re-read for this page: extensions are declared in the
card's `AgentCapabilities` with `uri`, `description`, `required` and optional `params`; a client activates one with the
`A2A-Extensions` header, a comma-separated list of URIs; `Message.extensions` lists the URIs present or contributed to the
message; extension data goes in the `metadata` map.

*Verified 2026-11-22* against RFC 5646 (<https://www.rfc-editor.org/rfc/rfc5646.txt>, read that day): the grammar of this page's
section 3 is the `langtag` and `privateuse` productions of section 2.1 (a language of `2*3ALPHA` with up to three `3ALPHA` extlangs, `4ALPHA` or
`5*8ALPHA`; an optional `4ALPHA` script; an optional `2ALPHA` or `3DIGIT` region; variants of `5*8alphanum` or `DIGIT 3alphanum`, each
at most once; extensions of a singleton that is not `x` and one or more `2*8alphanum` subtags; a private-use part of `x` and one or
more `1*8alphanum` subtags), and every subtag is at most eight characters; subtags are case-insensitive and carry no meaning in their case
(section 2.1.1); and section 4.4.1 says "Protocols or specifications that specify limited buffer sizes for language tags MUST allow
for language tags of at least 35 characters", which is the bound `MAX_LOCALE_LEN` takes. *Verified in this repository the same day:*
the four tags of the deployment are well formed — `en-GB` and `fr-FR` are `language` + `region`, `gsw-CH` and `fur-IT` a three-letter
`language` + `region`.

*Unverified:* that any agent reads the member yet (*amended 2026-11-27*: adam lists the extension whenever `DEFAULT_LOCALE` is set, which the stack's `chat` does, *verified* at `9f90f1e`, `config.rs:366`; that it then answers in the tag is proven by `dev/locale-real-e2e.sh`, not run here). Whether
a plain A2A agent ignores or rejects a metadata key it did not ask for does not matter here: nothing is sent to an agent whose
card does not list the URI.
