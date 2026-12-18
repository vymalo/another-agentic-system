# GET /api/config

The public subset of the configuration, for the web, behind the identity layer like every `/api/*` route (401 without one). It is `getConfig` in [`chat.cstack`](../../../../orchestrator/schema/chat.cstack). It changes only when the process restarts. The web treats a missing key as its default and ignores a key it does not know. A key is never renamed or retyped in `version: 1`.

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

The `ui` section has every key with its effective value and **no secret field** (a test asserts its schema has no secret reference). A deployment with no `ui` section serves the defaults. Nothing else of the file is ever in the body.
