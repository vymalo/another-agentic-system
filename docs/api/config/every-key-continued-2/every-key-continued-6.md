# The orchestrator's configuration file: Every key (continued) (6 of 16)

[All parts](../every-key-continued-2.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `artifacts.s3.publicEndpoint` | `https` URL with a host, no credentials, query or fragment (`http` only when `server.environment` is not `production`); the path style of `endpoint` applies. **The host of every presigned URL** ([ADR 0058](../../../architecture/09-architecture-decisions.md), A2): SigV4 signs the `Host`, so a URL for the Service `endpoint` names does not work at the public name. The store builds a second signer for it and uses it to sign only; no request goes to the public host from the orchestrator. Absent: nothing is presigned and `artifacts.upload` is an error. (The name `publicEndpoint` is the ADR's.) | — | now (6a, 2026-10-14) |
|  `artifacts.s3.downloads` | `stream` \| `redirect`, `stream`. How a file is sent to the person who reads it ([ADR 0058](../../../architecture/09-architecture-decisions.md), A1): `stream` sends the bytes through the orchestrator, as for the directory store; `redirect` makes the three file routes answer `302` to a presigned `GET` on `publicEndpoint` (see [`uploads-v1.md`](../../uploads-v1/downloads-a1.md#downloads-a1)). | — | now (6b, 2026-10-14)  |
