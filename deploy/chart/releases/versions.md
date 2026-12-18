# Versions, pins and re-runs

Part of [Releases](../releases.md).

- **Git keeps `sha-<7>`.** The packaged chart is a copy: `cargo xtask chart release-pin` sets `orchestrator.image` and `web.image` to `X.Y.Z` and their digests, and refuses the file git tracks. On `main`, `cargo xtask chart bump-tag` is the only writer of those tags. `_validate.tpl` accepts a first-party `X.Y.Z` only with its digest, never `X.Y` or `latest`.
- **Versions are release-please's.** `Chart.yaml`'s `version` and `appVersion` carry `# x-release-please-version` and are in the config's `extra-files`, beside the Tauri app's three files. `cargo xtask check release-version` holds them: a tag whose files disagree publishes nothing. A new version changes the labels `helm.sh/chart` and `app.kubernetes.io/version`, which feed the checksums, so **a release rolls those pods once**.
- **A re-run never overwrites.** An existing image tag must be the same digest; a published chart version must have the same `values.yaml` and is only re-signed. Re-run a failed publish with `workflow_dispatch` and the tag, from `main`.
- **A dry run on pull requests** touching the chart, release config or scripts: markers, commits, pin, lint and package with placeholder digests. Nothing is pushed or signed.

*Unverified until a tag runs it:* that release-please moves the two marked lines of `Chart.yaml` as it moves the Tauri app's `Cargo.toml`.
