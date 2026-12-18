# Trusted components: the card and activation

## The card

```json
{"capabilities": {"extensions": [
  {"uri": "https://agents.vymalo.com/a2a/extensions/trusted-components/v1",
   "params": {"components": ["McpCredential", "ApiKeyCreate"]}}
]}}
```

The orchestrator reads it as every extension ([ADR 0008](../../architecture/09-architecture-decisions.md)):

- the URI must be listed **exactly**: another version, a trailing slash or another case offers nothing;
- `params` must be `{components: [...]}`, a non-empty array of strings. Anything else offers nothing (fail closed);
- a component this build does not draw is ignored. The ADR names five and this build draws two, so a card naming only the other three offers nothing;
- a name listed twice keeps its first entry. Unknown `params` members are ignored.

`McpCredential` is a person's own MCP server credential (ADR 0046). The client calls `POST /api/user-tool-servers` or `PATCH /api/user-tool-servers/{serverId}` with the person's own credentials. The secret is write-only.

## Activation

The orchestrator activates the URI on a message (`A2A-Extensions`, `message.extensions`) only when the card read for that very call offers it well formed. That holds on a send and on a resubscribe. A steer activates it too, because the person may be asked for a credential in answer to what they steered. An agent sent a message without the activation must not ask.
