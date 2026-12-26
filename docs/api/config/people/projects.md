# Every key: projects

[Shared projects](../../shared-projects-v1.md): several people share chats, agents and one owner's pledge.

**Absent is off**: every procedure of a project answers 404 `projects_off`. `projects: {}` turns projects on. An unknown key is exit 78.

| Key | Meaning |
|---|---|
| `gateway.url` | the model gateway's internal listener, an `http` or `https` URL with a host and no user name, password, query or fragment |
| `gateway.audience` | **required** with `gateway`. The name every signed call is bound to. It must equal the gateway's own `identity.signedAgents.audience` |
| `gateway.caFile` | PEM certificates the gateway's certificate is checked against, besides the system's roots. Read at start |

`gateway` needs the orchestrator's own leaf (`leaf.source`), which signs every call, and `auth.jwt.userClaim: sub` (or the edge's stamp), by which the gateway names the owner. With it, the gateway checks a [pledge](../../shared-projects-v1/pledge.md) before it is kept, and `getProjectUsage` answers. **Without it**, nobody but the orchestrator checks a pledge before it is kept, and `getProjectUsage` answers 404 `projects_off`.

Do not write it in production yet. The chats of a project are not built, and nothing counts the project's work for its owner.

Turning it off again keeps the rows. An account erase clears a person from them either way.

```yaml
projects:
  gateway:
    url: https://gateway.internal:8443
    audience: https://gateway.internal
    caFile: gateway-ca.pem
```
