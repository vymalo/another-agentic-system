# The wire: the orchestrator's endpoints

| Endpoint | Today | Standard | Target, first-party |
|---|---|---|---|
| `POST /rpc/procedure.<name>` (57) | JSON, CBOR and compact keys in and out; streams as a CBOR sequence | JSON; a stream as SSE (CrateStack 0.23.1 serves it for subscriptions only: a gap) | compact signed wire in, verified by a trusted edge or in process; CBOR, sequence or answer form out |
| `POST /public/rpc/procedure.<name>` (5) | the same, no sign-in | JSON | plain CBOR in; CBOR out |
| `readArtifact`, `readSharedArtifact`, `readPublicSharedArtifact`, `readFile`, `exportThread` ([ADR 0133](../../architecture/09-architecture-decisions.md)) | `FileFrame` stream over `application/cbor-seq`: a head, pieces, or a presigned redirect | the same | the same; the key arrives in the event |
| `uploadAttachment`, `uploadFile`, `deleteFile`, `deleteThreadFiles` | file as `Bytes` in a CBOR call, JSON out | the same | presigned `PUT`, then the key in a procedure; CBOR out |
| Thread tools, on the agents' listener | MCP JSON-RPC with a detached `Request-Signature` | MCP over Streamable HTTP | MCP over the compact signed wire, signed by the agent's leaf |
| The credential broker's four routes (internal) | JSON | none | plain CBOR or compact in; CBOR out |
| `POST /webhooks/ci`, `/webhooks/github` | JSON, HMAC | the provider's | standards-bound |
| `/mcp` for third parties; OAuth callback, client metadata, `/.well-known/api-catalog`, `/healthz`, `/readyz`, `/metrics` | standard | the same | standards-bound |
