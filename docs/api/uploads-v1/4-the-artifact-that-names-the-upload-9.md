# A2A extension: uploads (v1): 4. The artifact that names the upload, part 9

Part 9 of [A2A extension: uploads (v1): 4. The artifact that names the upload](4-the-artifact-that-names-the-upload.md).

- **A deleted thread (ADR 0043) is not a closed door for a URL that is still valid.** The deletion removes the folder `threads/<deleted>/`, but a presigned URL issued before it works until it expires
  (`artifacts.upload.ttlSecs`, 300 by default) and can write `threads/<deleted>/<hash>` again, with nobody to name it. The orphan sweep must therefore cover keys of threads that no longer exist, not only
  keys of live threads that nothing references.

Next: [part 10](4-the-artifact-that-names-the-upload-10.md).
