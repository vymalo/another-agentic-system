# toolServers: the person's stamp, and one address per cloud agent

Both are off by default ([ADR 0138](../../../architecture/09-architecture-decisions.md), proposed). They are for a service on your own network that reads the edge's stamp, such as a server of people's documents.

| Key | Type, default |
|---|---|
| `toolServers[].personStamp` | `false`. Send every request with [the person's stamp](../../thread-tools-v1/person-stamp.md) in place of a credential. **Refused** with `bearer` or `signing`, with a `headers` entry named `x-account-id`, `x-edge-*`, `x-auth-*` or `x-user-*`, and unless `auth.mode` is `edge` or `jwt_or_edge` |
| `toolServers[].perAgent` | `false`. Each cloud agent has an address of its own: `url`, a `/`, and what its owner wrote in `toolBindings`. Needs `personStamp` and a place in `cloudAgents.toolServers`; takes no `agents` and no `defaultFor` |

```yaml
toolServers:
  - id: documents
    name: Documents
    url: http://documents.internal:8310/mcp
    protocol: "2026-07-28"
    personStamp: true
    perAgent: true
cloudAgents:
  toolServers: [documents]
```

**Your network decides who may send a stamp.** The headers prove nothing by themselves. Before you turn this on, admit only the edge and the orchestrator to the server's port, and have the edge drop `x-edge-*` and `x-account-id` from outside requests.
