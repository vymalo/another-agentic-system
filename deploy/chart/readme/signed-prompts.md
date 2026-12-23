# Signed prompts and the client floor

Part of the [chart](../README.md).

Three values, each written to the orchestrator's file only when set; the default render has none of the keys.

| Value | Renders | Rule |
|---|---|---|
| `auth.signingClients` | `auth.signingClients` | A list of client ids (the token's `azp`, or `x-edge-kind` behind the edge: `phone`, `desktop`, `web`). A listed client's new prompt must carry the `Prompt-User-Signature` envelope, or it is a 403 ([ADR 0087](../../../docs/architecture/09-architecture-decisions.md)). At most 64, each 1 to 256 printable characters, none twice. A list needs `server.publicOrigin` |
| `server.publicOrigin` | `server.publicOrigin` | The canonical API origin, the audience of a signed prompt: `https://host`, lower case, no path or trailing slash, https only |
| `server.minClientVersion` | `server.minClientVersion` | One to four dotted numbers, as a string (`"4.0.0"`). An older client, or one that sends no `X-Client-Version`, gets a 426 ([client-version.md](../../../docs/api/client-version.md)) |

`templates/_validate.tpl` refuses a list with no origin, a malformed origin or version, a duplicate and an overlong list. The
orchestrator refuses the same when it reads its file. [`tests/signing.values.yaml`](../tests/signing.values.yaml) is the production shape.
`cargo xtask chart render-check` asserts the render with and without it, and each refusal.
