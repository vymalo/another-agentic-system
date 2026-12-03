# AG-UI binding: Locale

This page is part of [AG-UI binding](../agui.md).

## Locale

**Built 2026-11-22, on both sides** ([ADR 0085](../../architecture/09-architecture-decisions.md),
contract [`locale-v1.md`](../locale-v1.md)); adam lists the extension whenever `DEFAULT_LOCALE` is set, which the stack's `chat` does (*verified 2026-11-27*: `compose.yaml`, `dev/locale-real-e2e.sh`), and the web sends the member — the tag the page is drawn in, `document.documentElement.lang` (`web/src/features/locale`, `web/e2e/locale.spec.ts`).

- **In:** `forwardedProps["vymalo.locale"]` on the run that carries the message, a BCP 47 tag (`"en-GB"`, `"fr-FR"`, `"gsw-CH"`,
  `"fur-IT"` today; `null` or no member: none). Read on every run, so one that is not a tag is **400** before the stream. It is a
  hint, so nothing else is checked and no message is ever refused over it.
- **Log:** the `user_message` records it once (the log is the state, so the hint is replayable), and **no frame carries it**: there is
  no `vymalo.locale` on any frame and no activity is emitted for it. A reload, another tab, an export, a fork and a share link show
  nothing of the interface's language.
- **Out:** nothing.
- **Capabilities:** no key. The interface draws one control for it — the language picker of the account menu, from the deployment's `ui.languages` of [`GET /api/config`](../config/every-key-continued-2.md#get-apiconfig) (ANR-957) — and nothing else: the tag is the client's own state.
- **To the agent:** only when the live card read at the send lists `locale/v1` well formed; any other agent is sent the message it
  always was. The orchestrator's own messages (a rework, an ask, a verifier's task) carry none.

```
POST /agui/agents/coder   forwardedProps: {"vymalo.locale": "fr-FR"}
                          messages: [{role: "user", content: "corrige la page de connexion"}]
→ A2A metadata {"https://agents.vymalo.com/a2a/extensions/locale/v1": {"locale": "fr-FR"}}
```

## Model pick

**Built 2026-11-23, on the orchestrator's side only** ([ADR 0086](../../architecture/09-architecture-decisions.md),
contract [`model-pick-v1.md`](../model-pick-v1.md)); adam lists `model-pick/v1` when its profiles name models, which the stack's `chat` does (*verified 2026-11-27*: `compose.yaml`, `dev/model-profiles.json`, `dev/pick-real-e2e.sh`), and the web's chips are built (`web/src/features/pick`).

- **In:** `forwardedProps["vymalo.model"]` (an alias the agent offers: 1 to 64 characters of `a-z0-9._-`) and
  `forwardedProps["vymalo.reasoningEffort"]` (`none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`) on the run that carries
  the message; `null` or no member: none. Each is read on every run, so a value that is not one is **400** before the stream.
  A message that names none is sent with the thread's default (`PATCH /api/threads/{id}`), then the agent's own.
- **Checked:** the resolved pick against the thread's agent's **live** card, before anything is written. **Not a hint**: a choice
  the card does not list (or a card that lists the extension not at all) is **422** `model_not_offered` or `reasoning_not_offered`
  with `offered`, and nothing is written; a card that cannot be read is **503**.
- **Log:** the `user_message` holds `pick: {model?, reasoningEffort?}` (omitted when none): the log is the state, so a
  redelivery, a fork's first message, an edit and an export carry it. **No frame carries it yet** and no activity is emitted for
  it; the chip is the web's (slice 3).
- **To the agent:** `metadata[model-pick/v1] = {"model": id}` and `metadata[reasoning/v1] = {"effort": level}`, each URI activated
  for that message alone and only when it names that axis; an agent whose card no longer offers it is sent nothing.

```
POST /agui/agents/coder   forwardedProps: {"vymalo.model": "deep", "vymalo.reasoningEffort": "high"}
                          messages: [{role: "user", content: "think about the migration"}]
→ A2A metadata {".../model-pick/v1": {"model": "deep"}, ".../reasoning/v1": {"effort": "high"}}
```

## Commands

**Built** (2026-11-19, [ADR 0079](../../architecture/09-architecture-decisions.md); the orchestrator's card read and
capabilities key, adam-rs's side; the web's `/` menu is the next slice). The contract, with the card, the two invocation forms and
the expansion, is [`commands-v1.md`](../commands-v1.md); this section says what the AG-UI binding does with it.

