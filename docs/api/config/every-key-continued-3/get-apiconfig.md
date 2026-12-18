# The orchestrator's configuration file: Every key (continued) (6 of 10)

[All parts](../every-key-continued-3.md)

## `GET /api/config`

**Built (PR S18, 2026-10-02); the web reads it (PR S19, 2026-10-02).** The public subset of the configuration, for the web.

```http [GET /api/config]
GET /api/config
→ 200 application/json
{ "search": { "maxQueryLength": 200, "maxTerms": 8 },
  "prompts": { "limit": 100, "maxVariables": 8, "maxBodyBytes": 16384, "maxRenderedBytes": 32768 },
  "userToolServers": { "enabled": true },
  "ui": { "showDescriptions": true,
          "languages": ["en-GB", "fr-FR", "gsw-CH", "fur-IT"],
          "history": { "initialTurns": 12, "pageTurns": 20, "maxTurns": 100, "projection": 2, "windowed": true } } }
```

- The body is `{ "ui": { … } }`, `search` and `prompts`: every key of the `ui` section, with its effective value (defaults filled in).
  Nothing else of the file is ever in it. The `ui` section's Rust type has no secret field, and a test asserts that its
  schema has no secret reference, so a secret cannot be added to it by mistake.
