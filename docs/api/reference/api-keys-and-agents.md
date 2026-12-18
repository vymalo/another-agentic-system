# API keys and agents

[Index](../reference.md). A person's keys, and the agents they may target.

## API keys

A person's own keys.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listMyApiKeys` | query | Lists the person's keys. | none | `MyApiKeys` |
| `createApiKey` | mutation | Makes a key and returns it once. | `body`: `CreateApiKeyRequest` | `CreatedApiKey` |
| `revokeApiKey` | mutation | Deletes a key. | `keyId`: `String` | `NoContent` (`{}`) |

## Agents

The agents a person may target.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listAgents` | query | Lists the agents the person may target. | none | `Agent[]` |
| `getRegistry` | query | Reads the state of the agent registry's sources. | none | `Registry` |
