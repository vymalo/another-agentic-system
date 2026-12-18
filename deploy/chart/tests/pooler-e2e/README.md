# The database scaled out and behind a pooler, on kind

Does what the chart renders for `database.instances: 3` and `database.pooler.enabled` run, with the orchestrator migrating and listening direct and sending requests through the pooler? This directory answers on a throwaway [kind](https://kind.sigs.k8s.io/) cluster. Values and URLs: [Scale the database](../../../../docs/guides/operate/scale-the-database.md); the orchestrator's side: [`config`](../../../../docs/api/config/the-internal-listener-the-run-routes/database-behind-a-pooler.md#database-behind-a-pooler).

```sh
sh deploy/chart/tests/pooler-e2e/pooler-e2e.sh render   # helm only: the objects it would apply, checked
(cd orchestrator && cargo build --release --locked -p orch-pooler-e2e)   # the client of step 5
sh deploy/chart/tests/pooler-e2e/pooler-e2e.sh          # from the repository root, kubectl at a kind cluster
```

CI is [`pooler-e2e.yml`](../../../../.github/workflows/pooler-e2e.yml): on changes to the database or orchestrator templates, the mocks, this directory or `orchestrator/crates/pooler-e2e`; weekly; on demand.

The cluster run is the job's own proof; the machine that wrote the script had no kind. Locally passed: `shellcheck`, `dash -n`, `helm template` and the render mode. Also passed: the client against an instance (`cargo test -p orch-e2e --test pooler_client`), and the orchestrator against the rendered configuration with mocks and Postgres.

- [The scenario](scenario.md) and [what the assertions rest on](asserts.md)
- [What it does not prove](limits.md)

[The files](files.md).
