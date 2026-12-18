# Thread tools: `secret_collect`

Part of [the tools](the-tools.md).

The server side of the owner's ruling of 2026-11-22 (decision row 114): a pasted key gets a format check and a test call before it is saved, and an agent gets only a reference. Built 2026-11-29 (ANR-644). The client side is the trusted component `SecretCollect` of [ADR 0083](../../architecture/09-architecture-decisions.md), which never puts a value in a data model; this tool is for an agent that was handed a key and must keep it.

Input (no other member): `name` (1 to 80 characters, no `#`: the person's own name for the secret), `provider` (`anthropic`, `github` or `openai`), `value` (1 to 4096 characters). All required.

Output, as `structuredContent` and the same JSON as text: `name`, `version` (integer, at least 1) and `where`, the reference a configuration names (`vault:<name>#v<n>`, ADR 0083's amendment), for example `{"name": "prod key", "version": 1, "where": "vault:prod key#v1"}`. The agent may write `where` into a configuration (`secretRef`, `signingSecretRef`). The key is in no member, ever.

More: [the order](secret-collect-order.md).
