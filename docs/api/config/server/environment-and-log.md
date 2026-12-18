# Every key: environment and log

| Key | Type, default | Replaces |
|---|---|---|
| `server.environment` | `development` \| `production`, `development`. A `production` process refuses `auth.mode: proxy_header`, an `http://` `auth.jwt.issuer`, and a `jwksUrl` over `http://` that is not a cluster-local name | none (a key, not a variable) |
| `log.format` | `json` \| `text`, `json` | `LOG_FORMAT` |
| `log.filter` | the `EnvFilter` grammar (`info`, `orch_app=debug,warn`), `info`; `rmcp=off` is added unless the filter names `rmcp` ([`orch-log-filter`](../../../../orchestrator/crates/log-filter/README.md)) | `RUST_LOG` (still wins, deprecated) |
