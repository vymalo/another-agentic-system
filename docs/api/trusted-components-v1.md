---
sidebarTitle: "trusted-components/v1"
---

# `trusted-components/v1` — the agent names a component, the client draws it

- **Status:** ⚠️ partial · **proposed 2026-11-21** ([ADR 0083](../architecture/09-architecture-decisions.md)).
  The orchestrator's half is built: it reads the card, logs `trusted_request` and projects the
  `vymalo.trustedRequest` card. The web's half is built too (2026-11-21). It draws the
  card, its frame and its form for `McpCredential`. It calls the API with the person's own credentials and
  answers with the receipt (`web/src/features/trusted/`, `web/README.md` "Trusted components").
  **Two components are built, the two whose API exists:** `McpCredential` (ADR 0046) and, since 2026-12-13,
  `ApiKeyCreate` (`createApiKey`, [§7](#7-apikeycreate)). The owner accepted ADR 0083 on 2026-12-12 and ruled that
  the orchestrator issues the keys. `ModelServer`, `SecretGenerate` and `SecretCollect` wait for a route or a store.
  **Both gaps the web half found are closed (2026-11-21).** The receipt is an action whose `surfaceId`
  is the card's `messageId` (`trusted-<seq>`). The orchestrator now accepts an action that names a
  trusted card of the thread. It makes no surface check and no dialect check, because a card is not a
  surface (`agui-projection/src/translate.rs`). An id that is neither a surface nor a card is still
  `InputError::UnknownSurface` (422, fail closed). And `carry.rs::draws` counts `vymalo.trustedRequest`
  as a turn's output, as the web's `drawsPart` does.
  **The web's half is proven on its own mock server.** The orchestrator's acceptance of the receipt is proven
  on its in-memory surface harness. No live orchestrator drew a card, and no live agent received a receipt.
- **A2A extension:** `https://agents.vymalo.com/a2a/extensions/trusted-components/v1`.
- **Who writes it:** this system. **Who serves it:** the agent, by asking; the client, by drawing.

A trusted component is **not** a surface component. A2UI lets an agent draw a form and read what the
person types into it, and anything a component's `action.event.context` binds is resolved by the
client, logged as `ui_action.context` and forwarded to the agent (ADR 0083, "Context"). A secret
typed into such a field would reach the agent. So a trusted component is a **request**: the agent
names one, the client draws its own interface and its own frame, and the agent never sees a value.

## 1. The card

The agent lists the extension with the components it may ask for:

```json
{
  "capabilities": {
    "extensions": [
      {
        "uri": "https://agents.vymalo.com/a2a/extensions/trusted-components/v1",
        "params": { "components": ["McpCredential", "ApiKeyCreate"] }
      }
    ]
  }
}
```

The orchestrator reads it exactly as every other extension ([ADR 0008](../architecture/09-architecture-decisions.md)):

- the URI must be listed **exactly**: another version, a trailing slash or another case is another
  extension, and nothing is offered;
- `params` must be `{components: [...]}`, a non-empty array of strings. A card that lists it with
  anything else offers nothing (fail closed);
- a component this build does not draw is ignored. The ADR names five (`ApiKeyCreate`,
  `McpCredential`, `ModelServer`, `SecretGenerate`, `SecretCollect`); this build knows two, and a card
  that names only the other three offers nothing;
- a name listed twice keeps its first entry. Unknown members of `params` are ignored.

`McpCredential` is a person's own MCP server credential (ADR 0046): the client calls
`POST /api/user-tool-servers` or `PATCH /api/user-tool-servers/{serverId}` with the person's own
credentials, and the secret is write-only.

## 2. Activation

The URI is activated on a message — `A2A-Extensions` and `message.extensions` — only when the card
read for that very call offers it well formed, on a send and on a resubscribe. It tells the agent
that this client can draw a trusted component; an agent that lists it and is sent a message without
the activation must not ask.

A steer activates it too when the card offers it: the person may be asked for a credential in answer
to what they steered.

## 3. The request

The request is an agent **`Message`** whose `metadata` holds the extension's URI:

```json
{
  "role": "agent",
  "messageId": "m-1",
  "taskId": "task-1",
  "parts": [{ "text": "Use this to add your search server." }],
  "metadata": {
    "https://agents.vymalo.com/a2a/extensions/trusted-components/v1": {
      "component": "McpCredential",
      "hints": {
        "name": "My search",
        "scopes": ["search.read"],
        "expiresInDays": 30
      }
    }
  }
}
```

- It may ride on a message with words or with a surface, or be a message of its own. A message with
  no words, no surface and no request is ignored, as it always was.
- On a status update it is the `status.message` of an `input-required` status, with the same
  `metadata` member and the same bounds:
  ```json
  {"kind": "status-update", "taskId": "task-1", "final": false,
   "status": {"state": "input-required",
     "message": {"role": "agent", "messageId": "m-2", "parts": [{"text": "Which server?"}],
       "metadata": {"https://agents.vymalo.com/a2a/extensions/trusted-components/v1":
         {"component": "McpCredential", "hints": {"name": "My search"}}}}}}
  ```
- **The status message of an `input-required` task is a carrier too (amended 2026-11-27).** A
  `Message` in the stream and the status message of an `input-required` task are the two places a
  request may ride. Why: adam parks a turn only through its question (`ToolError::NeedsInput`), and
  that question *is* the `input-required` status message, so the request has nowhere else to go.
  **One request per status message**, keyed by the message's id: the same status seen twice (a
  reconnect, a re-read of the task) is the same request, never a second one, while a task that
  returns to `input-required` with a new question asks again — keying by the state alone would drop
  that second form. On any other state a status message is still not a carrier: its words are not a
  status detail, and its metadata is not the status's tier echo or stream entry.
- `component` must be one this build draws, matched exactly. `hints` must be an object; its members
  are optional and bounded:

| Member | Bound |
|---|---|
| `name` | 1 to 80 characters, no control character (a blank name is refused) |
| `scopes` | at most 32 entries; each 1 to 128 bytes of visible ASCII with no space, quote or backslash (RFC 6749, as ADR 0046 checks one) |
| `expiresInDays` | a whole number from 1 to 3650 (a whole double such as `30.0` counts: A2A metadata is a protobuf `Struct`) |

- Unknown members of the request and of `hints` are ignored. A wrong type, a missing `component` or
  `hints`, a component this build does not draw, or a hint out of bounds means **the request is not
  read at all**: no event, no card, nothing drawn. It is never approximated.

The adapter drops a request for a component the card read for that call did not offer, whatever the
agent sent. An asked agent cannot make a request: only the thread's agent may (ADR 0083, and the
thread tools' `ask_agent` is not a way around it).

## 4. What the orchestrator records

The request is one event, `trusted_request`, with `{component, hints}` and the agent as its actor.
It moves no state, opens no run of its own while the thread's run is open, and a log written before
the kind reads as it always did. It is projected as one `ACTIVITY_SNAPSHOT` per request:

```
ACTIVITY_SNAPSHOT {
  messageId: "trusted-<seq>",
  activityType: "vymalo.trustedRequest",
  replace: false,
  content: {
    component: "McpCredential",
    hints: {"name": "My search", "scopes": ["search.read"], "expiresInDays": 30},
    at: "<the event's time>"
  },
  metadata: {"vymalo.actor": {"type": "agent", "name": "coder"}}
}
```

Two requests are two cards; nothing replaces another. The client draws the interface, the mark and
the sentence "the agent can't see this" from it — that frame is the client's, and an agent-drawn
surface can never produce it because an agent cannot draw a trusted component at all.

A reader of a shared thread does not see the card: the request is the owner's business, like the
screens, the sessions and the sharing of the thread.

## 5. The receipt

The client answers by drawing its own interface and, when the person acts, by calling the API with
their credentials. What reaches the agent is the action's **receipt**, in the `context` that already
exists:

```json
{
  "status": "created",
  "id": "u-abc1234567",
  "name": "My search",
  "scopes": ["search.read"],
  "last4": "a1b2",
  "version": "3",
  "where": "vault:my-search#v3"
}
```

- It is a `ui_action.context`: logged verbatim as `ui_action.context` and forwarded to the agent
  (`docs/api/agui.md`, "Outbound: log event → AG-UI"). No new event kind and no new route.
- The action names the card it answers: `surfaceId` is that card's `messageId` (`trusted-<seq>`),
  `name` is `submit` and `sourceComponentId` is the component's name (`McpCredential`). A card is not a
  surface, so the orchestrator accepts a trusted card's id of this thread with **no surface check and no
  dialect check** (a card has no dialect); an id that is neither a surface nor a card of the thread is
  still `InputError::UnknownSurface` (422), so nothing is widened.
- It fits the context's existing bounds: 256 bytes per id and 16 KiB of context. A name of 80
  characters, 32 scopes of 128 bytes, `last4` and a `vault:` reference are well under it.
- Nothing redacts it, and nothing needs to: no member is a secret. `last4` is never derived by the
  agent or the orchestrator; the client sends the four characters the API returned, and only for a
  kind of secret where a suffix is safe to show. For a generated secret it is omitted.
  `POST` and `PATCH /api/user-tool-servers` return it as `last4` (and the listing shows it): the
  save that had the typed key in hand records its last four characters beside the broker's
  reference, never more, and **not at all for a key of fewer than 12 characters**, for an `oauth2`
  or `none` server, or after the credential was revoked (a new URL, a new kind). A rename keeps it;
  a new key replaces it.
- A secret a person does see once is on the device, from the API's response, and never in a frame,
  a log or an event (ADR 0083, decision 3 and "Consequences").

## 6. What a client without the extension does

It ignores the request, as it ignores every extension it does not know ([ADR 0008](../architecture/09-architecture-decisions.md)):
the agent falls back to saying what to do, and the client offers the link to the screen that does it.
The person gets words and a link, never a plain form.

```mermaid
sequenceDiagram
  accTitle: Interaction: what a client without the extension does
  accDescr: A sequence diagram, between Agent, Orchestrator, Client, Orchestrator API.
  autonumber
  participant A as Agent
  participant O as Orchestrator
  participant C as Client
  participant API as Orchestrator API
  O->>A: read the card (live, every send)
  A-->>O: trusted-components/v1, params {components: [McpCredential]}
  O->>A: the message, the URI activated
  A-->>O: Message metadata {component: McpCredential, hints}
  O->>O: trusted_request (strict, fail closed)
  O->>C: ACTIVITY_SNAPSHOT vymalo.trustedRequest
  C->>API: POST /api/user-tool-servers (the person's credentials)
  API-->>C: the server and its id (never the secret back)
  C->>O: ui_action with the receipt in context
  O->>A: the action, the receipt only
```

## 7. `ApiKeyCreate`

`ApiKeyCreate` is an API key that **the orchestrator makes** for the person (the owner's decision of 2026-12-12).
The client calls `createApiKey` with the person's own credentials. The agent never sees the key.

**The request.** `{component: "ApiKeyCreate", hints: {name?, scopes?, expiresInDays?}}`, with the bounds of §3.
The hints are suggestions the person edits and confirms. The client ticks only the scopes the person holds.

**Who confirms.** The person does, in the client's own card. The agent cannot press the button, change the words
or read the form. The API repeats every check: the permission `apikey.create` (no role holds it by default),
and the cap on the scopes.

**What the orchestrator does** (`createApiKey`, `orchestrator/schema/chat/apikeys.cstack`):

- It draws 256 random bits and writes them as `ak_` and 43 base64url characters.
- It keeps **only the SHA-256 digest** and the last four characters. No column can hold the key.
- It answers the key **once**, in the 201 of the call that made it. `listMyApiKeys` never returns it.
- It never logs the key. The request log records the method and the path, and no body or answer.
- Revoking (`revokeApiKey`) deletes the row. A key cannot be read back, so a lost key is replaced and revoked.

**What a key may hold.**

| Rule | Value |
|---|---|
| Scopes | permission names the person holds now, 1 to 32. Never `apikey.create` (a key does not make keys), never `account.delete` and never `tools.user.add`. Anything else is 422 `scope_not_grantable` |
| Expiry | required: `expiresInDays` 1 to 90, 30 when absent. The agent's hint may name up to 3650; the client shows at most 90 |
| Count | at most 10 keys that are still good per person. The eleventh is 409 `too_many_api_keys`. Expired keys are removed first |
| Name | 1 to 80 characters, no control character |
| Roles | `roles` of `createApiKey`: `snapshot` (the default) or `follow`. The person ticks it in the card. **The agent's hints never carry it**, and the API takes no hint for it. `follow` is 422 `follow_roles_unavailable` where the deployment reads no roles claim. See [API keys as credentials](api-keys.md#the-roles-of-a-key) |

The three procedures answer 404 `api_keys_disabled` where the deployment keeps no store (an embedding with none).
The binary keeps one wherever it serves routes.

**What the client shows.** The key is masked, revealed for 20 seconds on request, and copied to the clipboard on
request. The client clears the clipboard 60 seconds after a copy. The key lives in the card's own state and leaves it
when the person says they saved it.

**The receipt.** `{status: "created", id, name, scopes, last4}`, where `last4` is the four characters the API
answered. `version` and `where` stay absent: they belong to the vault's components.

**Using a key.** A key is a bearer credential. How the orchestrator accepts one is on [API keys as credentials](api-keys.md).

```mermaid
sequenceDiagram
  accTitle: Interaction: the client makes an API key for the person
  accDescr: A sequence diagram, between Agent, Orchestrator, Client, Orchestrator API.
  autonumber
  participant A as Agent
  participant O as Orchestrator
  participant C as Client
  participant API as Orchestrator API
  A-->>O: Message metadata {component: ApiKeyCreate, hints}
  O->>C: ACTIVITY_SNAPSHOT vymalo.trustedRequest
  C->>API: createApiKey (the person's credentials)
  API-->>C: the key, once, and its id and last4
  C->>O: ui_action with the receipt, never the key
  O->>A: the action, the receipt only
```
