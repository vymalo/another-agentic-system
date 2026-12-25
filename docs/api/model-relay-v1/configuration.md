# Model relay: 9. Configuration

Part of [model relay (v1)](../model-relay-v1.md).

**Off unless the section is written.** It needs `threadTools.url` and `threadTools.secret`, `leaf.source` and one model. Anything missing or unknown is exit 78 naming the key.

| Key | Default | Meaning |
|---|---|---|
| `modelRelay.models[]` | required, 1 to 16 | `{id, label?, endpoint, upstream, contextWindow?}`. `endpoint` names an entry of `models.endpoints`, `upstream` the model's name there. `id` is 1 to 64 characters of `a-z0-9._-`, not beginning with `own.`. `contextWindow` is 1 to 9007199254740991 |
| `modelRelay.default` | the first model | The id a call without `model` takes |
| `modelRelay.agents` | `["*"]` | Agents that get the extension when their card lists it |
| `modelRelay.threadTokenBudget` | none | [The thread's budget](budgets.md) |
| `modelRelay.maxRequestBytes`, `.maxConcurrentPerThread` | 8 MiB (1 KiB to 64 MiB), 8 (1 to 64) | Limits |
| `modelRelay.connectTimeoutSecs`, `.firstByteTimeoutSecs`, `.idleSecs`, `.maxCallSecs` | 10, 120, 60, 900 (each 1 to 3600) | [Timeouts](timeouts.md) |
| `auth.roles.<role>.models` | all | Model ids a role may use or pick (an unknown id is exit 78) |

The address, the key, the life of a token and the accepted `Host` values are those of `threadTools`.

```yaml [orchestrator.yaml]
threadTools:
  url: http://orchestrator:8082
  secret: { file: /run/secrets/orchestrator/thread-tools-secret }
leaf:
  source: files
models:
  endpoints:
    gateway: { baseUrl: "http://gateway:8080/v1" }
modelRelay:
  models:
    - { id: fast, label: Fast, endpoint: gateway, upstream: vendor/fast-1, contextWindow: 131072 }
    - { id: deep, label: Deep, endpoint: gateway, upstream: vendor/deep-9 }
  agents: [kagent]
  threadTokenBudget: 2000000
```
