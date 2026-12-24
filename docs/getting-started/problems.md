# When it does not work

Part of [Run it locally](../getting-started.md).

- **`port is already allocated` or `address already in use`:** a stack port is taken, usually Postgres on 5432. Free it, or move it: `POSTGRES_PORT=5433 docker compose --profile app up -d --wait` (`EDGE_PORT` for the chat's). Inside the network the orchestrator still finds `postgres:5432`.
- **An API call answers 401, or the browser bounces through the issuer.** There is no token, it is over an hour old, or the issuer replaced its key under your session. `cargo xtask dev auth-header` prints a fresh token. In a browser, reload or visit `/oauth2/sign_out` and sign in again. The command `docker compose --profile app logs oauth2-proxy mock-oidc` says which.
- **`coder` never reads healthy:** its image is still downloading, it is starting, or it died. `docker compose --profile app ps` shows `Exited` for a dead one; `docker compose --profile app logs coder` says why. It is slow under emulation on ARM.
