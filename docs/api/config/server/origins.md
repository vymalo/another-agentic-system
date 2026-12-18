# Every key: public origin, client version, base path, CORS

| Key | Type, default | Meaning |
|---|---|---|
| `server.publicOrigin` | origin in its normal form (`http` or `https`, lower-case host, punycode, no default port, credentials, path, query, fragment or trailing slash); none | The deployment's canonical API origin: **the audience of a person's signed prompt** ([ADR 0087](../../../architecture/09-architecture-decisions.md)). The model gateway checks its own `signedAgents.prompt.audience` against the same string. The orchestrator never takes it from a request. **Required when `auth.signingClients` lists a client** (else exit 78 naming the key). `production` refuses `http://` except `localhost` and loopback. No variable. Not `server.publicUrl`, which makes links |
