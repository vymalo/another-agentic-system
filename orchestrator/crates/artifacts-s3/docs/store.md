# `impl ArtifactStore for S3Artifacts`

- `put`, `get`, `delete`, `copy`, `delete_prefix` as the port says.
- `delete_prefix_older`, for the file age sweep: it deletes only objects whose `LastModified` is before the given time.
- `list_older` for the orphan sweep ([ADR 0094](../../../../docs/architecture/09-architecture-decisions.md)): lists `threads/` and keeps objects whose `LastModified` is before the age.
- `has_lifecycle_rule` for `retention.files: bucket`: one signed `GET` of the bucket's `lifecycle` subresource says whether an `Enabled` rule exists. No configuration is `false`; a refused read is `Unauthenticated`.
- The optional calls of [ADR 0058](../../../../docs/architecture/09-architecture-decisions.md): `can_presign` (a public endpoint is set), `presign_put`, `presign_get`, `head`, `read_prefix`.
