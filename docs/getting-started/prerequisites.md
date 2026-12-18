# Prerequisites

Part of [Run it locally](../getting-started.md).

| | |
|---|---|
| Docker Compose | any v2 (`docker compose version`); v2.24.4+ is only for `compose.live.yaml`'s `!override`, unused here |
| Disk and memory | about 10 GB free disk and 8 GB for Docker (the coder image alone is 2.9 GB; *unverified*, an estimate) |
| CPU | `linux/amd64`. The coder image has no arm64 build; ARM runs it under slow emulation |
| Ports | 8080 is the edge (chat, API, MCP, webhooks); the `app` profile publishes about two dozen more on `127.0.0.1`. Most have a `*_PORT` variable in [`.env.example`](../../.env.example); the rest are the `ports:` of [`compose.yaml`](../../compose.yaml) |
| Host tools | `curl`, `jq`, `git`, `openssl` for most scenario scripts; `node` 22+ for one. The stack needs none |
