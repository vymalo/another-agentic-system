# Signed turns: what the orchestrator checks

Part of [signed turns (v1)](../signed-turns-v1.md).

For each message that carries `metadata[URI]`, in this order. The first failure refuses all the rows of that message. `malformed` and `not_listed` are per message. The others name a row.

| Check | Refusal reason (logged) |
|---|---|
| `metadata[URI]` is well formed and within the build's bounds | `malformed` |
| the URI is one the live card lists and the message activated | `not_listed` |
| the header parses: canonical, only `alg`, `kid`, `typ`, `x5c`; `alg` is `EdDSA`; `typ` is exactly `adam-turn/v1` | `bad_header` |

Checks continue on [the next page](what-the-orchestrator-checks-2.md).
