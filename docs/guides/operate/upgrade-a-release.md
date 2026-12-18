---
sidebarTitle: Upgrade a release
---

# Upgrade a deployment to a new release

Move a running deployment to the next release. These pages say what a release pins and how the new tag reaches the pods. They also say what the first pod does to the database, and what you cannot undo. It assumes the [Deploy guide](../deploy.md). Values and refusals: the [chart's README](../../../deploy/chart/README.md).

**Proof (2026-12-17).** `cargo xtask chart bump-tag` ran against a copy of `values.yaml`: it moved `orchestrator.image.tag` and said `unchanged` on a second run. It refused `1.4.0` and an unknown component, both with exit `2`. Everything needing a cluster, Argo CD, a registry, a release tag or a database is ***unverified***. Names with `example.com` or `my-` are placeholders.

![A version is pinned in the values and the controller renders the chart. A new ReplicaSet rolls, the first pod migrates at boot, and every pod becomes ready. A refused value, a server below 18 or a failed migration stops it.](upgrade-a-release/lifecycle.svg)

1. [What a release pins](upgrade-a-release/release.md), then [picking one](upgrade-a-release/pick.md)
2. [Bump an image tag](upgrade-a-release/bump.md), on the development path
3. [The rollout](upgrade-a-release/rollout.md) and [the migrations](upgrade-a-release/migrations.md)
4. [Going back: there is no downgrade](upgrade-a-release/back.md)
5. [Check that it worked](upgrade-a-release/check.md)
