# Uploads: who does what


- **Agent:** lists the extension. When a message activated it, asks for a slot with `request_upload`, `PUT`s the bytes with the signed headers, and names the `uploadId` in its artifact.
- **Orchestrator:** activates the extension only when the live card lists it, the thread-tools grant exists and the store can presign. Checks the limits and signs the URL. Before committing it checks the object (`HEAD`, the first bytes), then logs `artifact{file}` as for any file.
- **Bucket:** takes the `PUT` only if signature, key, method and signed headers match, and refuses bytes that do not match the signed checksum (*verified* for RustFS). It does **not** hold the agent to the declared size, because `content-length` cannot be signed, so the orchestrator checks the size afterwards.

A `PUT` can repeat while the URL lives (S3 has no single-use URL). The key is the content's hash and the checksum is signed, so a repeat writes the same bytes.
