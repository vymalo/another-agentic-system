# Message parts: the setting and what an agent takes

Part of [Message parts (v1)](../message-parts-v1.md).

## The setting

`chat.parts` ([`config.md`](../config.md)) is `true` by default. While it is `false`, a run that names a part is refused with `422 parts_unavailable`: nothing is written or sent. A run that names none is unchanged, and an agent's input modes are listed as below.

## What an agent takes

An agent takes a file only when its card lists [`file-refs/v1`](../file-refs-v1.md); its `defaultInputModes` then say which types. The card is read for every request and remembered by nothing.

| Where | Member | Present when |
|---|---|---|
| `listAgents` (`GET /api/agents`), each agent | `inputModes`: media types as the card wrote them | the card lists `file-refs/v1` |
| `getAgentCapabilities`, `custom` | `vymalo.inputModes`: the same | the card lists `file-refs/v1` |
| `getAgentCapabilities`, `custom` | `vymalo.partLimits`: `{maxParts, maxFiles, maxDataPartBytes, maxDataBytes, maxFileBytes, maxFilesBytes}` | `chat.parts` is `true` |

A client MUST read a missing member as "no": no `inputModes` means no file; no `vymalo.partLimits` means no part (an older orchestrator lists neither). A type is listed when the card holds it, its `type/*` or `*/*`. A client SHOULD offer a file only when its type is listed. The orchestrator checks again when it sends: a file the card does not list refuses the message with `unsupported`.
