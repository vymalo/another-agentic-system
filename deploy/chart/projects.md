# Shared projects in the chart

`orchestrator.projects.enabled` turns on [shared projects](../../docs/api/shared-projects-v1.md). Off by default.

Turn it on only when every replica runs an image that knows the key. An older image exits with 78, and it loses what waits in a project's chat. So never go back to one.

`orchestrator.internal.projectReader` names the one service that may [ask who may use a project's chat](../../docs/api/shared-projects-v1/services.md#without-the-persons-credential). It is on the internal port, which no edge serves. Off by default.

| Value | Renders |
|---|---|
| `tokenProperty` | `server.internal.projectReader`, a file. At least 32 bytes, not another caller's |
| `namespace`, `matchLabels` | The NetworkPolicy's rule for the internal port. An empty selector stops the render |

It needs `orchestrator.internal.enabled`, `orchestrator.projects.enabled` and `auth.userClaim: sub`.

Add the property to the AWS secret first. An ExternalSecret that asks for a missing property stops the whole Secret from syncing.

Layer `tests/internal.values.yaml` and `tests/project-reader.values.yaml` to try it.
