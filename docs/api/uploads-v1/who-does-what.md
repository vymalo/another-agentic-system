# Uploads: who does what

Part of [uploads (v1)](../uploads-v1.md).

| Part | Does |
|---|---|
| **Agent** | Lists the extension. When a message activated it: asks for a slot with `request_upload`, `PUT`s the bytes with the signed headers, names the `uploadId` in its artifact. |
| **Orchestrator** | Activates only when the live card lists it, the thread-tools grant exists and the store can presign. Checks limits and signs the URL. Before committing, checks the object (`HEAD`, first bytes), then logs `artifact{file}` as for any file. |
| **Bucket** | Takes the `PUT` only if signature, key, method and signed headers match, and refuses bytes that do not match the signed checksum (verified for RustFS). It does not hold the agent to the declared size: `content-length` cannot be signed, so the orchestrator checks the size afterwards ([security](security.md)). |

A `PUT` can be repeated while the URL lives (S3 has no single-use URL). The key is the content's hash and the checksum is signed, so a repeat writes the same bytes. The code behind each edge of the diagrams is in [`orchestrator.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/orchestrator.md#uploads-adr-0058).