- **In:** nothing. There is no `forwardedProps` member and no new message field: a command is the **text** of the message the person
  sends (`/name <arguments>`), and the orchestrator logs it and sends it as typed. The text form needs no activation, so the
  orchestrator activates nothing for this extension.
- **Log:** `user_message.text` as the person sent it, the invocation included. The expansion the agent made of it is the agent's and
  is not in the log; an export shows `/name <arguments>`.
- **Out:** nothing of the command on the stream. A `TEXT_MESSAGE_START` of the person's message shows its text; there is no
  `vymalo.command` member, because the text already says it.
- **Capabilities:** `custom["https://agents.vymalo.com/a2a/extensions/commands/v1"] = {commands: [{name, description,
  argumentHint?}]}` while the live card lists the extension with well-formed `params`, sorted by name, a hint only where the card
  has one, and **no key** for a card that lists none or lists it badly (see [Capabilities document](reading-a-shared-thread.md#capabilities-document)). The web
  draws its `/` menu from it, and draws none without it.

```
GET /agui/agents/coder/capabilities
custom: {"https://agents.vymalo.com/a2a/extensions/commands/v1": {"commands": [
  {"name": "explain", "description": "Explains a file."},
  {"name": "review", "description": "Reviews a change.", "argumentHint": "<repo>"}]}}
```

## The UI catalog

*Built 2026-10-01 (MVP slice 3, [ADR 0023](../../architecture/09-architecture-decisions.md));*
**`ui-catalog/v2` since the A2UI v1.0 cutover** ([ADR 0075](../../architecture/09-architecture-decisions.md), built
2026-11-20). The contract is [`ui-catalog-v2.md`](../ui-catalog-v2.md): the document declares
`"protocolVersion": "1.0"`, the version continues at 9, and every digest changed with the new member. The retired
`ui-catalog/v1` is no longer detected, and a v1 document — a catalog with no `protocolVersion` — is refused.
Agents are meant to answer and ask through the components the person's screen can show. The web defines
them as an A2UI v1.0 **inline catalog**, `{catalogId, protocolVersion, components: {<Name>: <JSON Schema>}}`,
and sends it with a run; the orchestrator records it in the log and tells the agent (which is the business of
the A2A adapter: the `ui-catalog/v2` extension, detected from the live card, ADR 0008). It relays the catalog
and does not interpret it.

```json
{"forwardedProps": {"vymalo.uiCatalog": {
  "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "version": 9,
  "digest": "sha256:5f174ee91c50759d59a0d7e91e3a1dc2e7c110b82ee91d858f4a23a944ed72b2",
  "catalog": {"catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "protocolVersion": "1.0",
              "components": {"Text": {…}, "Column": {…}}}}}}
```

**When a screen sends it.** On the run that creates a thread, and on any later run when the thread's
`STATE_SNAPSHOT` has no `thread.uiCatalog`, or the screen's `version` is higher, or it is the same `version` with
another `digest`. A screen older than the thread sends nothing (or may send its own: an older version is recorded
and never becomes current).

**What the orchestrator checks**, before anything is written (a refusal is a problem before the stream, and nothing
was created or sent):

| Rule | Refusal |
|---|---|
| the value is an object with exactly `catalogId`, `version`, `digest` and `catalog` | 400 |
| `catalogId` is an absolute `https` URL of printable ASCII, at most 256 bytes; `catalog.catalogId` is the same | 400 |
| `version` is an integer from 1 to 1 000 000 | 400 |
| `digest` is `sha256:` and 64 lowercase hex digits **and is the digest of `catalog`**: SHA-256 over its canonical JSON (keys sorted, no whitespace, strings escaped as `JSON.stringify` does, integers in decimal) | 400 |
| `catalog` is at most 64 KiB serialised | **413** |
| `catalog.protocolVersion` is the string `"1.0"`, and `catalog` has exactly `catalogId`, `protocolVersion` and `components` (no `functions`, no `theme`, no `title`, no `$schema`), one to 64 components named `[A-Z][A-Za-z0-9]{0,63}` and none of them `Surface`, each a JSON object | 400 |
| no `$ref`, `$dynamicRef`, `$id`, `$anchor` or `$schema` anywhere (each schema stands alone; nothing is ever fetched), keys are ASCII, numbers are integers within ±(2^53 − 1), nesting is at most 32 deep | 400 |
| each component schema is valid JSON Schema (draft 2020-12) and says `properties.component.const` is the component's name | 400 |

The known-answer vector of the digest, pinned in the orchestrator's, the web's and adam-rs's tests: the catalog
`{"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","protocolVersion":"1.0","components":{"Note":{"type":"object","properties":{"component":{"const":"Note"},"text":{"type":"string","maxLength":10}},"required":["component","text"]}}}`
has the canonical form
`{"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","components":{"Note":{"properties":{"component":{"const":"Note"},"text":{"maxLength":10,"type":"string"}},"required":["component","text"],"type":"object"}},"protocolVersion":"1.0"}`
and the digest `sha256:9fdab0c5c2094871cfb01d15046f206f3460341960ddcee4767e2bd33ab8e8f8`; taking `protocolVersion` out of it
gives back v1's vector, `sha256:a237e931c3a02fc72b214561e3a52d33eaf0e29c9306bbe0ef7b3da238507293` (*verified 2026-11-19*,
computed three ways: the web's `canonicalJson` and `catalogDigest`, Python
`json.dumps(..., sort_keys=True, separators=(",", ":"), ensure_ascii=False)` with `hashlib.sha256`, and `sha256sum` over the
canonical form).

**What it does.** The value is read on **every** run, like `vymalo.gate`, so a malformed one is refused every time. It
is applied only when the run applies an input: a run that attaches to one the log holds (an idempotent retry) ignores
it, and so does one that only stops. When it is applied the core appends `ui_catalog` **first** in the commit of the
message or action it came with, once per digest (a digest the thread has recorded is not written again), actor `user`,
`data` as sent. The thread's current catalog is the highest version recorded (the same version with another digest:
the later wins), and every digest recorded stays in the log. The projection gives the event **no frame**; the state
snapshot says which catalog is current (`thread.uiCatalog`, see [Metadata and state](vymalo-schemas-continued-2.md#metadata-and-state)). The
delegation to the agent carries the catalog inline when this input made it current, and a reference to the current
one in every other message (the delivery is in the outbox row, never a secret).

**A v1 catalog in the log.** A thread from before the cutover keeps its `ui_catalog` events as they were written, and
nothing is migrated. A v1 document (no `protocolVersion`) is never delivered to an agent — the only document a delivery
carries inline is the one the run carried, and a run that carries a v1 document is refused with 400 — and
`get_ui_catalog` never serves one: a thread whose current catalog is still a v1 one (a run that carried no catalog)
answers the refetch with an error to read, as a thread with no catalog does, because a v1.0 reader refuses a v1
document. Its next run from a v2 screen records version 9, which becomes current by the ledger's rule.

## Chat contract of an application client

What an application that embeds the orchestrator (`orch-embed`) or reaches it through a cloud
adapter relies on, the same on both. The HTTP binding already has each piece: replay is
`Last-Event-ID` ([Connect binding](connect-binding.md#connect-binding)), the client message id is the AG-UI `messageId`
of a user message, and the version gate is [client-version.md](../client-version.md).

| Piece | Contract |
|---|---|
| **Replay from a seq** | A client that holds frames up to the last `id:` it saw asks for the rest. Everything the log says up to that `seq` is folded and not said; the stream then starts with the opening frames of the run that is open (`RUN_STARTED`, the open `SUBAGENT_STARTED`, a `STATE_SNAPSHOT`) and goes on with the frames after it. Only a frame with a resume id is a point to resume from. Embedded: `Embedded::stream_agui_from(thread, after)`. |
| **Client message id** | The application names a message it sends (`messageId`). Sending it again under the same id is the same message: the thread holds it once and the answer is the logged message. Embedded: `Embedded::post_message_with_id`. A retry is not new work and is not counted against a limit. |
| **Limit reached (402)** | Before new work starts the application may refuse it because the person has used what they may use. It is one `CUSTOM` event named `vymalo.limit_reached`, value `{status: 402, code, message}`: `code` is stable and machine-readable, `message` is what the person is told. It is not part of the message sequence; a client that does not know it loses nothing else. Embedded: `EmbedError::LimitReached(Limit)`, `Limit::event()`; the application's rule is an `Admission` it supplies, and with none nothing is refused. |
| **Update required (426)** | With a minimum set (`EmbedPorts::min_client_version`), an operation by a client that states a lower version, an unreadable one or none is refused with the problem of [client-version.md](../client-version.md) (`code: client_update_required`, `minClientVersion`). Embedded: `EmbedError::ClientUpdateRequired { min }`, `Embedded::with_client_version`. No minimum: no client is refused. |

The executable form of this contract is `orch-chat-kit` (`chat_conformance!`): four cases — replay from a sequence, the client message id, the 402 limit event and the 426 version gate — run against an HTTP home and the embed home.
