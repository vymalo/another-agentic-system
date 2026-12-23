# Two stacks side by side

Part of [Local development](../README.md). `compose.yaml` pins no project `name:`; a worktree at `/tmp/wt-a` gets `wt-a`, and `cargo xtask ci compose-project` (also in CI) checks that two checkouts give two names. The first stack holds the default of every port, so the second moves all of them; `--suggest` prints the assignments:

```sh
# main checkout, default ports
docker compose --profile app up -d --wait
# in ../wt-fix, project `wt-fix`, ports of its own
eval "$(cargo xtask check ports --suggest)"
docker compose --profile app up -d --wait
```

`docker compose down -v` in either forgets **that** project only (*verified 2026-11-28* by `cargo xtask dev stack-isolation`, a step of the `Compose` workflow). The same command shows the failure the rule prevents. Two checkouts under **one shared project name** are one project, and the second's `down -v` takes the first's data. It needs Docker, starts only `postgres`, picks free ports and removes what it makes.
