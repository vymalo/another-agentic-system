# Releases of the chart and its images

Production runs **fixed versions**. A release `vX.Y.Z` publishes the two images and this chart at `X.Y.Z`. A deployment pins those, not a `sha-<7>` from `main` (ADR 0106).

| What | Where | Tags |
|---|---|---|
| The orchestrator | `ghcr.io/vymalo/another-agentic-system/orchestrator` | `X.Y.Z`, `X.Y` (highest patch); never `latest` |
| The web | `ghcr.io/vymalo/another-agentic-system/web` | the same |
| This chart | `oci://ghcr.io/vymalo/another-agentic-system/charts/another-agentic-system` | `X.Y.Z`, both images pinned to `X.Y.Z` **and their digests** |

![A commit on main builds sha-7, and bump-tag writes it to values.yaml. release-please tags vX.Y.Z. Then release.yml finds the newest commit per image. It waits for that commit's sha-7. It checks the label, copies by digest, signs, and publishes the pinned chart.](releases/flow.svg)

- [Nothing is rebuilt](releases/copy.md)
- [Signed and attested](releases/verify.md)
- [Versions, pins and re-runs](releases/versions.md)

A deployment that pins a release sets the chart's version and leaves the image values alone. *Unverified until a tag runs it:* all of `release.yml` outside its dry run.
