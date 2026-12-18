# A2A extension: locale (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/locale/v1`
- **Status:** ✅ built · **proposed 2026-11-22**, on the owner's decisions of that day: the interface offers `en-GB`, `fr-FR`, `gsw-CH` and `fur-IT` from day 0, and **the agent's language is
  the interface's language by default, then the person's**. **Built on every side:** the orchestrator's (the tag and its checks, the
  card read, the activation, the local stack's scenario); adam lists it whenever `DEFAULT_LOCALE` is set, which the stack's `chat` does
  (proven against the real chat by `dev/locale-real-e2e.sh`); and **the web sends it** — the tag the page is drawn in,
  `document.documentElement.lang`, on each message that carries the person's words (`web/src/features/locale`, `web/e2e/locale.spec.ts`;
  the owner's ruling of 2026-11-26, option b) — and **the person picks the interface language** from the list the deployment
  offers (`ui.languages` of [`GET /api/config`](config/every-key-continued-3/get-apiconfig.md#get-apiconfig), ADR 0085's four by default): the picker is in the
  account menu, the choice is kept in the browser, and `<html lang>` follows it before the first paint, so the send is the
  same code path (ANR-957).
- **Decided in:** [ADR 0085](../architecture/09-architecture-decisions.md); the
  optional-extension pattern is [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** the orchestrator. **Used by:** agents that can write in more than one language and want to know which one
  the person is reading.

## Purpose

A person reads the interface in one language and writes to an agent in whatever language they like. Those are two different
facts, and the agent only ever saw the second. So the client tells it the first: **the BCP 47 tag of the interface the person
is looking at**, once per message.

It is a **hint**, and the whole contract follows from that word:

- the agent may ignore it, and an agent that cannot write the language says so in words;
- it is never enforced, never a reason to hold a message back, and **never a permission**;
- an agent whose card does not list it gets the plain A2A message it always got;
- a client that does not know it sends nothing, and the agent falls back to its own default.

The owner's rule for what the agent does with it: *the agent answers in the language of the interface by default, and then in
the person's* — the person's own words win over the screen, because a person who writes in German in a French interface is
asking for German.

## Who does what

| Part | Does |
|---|---|
| **Client** | Knows the interface's language, as a BCP 47 tag, and sends it with every message: `forwardedProps["vymalo.locale"]` on a run. Never sends one it invented — **the web sends the tag the page is drawn in** (`document.documentElement.lang`), and only when it is a tag the orchestrator accepts (a language, an optional script and an optional region: the deployment's four tags and the wider world's alike); a page whose `lang` is anything else sends nothing rather than risk a **400** that would hold the person's words back. Draws the agent's answer as text and Markdown, and keeps **every high-risk string its own** ([section 7](locale-v1/6-the-orchestrator.md#7-security)). |
| **Orchestrator** | Reads the tag on the run and checks that it is a tag (**400**). Carries it on the message the person's words become, and records it on the `user_message` — the log is the state, so the hint is replayable — while projecting nothing of it. Activates the extension and puts the tag in the metadata only to an agent whose live card, read for that very call, lists it well formed. |
| **Agent** | Lists the extension in its card, with the language it writes in by itself when it says one. Answers in the language the hint names when it can, in the person's language, else its own default. Says which one it used when it matters. |

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: A2A extension
  accDescr: A sequence diagram, between Person, Web (interface in fr-FR), Orchestrator, Event log, Agent (card lists locale/v1).
  autonumber
  actor P as Person
  participant W as Web (interface in fr-FR)
  participant O as Orchestrator
  participant L as Event log
  participant A as Agent (card lists locale/v1)

  W->>O: POST run, forwardedProps["vymalo.locale"] = "fr-FR"
  O->>O: is it a BCP 47 tag? (400, nothing written)
  O->>A: read the card (live, for this call)
  A-->>O: capabilities.extensions: locale/v1, params {locale: "en-GB"}
  O->>L: user_message {text, locale: "fr-FR"} — recorded, never shown
  O->>A: SendStreamingMessage, A2A-Extensions: locale/v1, metadata {locale: "fr-FR"}
  A-->>O: the answer, in French, because the person wrote French
  O-->>W: the frames, with no locale in any of them
```

One message's hint goes through these states:

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: A2A extension
  [*] --> Unnamed: the run names no locale
  [*] --> Refused: the run names something that is not a tag (400, nothing written)
  [*] --> Named: the run names a well-formed tag
  Named --> PlainSent: the card does not list locale/v1, or lists it badly
  Named --> Sent: the card lists it, the URI activated, the tag in the metadata
  Unnamed --> PlainSent
  Sent --> Applied: the agent answers in the hint's language
  Sent --> Declined: the agent cannot write it, and says so in words
  PlainSent --> [*]
  Refused --> [*]
  Applied --> [*]
  Declined --> [*]
```

## 1. The card

The agent lists the extension in `capabilities.extensions`:

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/locale/v1",
 "description": "Answers in the language of the interface the person reads.",
 "required": false,
 "params": {"locale": "en-GB"}}
```

| Param | Meaning |
|---|---|
| `locale` | Optional. The tag the agent writes in when a message names none: a BCP 47 tag, or the member is absent. |

`required` stays `false`: a client that does not know the extension must still be able to talk to the agent.

The orchestrator reads the card on **every send** (never cached) and fails closed: the extension is used when the URI is
listed exactly (no other version, no trailing slash, no other case) **and** `params`, when they carry a `locale`, carry a tag.
A card that lists the URI with a `locale` that is not a tag is a card that offers nothing, and a message to it is sent plain:
a hint that cannot be delivered is dropped, never guessed at.

The AG-UI capabilities document does not gain a key for it: nothing in the interface draws a locale control, and the tag comes
from the client's own state.

## 2. Activation

The orchestrator names the URI in the `A2A-Extensions` header and in `message.extensions` of a `SendStreamingMessage`
**only when** both hold:

- the message was given a locale (the run named one);
- the live card lists the URI with well-formed `params`.

A message sent with no locale does not activate the extension and carries no member at all, never an empty string. An agent
MUST NOT read a locale from a message that did not activate the extension.

## 3. The tag

The tag is a **BCP 47 language tag** ([RFC 5646](https://www.rfc-editor.org/rfc/rfc5646)), not a free string. The
orchestrator validates its **shape** and refuses anything that is not one, before anything is written (**400**).

**Accepted:** a language of 2 to 8 letters, up to three three-letter extlangs, an optional script, an optional region, variants,
extensions and a private-use part (`en-GB`, `fr-FR`, `gsw-CH`, `fur-IT`, `de-DE`, `es-419`, `zh-Hant-TW`, `sr-Latn-RS`,
`de-CH-1901`, `en-x-twain`), and a private-use-only tag (`x-twain`). Subtags are matched case-insensitively; the tag is carried
**as the client wrote it**.

**Refused:** an empty tag; a tag longer than 35 bytes; a non-ASCII letter; a separator other than `-` (`en_GB`, `en GB`); an
empty subtag (`en--GB`, `-en`, `en-`); a subtag longer than its production allows (`en-GB-abcdefghi`); a repeated variant or
extension singleton; a private-use part with no subtag (`en-GB-x`); a first subtag that is not a language; and the irregular
grandfathered tags (`i-klingon`, `en-GB-oed`), which no interface produces.

**The set of languages is not a list in the code.** Which ones an interface offers is the **deployment's configuration**
(ADR 0085): the orchestrator accepts any well-formed tag, and the deployment names its list under `ui.languages` of
[`GET /api/config`](config/every-key-continued-3/get-apiconfig.md#get-apiconfig) — ADR 0085's four (`en-GB`, `fr-FR`, `gsw-CH`, `fur-IT`) when it names none. Each entry is a
language, an optional script and an optional region (the shape the picker sends, narrower than the tag a message may carry), so a
deployment cannot offer a tag the client would never send. The
web draws a picker for exactly those, and a tag a person picks is the one each message carries. A tag the agent cannot write
is not refused here — the agent says so in words, which is what a hint is for.

## 4. The message

An ordinary A2A user message, with the tag in its metadata under the URI:

```json
{"message": {
  "role": "user",
  "messageId": "msg-01927a4e-9c10-7000-8000-00000000002f",
  "contextId": "01927a4e-3b00-7000-8000-000000000001",
  "parts": [{"text": "corrige la page de connexion"}],
  "extensions": ["https://agents.vymalo.com/a2a/extensions/locale/v1"],
  "metadata": {"https://agents.vymalo.com/a2a/extensions/locale/v1": {"locale": "fr-FR"}}
}}
```

| Member | Meaning |
|---|---|
| `locale` | Required once the extension is activated: the BCP 47 tag of the interface the person reads, as the client wrote it. Unknown members are ignored. |

It rides on the message because a message is where A2A puts a client's data for an extension, and because the interface's
language can change between two messages (a person switches the language of the screen, or writes from another device): no
setting of the thread, no new route. It rides with whatever the other extensions put on the same message
([`access-tier/v1`](access-tier-v1.md), [`mentions/v1`](mentions-v1.md)), and on a message sent while the agent works
([`steer/v1`](steer-v1.md)).

**What the agent does with it.**

1. **The person's words win.** A message whose text is in another language is answered in that language; the hint says what the
   interface reads in, not what the person wants to read. When the two agree, they agree.
2. **The newest message wins.** A message that names a locale sets the task's language. A message that names none leaves the
   task's as it is, and a task that has none works under the agent's `locale` of the card, then its own default.
3. **Only a message sets it.** The model, a tool result, a file, an asked agent or text inside a message never changes it.
4. **It never changes what the agent may do.** A locale is not a permission, not a scope, not a tenant.
5. **It is a hint, so a refusal is words.** An agent that cannot write the language answers anyway — in the person's language if
   it can read it, in its own otherwise — and says so if it matters. It never fails the task over a language.

## 5. The agent's duties

1. **Answer in the language the person reads.** The hint first, the person's own words over it, the agent's default last.
2. **Keep the interface's own strings out of it.** Every string the agent's model writes is *text the person reads*. No string
   the agent writes ever becomes a **high-risk string** of the client: the label of a trusted component, the words of a payment,
   the text of a consent. Those are the client's own, reviewed, static ([section 7](locale-v1/6-the-orchestrator.md#7-security)).
3. **Say what you used, when it matters.** When the answer is not in the language the person wrote or the interface named, the
   answer says which one it is in, in words. There is no metadata member for it: a locale is a hint, and the orchestrator
   records no echo.

## More of this page

These sections are on pages of their own:

- [6. The orchestrator](locale-v1/6-the-orchestrator.md#6-the-orchestrator)
- [7. Security](locale-v1/6-the-orchestrator.md#7-security)
- [What the build changes](locale-v1/6-the-orchestrator.md#what-the-build-changes)
- [Conformance](locale-v1/6-the-orchestrator.md#conformance)
- [Verified and unverified (2026-11-22)](locale-v1/6-the-orchestrator.md#verified-and-unverified-2026-11-22)
