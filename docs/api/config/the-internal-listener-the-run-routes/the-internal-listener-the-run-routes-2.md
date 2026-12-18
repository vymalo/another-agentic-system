# The orchestrator's configuration file: The internal listener (the run routes) (2 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

| Route | Caller | Answer |
|---|---|---|
| `POST /internal/runs` | the orchestrator (its `token`) | `204`; `409 run_already_bound` for a different binding of a run |
| `DELETE /internal/runs/{run}` | the orchestrator (its `token`) | `204`, idempotent |
| `GET /internal/runs/{run}/lease` | the orchestrator or the injector — never an agent, its own run included | `200 {"token","accountId","expiresAt"}`, `Cache-Control: no-store`; `422 account_not_opaque` when the person is not an account id |
| `GET /internal/runs/{run}/account` | the operator's meter identity alone | `200 {"accountId"}`, `Cache-Control: no-store`; `404 run_not_bound` for an unknown run, for a run that ended more than 24 hours ago and for any other caller; `422 account_not_opaque` when the person is not an account id |
