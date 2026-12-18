# The orchestrator's configuration file: agents (13 of 15)

[All parts](../agents.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `chat.parts` | boolean, `true`; whether a run may carry the typed parts of a message, `forwardedProps["vymalo.parts"]` ([ADR 0128](../../../architecture/09-architecture-decisions.md), [`message-parts-v1.md`](../../message-parts-v1.md)) | — | now. Set it to `false` to refuse parts. While `false`, a run that names a part is refused with `422 parts_unavailable` and nothing is written; a run that names none is unaffected, and an agent's input modes are listed either way. `vymalo.partLimits` is in the capabilities only when it is `true` (the default). It is not in `GET /api/config` |

### `catalog`

The public API catalogue at `/.well-known/api-catalog` ([`api-catalog.md`](../../api-catalog.md), [ADR 0117](../../../architecture/09-architecture-decisions.md)). The section is optional, and so is each key.
