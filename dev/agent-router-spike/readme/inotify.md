# Prerequisite on the host: the inotify budget

Part of the [S9 scenario](../README.md). Rootless Docker shares the user's inotify budget (`fs.inotify.max_user_instances`, 128 by default) with every process of that user. `kube-proxy` creates an inotify instance at startup; when the budget is exhausted it crash-loops with `failed complete: too many open files`, and the Envoy Gateway `certgen` job then times out reaching the API Service IP (`dial tcp 10.96.0.1:443: i/o timeout`). The first attempt on 2026-11-21 hit exactly this (`inotify_init` failing with errno 24). The fix is the host owner's:

```sh
sudo sysctl -w fs.inotify.max_user_instances=512 fs.inotify.max_user_watches=524288
```

Deleting the cluster frees the instances its control plane held, so a retry can succeed; a machine with many browsers and editors open may have no room for another cluster until the limit is raised.
