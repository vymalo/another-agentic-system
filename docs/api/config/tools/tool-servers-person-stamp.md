# toolServers: the person's stamp

Off by default ([ADR 0138](../../../architecture/09-architecture-decisions.md), accepted). For a service on your own network that reads the edge's stamp, such as a server of people's documents.

`toolServers[].personStamp: true` does two things:

- Every request carries [the person's stamp](../../thread-tools-v1/person-stamp.md) in place of a credential.
- Each cloud agent has an address of its own: `url`, a `/`, and what its owner wrote in `toolBindings`.

```yaml
toolServers:
  - id: documents
    name: Documents
    url: http://documents.internal:8310/mcp
    protocol: "2026-07-28"
    personStamp: true
cloudAgents:
  toolServers: [documents]
```

In the Helm chart: `orchestrator.toolServers.documents`, off by default.

**Refused** at start:

- with `bearer`, `signing`, `agents` or `defaultFor`;
- with a `headers` entry named `x-account-id`, `x-edge-*`, `x-auth-*` or `x-user-*`;
- unless `auth.mode` is `edge` or `jwt_or_edge`;
- unless `cloudAgents.toolServers` lists the server, or it keeps [the documents of shared projects](../people/projects.md#the-documents-of-projects).

## Before you turn it on

1. **Your network decides who may send a stamp.** The headers prove nothing by themselves. Admit only the edge and the orchestrator to the server's port. Have the edge drop `x-edge-*` and `x-account-id` from outside requests.
2. **Update every replica first.** An older one cannot read a form with `toolBindings`. To go back to an older version, take the bindings out first.
3. **Person ids are lower case.** The orchestrator lowers them, so the server must compare them that way.
