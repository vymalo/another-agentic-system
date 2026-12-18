# orch-surface-webhook

The webhook surfaces let CI systems report the result of a check on a pushed commit, signed. The report becomes an inbox row a worker applies to the job that pushed it ([ADR 0017](../../../docs/architecture/09-architecture-decisions.md); wire contract [`docs/api/webhooks.md`](../../../docs/api/webhooks.md)).

Built: `POST /webhooks/ci` (`ORCH_SURFACES` name `webhook-generic`) and `POST /webhooks/github` (`webhook-github`).

Also built and mounted: `POST /github/apps/{hook}/webhook` (`webhook-github-apps`, `github_apps`, ADR 0135), a GitHub App's own webhooks. A [registry and a ledger](../ports/README.md) stand behind it: the binary builds the registry from [`orch-github-apps`](../github-apps/README.md) (the platform's registry, then OpenBao, read only) and the ledger from the orchestrator's Postgres. The inbox worker routes what it stores to the owner's Kombi ([`App::route_github_event`](../app/README.md)). See [the page](../../../docs/api/webhooks/github-apps.md).

An adapter over [`orch-app`](../app/README.md)'s `App`, like every inbound surface ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). It depends on `App`, [`orch-core`](../core/README.md), `orch-ports` and the shared HTTP pieces of [`orch-api`](../api/README.md) (`Problem`, `SurfaceRoutes`). It decides nothing about a job: it authenticates a delivery, normalises it to a `CiReport` and calls `App::receive`. A Cargo feature of the binary (`surface-webhook`, default on), mounted by `ORCH_SURFACES`.

**Security.** Nothing is written before the signature is good (`orch-e2e` and the crate's tests ask the store for any row after refused deliveries). The route never reads `X-Auth-Request-Email`. The timestamp is plain digits, so `"<timestamp>.<body>"` is unambiguous. Only `http` and `https` links are kept; the summary is cut to 16 KiB; both are untrusted text downstream.

- [API at a glance](docs/api.md)
- [One generic delivery](docs/generic.md), [one GitHub delivery](docs/github.md)
- [Tests](docs/tests.md)

See also [`orch-api`](../api/README.md) (`SurfaceRoutes::machine`).
