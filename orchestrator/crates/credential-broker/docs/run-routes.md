# Run leases: the routes

The orchestrator binds a run when it knows the run's id. The injector leases the run's model credential for at most 30 s, on the broker's **internal listener only**. `src/run_leases.rs` is the port implementation (`RunLeases`). `src/routes.rs` is the HTTP surface. The routes have no entry in `orchestrator/schema`.

| Route | Caller | Answer |
|---|---|---|
| `POST /internal/runs` | the orchestrator | `204`; `409 run_already_bound` for a different binding of the same run (the same one is idempotent); deadline capped at 24 h |
| `DELETE /internal/runs/{run}` | the orchestrator | `204`, idempotent; a no-op for a never-bound run |
| `GET /internal/runs/{run}/lease` | the orchestrator or the injector, **never an agent, its own run included** | `200 {"token","accountId","expiresAt"}`, `Cache-Control: no-store`, at most 30 s and never past the binding's. `422 account_not_opaque` when the person is an e-mail address |
| `GET /internal/runs/{run}/account` | **the operator's meter alone** (`SharedTokens::with_meter`) | `200 {"accountId"}`, `no-store`. `404 run_not_bound` for an unknown run, a run ended over 24 h ago (`with_tombstone_retention`; zero without a meter) and every other caller, so it never says whether a run exists. `422 account_not_opaque` for an e-mail person |

The account id and the account route: [account id](run-account.md).
