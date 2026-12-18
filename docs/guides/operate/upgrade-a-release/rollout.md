# The rollout and the migrations

Part of [Upgrade a release](../upgrade-a-release.md). Restart nothing by hand: the controller applies the render, a changed pod template makes a new ReplicaSet, and old pods leave as new ones become ready. The rollout is done only when **every pod is new**: an old pod seals what it writes with the old key ([the key](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-key-of-the-stored-secrets-adr-0046-slice-3)).

```sh [terminal]
kubectl -n another-agentic-system rollout status deploy/another-agentic-orchestrator
kubectl -n another-agentic-system get pods -l app.kubernetes.io/name=another-agentic-system
```

*Unverified*: no cluster. The label selector is this page's; check it against your render.

Next: [migrations at boot](migrations.md).
