# A pod waits on a Secret

Part of [Troubleshoot](../troubleshoot.md). One cause, seen at two layers:

- an `ExternalSecret` not `Ready`, with a `SecretSyncedError` event;
- the orchestrator in `ContainerCreating`, `FailedMount` saying a Secret is not found;
- `chat` or `oauth2-proxy` in `CreateContainerConfigError`; `describe pod` names the Secret.

**Meaning.** The chart holds no secret: each `ExternalSecret` reads properties of one JSON entry of your store, and **one missing property stops the whole Secret syncing**. The orchestrator mounts its Secret as files (fails at the mount); chat and oauth2-proxy read theirs as environment variables (fail at container creation) ([which reads which](../../deploy/secrets.md)).

**Fix.** Find the wanted property, add it, hurry the sync, restart: **pods read secrets once, at start.** (*Unverified*; `force-sync` is the chart README's, the restart is this page's.)

```sh [terminal]
kubectl -n another-agentic-system describe externalsecret another-agentic-orchestrator
kubectl -n another-agentic-system annotate externalsecret another-agentic-orchestrator \
  force-sync=$(date +%s) --overwrite
kubectl -n another-agentic-system rollout restart deploy/another-agentic-orchestrator
```

Every property's name, length and format: [the AWS secret](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-aws-secret).
