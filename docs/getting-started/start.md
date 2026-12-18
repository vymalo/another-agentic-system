# Start it

Part of [Run it locally](../getting-started.md).

```sh [terminal]
docker compose --profile app up -d --build --wait
```

The first run downloads the 2.9 GB coder image (the chat and the researcher use it too). It then compiles the orchestrator, the web, the git server, the mock CI and two mock servers. That takes several minutes (*unverified*, an estimate). Later runs take seconds.

`--wait` returns when containers are healthy. In `ps`, `edge`, `coder`, `chat` and `researcher` read `healthy`; the orchestrator has no probe of its own, and the edge checks it.

```sh [terminal]
docker compose --profile app ps
```

`docker compose --profile app down` stops the stack; add `-v` to discard the databases and pushed branches.
