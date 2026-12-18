# The orchestrator's configuration file: Every key (3 of 15)

[All parts](../every-key.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `server.publicOrigin` | origin in its normal form (`http` or `https`, lower-case host, an international name as punycode, no default port, credentials, path, query, fragment or trailing slash); none | — | now; [ADR 0087](../../../architecture/09-architecture-decisions.md). The deployment's canonical API origin: **the audience of a person's signed prompt**. A device signs its envelope for this origin (the envelope's external AAD), and the model gateway checks it against its own `signedAgents.prompt.audience`, which must be the same string. The orchestrator itself does not read it for the envelope and never takes it from a request. **Required when `auth.signingClients` lists a client**: absent or empty, the process does not start (78, naming the key). With none listed it may be absent. `production` refuses `http://` except for `localhost` and a loopback address. There is no variable. It is not `server.publicUrl`, which makes links |
| `server.publicUrl` | origin, none | `ORCH_PUBLIC_URL` | now |
