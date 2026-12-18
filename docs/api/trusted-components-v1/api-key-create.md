# `ApiKeyCreate`

An API key **the orchestrator makes** for the person (owner's decision). The client calls `createApiKey` with the person's own credentials. The agent never sees the key.

**The request.** `{component: "ApiKeyCreate", hints: {name?, scopes?, expiresInDays?}}`, with the [bounds of the request](request.md). The hints are suggestions the person edits and confirms. The client ticks only scopes the person holds.

**Who confirms.** The person, in the client's own card. The agent cannot press the button, change the words or read the form. The API repeats every check: the permission `apikey.create` (no role holds it by default) and the scope cap.

**What the orchestrator does** (`createApiKey`, `orchestrator/schema/chat/apikeys.cstack`):

- It draws 256 random bits and writes `ak_` and 43 base64url characters.
- It keeps **only the SHA-256 digest** and the last four characters. No column can hold the key.
- It answers the key **once**, in the 201 of the call. `listMyApiKeys` never returns it.
- The key is never logged.
- `revokeApiKey` deletes the row.

The procedures answer 404 `api_keys_disabled` where the deployment keeps no store.

**The client** masks the key, reveals it for 20 seconds on request, and clears the clipboard 60 seconds after a copy. The key leaves the card's state when the person says they saved it.

**The receipt** is `{status: "created", id, name, scopes, last4}`. `version` and `where` stay absent: they belong to the vault's components.

How the orchestrator accepts a key: [API keys as credentials](../api-keys.md).
