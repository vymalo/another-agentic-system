# The orchestrator's configuration file: Every key (continued) (3 of 16)

[All parts](../every-key-continued-2.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
|  `auth.signingClients` | the clients of the issuer (the token's `azp`, or `client_id`) whose prompts must carry the `Prompt-User-Signature` envelope ([ADR 0087](../../../architecture/09-architecture-decisions.md)): at most 64, each 1 to 256 printable characters with no space, none twice, none the `auth.browser.clientId`. Absent or `[]`: no signing client | — | now (the **presence check at intake** reads it: a prompt from a listed client — or from a token that names no client at all (fail closed, `Some("")`); the web is a client like any other — whose new user message (for an answer, its `resume` entry; for `startChildSession`, the request) carries no valid `Prompt-User-Signature` envelope is a **403** before anything is written: |
