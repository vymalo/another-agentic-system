# Every key: presigned downloads and uploads

| Key | Type, default | Meaning |
|---|---|---|
| `artifacts.s3.publicEndpoint` | `https` URL with a host, no credentials, query or fragment (`http` only outside `production`); the path style of `endpoint` applies | **The host of every presigned URL** ([ADR 0058](../../../architecture/09-architecture-decisions.md), A2). SigV4 signs the `Host`, so a URL for the `endpoint` Service does not work at the public name; the store builds a second signer for it and only signs with it (no request goes to the public host). Absent: nothing is presigned and `artifacts.upload` is an error |
| `artifacts.s3.downloads` | `stream` \| `redirect`, `stream` | How a file reaches the reader (A1). `stream` sends bytes through the orchestrator; `redirect` makes the three file routes answer `302` to a presigned `GET` on `publicEndpoint` ([uploads](../../uploads-v1/downloads-a1.md)) |
| `artifacts.s3.presignTtlSecs` | 30 to 3600, `300` | How long a redirected download's URL works; the two link routes (`/api/shared`, `/api/public/shared`) use at most 60 seconds, so a revoked link stops within a minute. Range-checked whatever `downloads` is |
