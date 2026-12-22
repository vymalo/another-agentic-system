# Model keys

[Index](../reference.md).

A person's own model key for their Kombis and their own chats, at their own cost. Off unless the deployment sets `ownKeys` ([the configuration page](../config/platform/own-keys.md)): every call answers `model_keys_off` without it. The key is write only: it is in the request that sets it and in no answer.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listMyModelKeyProviders` | query | Lists each provider with the person's key line. Never the key. | none | `ModelKeyLine[]` |
| `setMyModelKey` | mutation | Sets or replaces the person's key. Write only. | `provider`: `String`, `body`: `SetModelKeyRequest` | `ModelKeyLine` |
| `deleteMyModelKey` | mutation | Deletes the person's key of a provider. | `provider`: `String` | `NoContent` (`{}`) |
| `setMyModelKeyCap` | mutation | Sets or clears the day's token cap. | `provider`: `String`, `body`: `SetModelKeyCapRequest` | `ModelKeyLine` |
