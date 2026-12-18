# Model relay: 9. Configuration (proposed keys)

Part of [model relay (v1)](../model-relay-v1.md).

| Key | Default | Meaning |
|---|---|---|
| `modelRelay.enabled` | `false` | The surface and the activation. Needs `threadTools` (the key) and one model, else exit 78 |
| `modelRelay.publicUrl` | the `threadTools` URL | Where agents reach the orchestrator |
| `modelRelay.models[]` | none | `{id, label?, endpoint, upstream, contextWindow?}`; `endpoint` names an entry of `models.endpoints` (unknown: exit 78); `id` a slug of at most 64 characters |
| `modelRelay.default` | the first model | The id a call without `model` takes |
| `modelRelay.agents` | `["*"]` | Agents that get the extension when their card lists it |
| `modelRelay.budgets.thread.tokens`, `.person.tokens`, `.person.windowHours` | none, none, 24 | [Budgets](budgets.md) |
| `modelRelay.maxRequestBytes`, `.maxConcurrentPerThread` | 8 MiB, 8 | Limits |
| `modelRelay.connectTimeoutSecs`, `.firstByteTimeoutSecs`, `.idleSecs`, `.maxCallSecs` | 10, 120, 60, 900 | [Timeouts](timeouts.md) |
| `modelRelay.tokenTtlSecs`, `.allowedHosts` | 7200, the host of `publicUrl` | Token life; accepted `Host` values |
| `auth.roles.<role>.models` | all | Model ids a role may use or pick (an unknown id is exit 78) |
