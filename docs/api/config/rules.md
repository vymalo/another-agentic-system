# Configuration: loading rules

Part of [the configuration file](../config.md). Secrets, URLs and prompts: [references](references.md).

- **`version: 1` is required.** Another value, or none, is exit 78.
- **Unknown keys are errors** (`deny_unknown_fields`; the schema says `additionalProperties: false`). So is a key repeated in one mapping, and a YAML tag (`!x`). Anchors, aliases and `<<:` merges are resolved before validation.
- **A key that selects an implementation** (`artifacts.store`, `secrets.store`, `auth.mode`, a surface in `server.surfaces`) names only what this build compiled in. Anything else is exit 78 naming the Cargo feature.
- **A worker** (`server.role: worker`) is not asked for the secrets of routes it does not mount (`webhooks.*`). So one file serves a control plane and its workers. Secrets every role uses (`database.url`, the registry's, `threadTools`, `secrets` keys) are read by all.
- **No value in an error.** A message names the key path, what is wrong and what is allowed, never a value of the file, the environment or a secret file.
- **Relative paths** (`agents.file`, `mcp.tokensFile`, a secret's or a prompt's `file`) are relative to the configuration file's directory.
