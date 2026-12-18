# Start it

Part of [Local development](../README.md). Compose derives the project name from the checkout's directory, so each worktree has its own stack. `docker compose up` in one never recreates another's containers (`COMPOSE_PROJECT_NAME` overrides). **Host ports are not per project.** A second stack, or a local Postgres on 5432, makes Compose fail with `port is already allocated`. It does not say which variable moves it. Ask first:

```sh
cargo xtask check ports                      # every published port of compose.yaml
POSTGRES_PORT=15432 cargo xtask check ports  # what it says with that variable set
docker compose --profile app up --build
```

The first run pulls the coder (2.9 GB; the chat and researcher share it). It builds the orchestrator (Rust: several minutes), the web, the git server and the mock CI. Later runs take seconds. Ctrl-C stops it. In the background: `docker compose --profile app up -d --build --wait`. It is ready when `docker compose --profile app ps` shows `edge`, `coder`, `chat` and `researcher` `healthy` (the edge probes the orchestrator). `docker compose --profile app down -v` forgets the databases and pushed branches. `-v` matters: see the [troubleshooting](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/dev/README.md#troubleshooting).
