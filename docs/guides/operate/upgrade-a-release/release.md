# What a release pins, and picking one

Part of [Upgrade a release](../upgrade-a-release.md). A release `vX.Y.Z` publishes three things at `X.Y.Z`, never `latest` ([Releases](../../../../deploy/chart/releases.md)):

| What | Tags |
|---|---|
| orchestrator image | `X.Y.Z` and `X.Y` (highest patch) |
| web image | the same |
| this chart, as an OCI package | `X.Y.Z`, with both images pinned to `X.Y.Z` **and their digests** |

Nothing is rebuilt at the tag. Each image is the newest `sha-<7>` build before the tag that changed its workflow's paths. It is refused if its `org.opencontainers.image.revision` is another commit. Then it is copied **by digest** (ADR 0106). Digests and chart are signed; images carry an SBOM and provenance. A published version is never overwritten.

**So:** set the **chart's version** and leave the image values alone. Do not write `X.Y.Z` into `orchestrator.image.tag` in git: `_validate.tpl` accepts a first-party `X.Y.Z` tag only with its digest, never `X.Y` or `latest`.

Next: [pick and write the version](pick.md).
