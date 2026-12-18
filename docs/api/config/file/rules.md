# The rules of the file

One YAML file, named by `ORCH_CONFIG_FILE` or `--config <path>`, read once at startup. It configures the orchestrator only. The web has no configuration or secrets ([architecture](../../../architecture.md)) and reads the public `ui` subset from [`GET /api/config`](get-api-config.md).

- **`version: 1`** is required. Another value, or none, is exit 78 ("this build reads version 1").
- **Unknown keys are errors** (`deny_unknown_fields` on every struct; the schema says `additionalProperties: false`). A key repeated in one mapping is an error too, never "the last one wins". A YAML tag (`!something`) is an error. Anchors, aliases and merge keys (`<<:`) are resolved before validation.
- **A secret is a reference**, never a value: `{ env: NAME }` (set and not empty) or `{ file: /run/secrets/name }` (at most 64 KiB). One trailing `\n` or `\r\n` is cut, and an `{ env }` value is trimmed. A plain string where a secret goes is exit 78: `database.url: a secret is a reference: { env: NAME } or { file: PATH }`.
- **A URL may be a reference too**: `models.endpoints.<name>.baseUrl` is text, `{ env: NAME }` or `{ file: PATH }`, read by the secret rules. It is then checked as written (`http(s)`, a host). A URL is **not one of the fifteen secrets** ([ADR 0034](../../../architecture/09-architecture-decisions.md)): `--print-config` shows the reference and nothing redacts it as a credential. `ORCH_MODEL_BASE_URL` stays text.
- **Relative paths** (`agents.file`, `mcp.tokensFile`, a secret's or a prompt's `file`) are relative to the configuration file's directory.
