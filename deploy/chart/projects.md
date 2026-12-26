# Shared projects in the chart

`orchestrator.projects.enabled` turns on [shared projects](../../docs/api/shared-projects-v1.md). Off by default.

Turn it on only when every replica runs an image that knows the key. An older image exits with 78, and it loses what waits in a project's chat. So never go back to one.

`orchestrator.internal.projectReader` names the one service that may [ask who may use a project's chat](../../docs/api/shared-projects-v1/services.md#without-the-persons-credential). It is on the internal port, which no edge serves. Off by default.

| Value | Renders |
|---|---|
| `tokenProperty` | `server.internal.projectReader`, a file. At least 32 bytes, not another caller's |
| `namespace`, `matchLabels` | The NetworkPolicy's rule for the internal port. An empty selector stops the render |

`orchestrator.projects.lineAgent` names the agent of every person's [line](../../docs/api/shared-projects-v1/line.md), which every person must be allowed to use. Empty by default: the agent a person's chats start with.

`orchestrator.projects.documentsEraseUrl` gives projects [documents](../../docs/api/config/people/projects.md#the-documents-of-projects), on the server of `orchestrator.toolServers.documents`. Empty by default. That server's NetworkPolicy must admit the orchestrator.

`projectReader` needs `orchestrator.internal.enabled`, `orchestrator.projects.enabled` and `auth.userClaim: sub`.

Add the property to the AWS secret first. An ExternalSecret that asks for a missing property stops the whole Secret from syncing.

`orchestrator.projects.gateway` names the model gateway that counts a project's work for its owner: [`projects.gateway`](../../docs/api/config/people/projects.md). Empty by default, and then nothing is written.

| Value | Meaning |
|---|---|
| `url` | The gateway's internal listener, `http` or `https` |
| `audience` | The gateway's own `identity.signedAgents.audience` |
| `caFile` | Optional. A file that an entry of `orchestrator.provisioner.caBundles` mounts |

`gateway` needs `orchestrator.projects.enabled`, `orchestrator.leaf.enabled` and `auth.userClaim: sub`. Set it up on the gateway and its ledger first.

Layer `tests/projects-gateway.values.yaml` for the gateway, or `tests/internal.values.yaml` and `tests/project-reader.values.yaml` for the reader, to try it.
