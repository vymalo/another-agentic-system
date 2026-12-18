# Bump an image tag

Part of [Upgrade a release](../upgrade-a-release.md). On `main`, the two image workflows build `sha-<7>` after their checks, and a bump job writes it into `deploy/chart/values.yaml` with `cargo xtask chart bump-tag`, the only writer of those tags in git. Ran, against a copy:

```sh [terminal]
cargo xtask chart bump-tag deploy/chart/values.yaml orchestrator sha-abc1234
# changed: orchestrator.image.tag sha-1ed5335 -> sha-abc1234
cargo xtask chart bump-tag deploy/chart/values.yaml orchestrator sha-abc1234
# unchanged: orchestrator.image.tag is already sha-abc1234
```

It refuses what it is not for, with exit `2` (ran):

```sh [terminal]
cargo xtask chart bump-tag my-values.yaml orchestrator 1.4.0
# error: refusing tag '1.4.0': expected sha-<7 hex digits>
cargo xtask chart bump-tag my-values.yaml chat sha-abc1234
# error: refusing component 'chat': expected orchestrator, web or webSearch
```

**A release tag is never written this way:** `X.Y.Z` comes from the packaged chart. The job touches only `tag:` inside `<component>:` / `image:` and keeps every other byte, so the bump reviews as a one-line diff.
