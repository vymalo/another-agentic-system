# Commands: the metadata form

Part of [A2A extension: commands (v1)](../commands-v1.md). Only when the request activated the extension.

```json
{"message": {
  "role": "user",
  "parts": [{"text": "acme/widgets"}],
  "extensions": ["https://agents.vymalo.com/a2a/extensions/commands/v1"],
  "metadata": {"https://agents.vymalo.com/a2a/extensions/commands/v1": {"command": "review", "arguments": "acme/widgets"}}
}}
```

| Member | Meaning |
|---|---|
| `command` | Required. A name the agent serves, matched exactly. Unknown members are ignored. |
| `arguments` | Optional. The argument text as typed. Absent or `null`: none. Not a string: refused. |

**A name the agent does not serve is refused** with an A2A `invalid params` error before anything is written, when the metadata member names it. A `/word` in plain text is not a refusal.

Both forms expand the same template. **The metadata member wins**: a message that carries it is that command, whatever its text begins with. A client uses one form. The orchestrator uses the text form only ([section 5](4-the-expansion.md#5-the-orchestrator)).
