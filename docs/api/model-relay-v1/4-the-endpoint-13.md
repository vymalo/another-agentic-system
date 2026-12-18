# A2A extension: model relay (v1): 4. The endpoint: 9. Configuration (proposed keys)

Part 13 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

## 9. Configuration (proposed keys)

| Key | Default | Meaning |
|---|---|---|
| `modelRelay.enabled` | `false` | The surface and the activation. Needs `threadTools` (the key) and at least one model; else exit 78. |
| `modelRelay.publicUrl` | `threadTools` URL | The base agents reach the orchestrator at. |
| `modelRelay.models[]` | none | `{id, label?, endpoint, upstream, contextWindow?}`; `endpoint` is a name in `models.endpoints` (an unknown one is exit 78); `id` a slug of at most 64 characters. |
| `modelRelay.default` | the first model | The id a call without `model` takes. |
| `modelRelay.agents` | `["*"]` | The agents that get the extension when their card lists it. |
| `modelRelay.budgets.thread.tokens`, `.person.tokens`, `.person.windowHours` | none, none, 24 | The budgets of section 6. |
| `modelRelay.maxRequestBytes`, `.maxConcurrentPerThread` | 8 MiB, 8 | Limits. |
| `modelRelay.connectTimeoutSecs`, `.firstByteTimeoutSecs`, `.idleSecs`, `.maxCallSecs` | 10, 120, 60, 900 | The relay's own timeouts. |
| `modelRelay.tokenTtlSecs`, `.allowedHosts` | 7200, the host of `publicUrl` | The token's life and the Host values accepted. |

Next: [part 14](4-the-endpoint-14.md).
