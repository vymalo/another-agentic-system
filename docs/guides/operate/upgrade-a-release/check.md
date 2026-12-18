# Check that it worked

Part of [Upgrade a release](../upgrade-a-release.md). *Unverified*: no cluster.

```sh [terminal]
kubectl -n another-agentic-system wait --for=condition=Available deployment --all --timeout=10m
kubectl -n another-agentic-system get pods
kubectl -n another-agentic-system logs deploy/another-agentic-orchestrator --tail=50
curl -sS -o /dev/null -w '%{http_code}\n' https://agentic.example.com/api/me
```

Expect `condition met` everywhere, one ReplicaSet per Deployment with every pod new, no refusal in the log, and `401` from `/api/me` with no session. A good start logs `orchestrator listening` with the address, agent count and surfaces. `/readyz` is `503` until the issuer's keys are fetched, so a pod `Running` but not `Ready` for a minute is normal.

Then sign in and send one message: that proves the model endpoint, the agents and the new schema agree ([the install check](../../deploy/install.md)).

Read more: [Releases](../../../../deploy/chart/releases.md) (tags, signatures, verification), ADR 0106, [the pinned image](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-pinned-orchestrator-image).
