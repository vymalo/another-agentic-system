# Blocking a person in the chart

`orchestrator.killSwitch.enabled` renders `killSwitch` of the orchestrator's configuration ([what a block stops](../../docs/api/kill-switch.md)). Off by default: no such key, and nobody is stopped.

The switch alone lets nobody block. A role of `auth.roles` with `admin` or `person.block` may.

## A service that blocks for staff

`orchestrator.internal.blocker` names the one service that may call [the block routes](../../docs/api/kill-switch/service.md). They are on the internal port, which no edge serves.

| Value | Renders |
|---|---|
| `tokenProperty` | `server.internal.blocker`, a file. At least 32 bytes, not another caller's |
| `namespace`, `matchLabels` | The NetworkPolicy's rule for the internal port. An empty selector stops the render |

It needs `orchestrator.internal.enabled`, `killSwitch.enabled` and `auth.userClaim: sub`. It also needs an image that knows the key. An older image exits with 78.

Add the property to the AWS secret first. An ExternalSecret that asks for a missing property stops the whole Secret from syncing.

Layer `tests/internal.values.yaml` and `tests/blocker.values.yaml` to try it.
