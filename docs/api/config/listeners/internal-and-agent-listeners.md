# The internal listener and the agents' listener

## The run routes

The run routes have **their own port**. A service may ask there for [an erase](../account/account-service.md), [a block](../../kill-switch/service.md) or [the answer reports](../../answer-reports/service.md). It may also ask [who may use a shared project's chat](../../shared-projects-v1/services.md#without-the-persons-credential). The port serves nothing else: no surface, no `/healthz`, no resource API. No Ingress or edge route names it. Only a process that serves routes (`all`, `control-plane`) binds it; a worker only checks the section. The chart's `orchestrator.internal` values turn it on ([chart README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-run-routes-adr-0084-cards-anr-378-and-anr-578)).

```yaml [orchestrator.yaml]
server:
  listen: 0.0.0.0:8080
  internal:
    listen: 0.0.0.0:8081
    token: { file: /run/secrets/orchestrator/internal-token }
    agents:
      coder: { file: /run/secrets/orchestrator/internal-agent-coder-token }
    meter: { file: /run/secrets/orchestrator/internal-meter-token }   # only with auth.jwt.userClaim: sub
```

| Route | Caller | Answer |
|---|---|---|
| `POST /internal/runs` | the orchestrator (`token`) | `204`; `409 run_already_bound` for a different binding of a run |
| `DELETE /internal/runs/{run}` | the orchestrator | `204`, idempotent |
| `GET /internal/runs/{run}/lease` | the orchestrator or the injector, never an agent | `200 {"token","accountId","expiresAt"}`, `Cache-Control: no-store`; `422 account_not_opaque` |
| `GET /internal/runs/{run}/account` | the operator's meter alone | `200 {"accountId"}`, `no-store`; `404 run_not_bound` for an unknown run, one ended over 24 hours ago, or any other caller; `422 account_not_opaque` |
