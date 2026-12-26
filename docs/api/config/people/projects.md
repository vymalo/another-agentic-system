# Every key: projects

[Shared projects](../../shared-projects-v1.md): several people share chats, agents and one owner's pledge.

**Absent is off**: every procedure of a project answers 404 `projects_off`. `projects: {}` turns projects on. An unknown key is exit 78.

| Key | Meaning |
|---|---|
| `lineAgent` | the agent id of every person's [line](../../shared-projects-v1/line.md), which finds the chat a message belongs in. Every person must be allowed to use it. Default: the agent a person's chats start with |
| `gateway.url` | the model gateway's internal listener, an `http` or `https` URL with a host and no user name, password, query or fragment |
| `gateway.audience` | **required** with `gateway`. The name every signed call is bound to. It must equal the gateway's own `identity.signedAgents.audience` |
| `gateway.caFile` | PEM certificates the gateway's certificate is checked against, besides the system's roots. Read at start |

`gateway` needs the orchestrator's own leaf (`leaf.source`), which signs every call, and `auth.jwt.userClaim: sub` (or the edge's stamp), by which the gateway names the owner. With it, the gateway checks a [pledge](../../shared-projects-v1/pledge.md) before it is kept, and `getProjectUsage` answers. **Without it**, nobody but the orchestrator checks a pledge before it is kept, and `getProjectUsage` answers 404 `projects_off`.

Do not write it in production without `gateway`: nothing else counts a project's work for its owner. The [limits](../../limits.md) of a role count each project on its own, so a person has them again in every project they are in.

Turn it on once every replica runs this version, and do not go back to an older one after. An older replica cannot read a chat of a project and loses what waits in it.

Turning it off again keeps the rows. An account erase clears a person from them either way.

## The documents of projects

Off without this key, and a project then has none.

| Key | Type, default |
|---|---|
| `projects.documents.server` | the id of a server in `toolServers` with [`personStamp`](../tools/tool-servers-person-stamp.md); required |
| `projects.documents.eraseUrl` | an http(s) URL with no credential and no query; required. `DELETE <eraseUrl>/<project id>` erases one project |

The agents of a project's chat read the server at `/projects/<project id>` under its `url`. No agent has to name it in `cloudAgents.toolServers`.

Take the key out only when no project has documents. Without it a deleted project's documents stay on that server.

```yaml
projects:
  lineAgent: finder
  gateway:
    url: https://gateway.internal:8443
    audience: https://gateway.internal
    caFile: gateway-ca.pem
  documents:
    server: documents
    eraseUrl: http://documents.internal:8310/projects
```
