# Releases of the chart and its images

Production runs **fixed versions**: a release `vX.Y.Z` publishes the two images and this chart at `X.Y.Z`, and a deployment pins
those, not a `sha-<7>` from `main` ([ADR 0106](../../docs/architecture/09-architecture-decisions.md)).

| What | Where | Tags |
|---|---|---|
| The orchestrator | `ghcr.io/vymalo/another-agentic-system/orchestrator` | `X.Y.Z`, `X.Y` (the highest patch of its minor); never `latest` |
| The web | `ghcr.io/vymalo/another-agentic-system/web` | the same |
| This chart | `oci://ghcr.io/vymalo/another-agentic-system/charts/another-agentic-system` | `X.Y.Z`, with both images pinned to `X.Y.Z` **and their digests** |

```mermaid
sequenceDiagram
  participant M as main
  participant CI as orchestrator.yml, web.yml
  participant RP as release-please.yml
  participant R as release.yml
  participant G as ghcr.io
  M->>CI: a commit that changes their paths
  CI->>G: sha-<7>, after the checks pass
  CI->>M: bump-tag.sh writes values.yaml (sha-<7>)
  RP->>M: the release PR merges: vX.Y.Z (changelog, Chart.yaml, the Tauri app)
  M->>R: the tag
  R->>R: the newest commit at the tag that changed each workflow's paths
  R->>G: wait for its sha-<7>, check the revision label (and the web's inlined commit)
  R->>G: copy by digest to X.Y.Z and X.Y, sign, SBOM and provenance
  R->>G: the chart X.Y.Z, its copy pinned by version and digest, signed
```

```mermaid
stateDiagram-v2
  [*] --> Tagged: release PR merged
  Tagged --> Waiting: images job
  Waiting --> Refused: the run of that commit failed, or a label is wrong
  Waiting --> Copied: sha-7 present, revision checked
  Refused --> Waiting: re-run its failed jobs, then workflow_dispatch with the tag
  Copied --> Published: chart pushed (never over a published version), all signed
  Published --> [*]
```

- **Nothing is rebuilt.** A release commit changes only the changelog and the version files, which are in neither image
  workflow's paths, so `release.yml` takes, for each image, the newest commit at or before the tag that changed that workflow's
  `on.push.paths` ([`tools/release-source.sh`](../../tools/release-source.sh) reads them from the workflow itself): the same tree, under
  those paths, as the tag. It waits for that commit's `sha-<7>` (pushed only after its checks passed), refuses an image whose
  `org.opencontainers.image.revision` label is another commit, and for the web also one whose export does not inline that commit
  and `/oauth2/start` (`NEXT_PUBLIC_SIGN_IN_PATH`, the one build-time value this chart needs). Then it copies the image **by digest**.
- **Signed and attested.** Each image digest and the chart get a cosign keyless signature from this workflow; each image an SPDX
  SBOM and a provenance attestation (of the publishing run; the summary names the run that built it). Check one before you pin it:

  ```sh
  cosign verify ghcr.io/vymalo/another-agentic-system/orchestrator:X.Y.Z \
    --certificate-oidc-issuer https://token.actions.githubusercontent.com \
    --certificate-identity-regexp '^https://github\.com/vymalo/another-agentic-system/\.github/workflows/release\.yml@refs/(tags/v|heads/main$)'
  gh attestation verify oci://ghcr.io/vymalo/another-agentic-system/orchestrator:X.Y.Z -R vymalo/another-agentic-system
  ```

- **Git keeps `sha-<7>`.** The packaged chart is a copy whose `orchestrator.image` and `web.image` are set to `X.Y.Z` and their
  digests by [`release-pin.sh`](release-pin.sh), which refuses the file git tracks: on `main`, `bump-tag.sh` stays the only writer of
  those tags, so a render from git and the published chart are told apart by their tags. `_validate.tpl` accepts a first-party tag
  `X.Y.Z` only with its digest, and never `X.Y` or `latest`.
- **Versions are release-please's.** `Chart.yaml`'s `version` and `appVersion` carry `# x-release-please-version` and are in the
  config's `extra-files`, beside the Tauri app's three files; [`tools/check-release-version.sh`](../../tools/check-release-version.sh)
  holds them, and a tag whose files disagree publishes nothing. The chart said 0.2.0 when the manifest said 0.8.0: the first release
  after the markers makes them one version. A new version changes the labels `helm.sh/chart` and `app.kubernetes.io/version`, and
  the checksums of the configuration and the Secrets include them, so **a release rolls those pods once** even when nothing else moved.
- **A re-run never overwrites.** An image tag `X.Y.Z` that exists must already be the same digest; a published chart version must
  have the same `values.yaml`, and is then only signed again. A failed publish is re-run with `workflow_dispatch` and the tag, from `main`.
- **A dry run on pull requests** that touch the chart, the release config or the scripts: the markers, the commit each workflow
  would give, the pin, the lint and the package, with placeholder digests; nothing is pushed or signed.
- **The first time**, GHCR makes the chart's package (`charts/another-agentic-system`) private: make it public in the package's
  settings, then check an anonymous pull.

A deployment that pins a release sets the chart's version and leaves the image values alone (they are the package's). *Unverified
until a tag runs it*: the whole of `release.yml` outside its dry run (waiting, the copy by digest, cosign, the attestations, the OCI
push and its "not found" answer with Helm 4), and that release-please moves the two marked lines of `Chart.yaml` as it moves the
Tauri app's `Cargo.toml`.
