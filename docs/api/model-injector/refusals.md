# The injector's refusals

Part of [the model-credential injector](../model-injector.md).

| What went wrong | Injector answer | Model endpoint sees |
|---|---|---|
| No bearer, or a token for another audience | `401` | nothing; the broker is not asked |
| No `X-Run-Id` | `403` | nothing |
| Broker refuses (401, 404 `run_not_bound`, 410 `lease_expired`, 422 `account_not_opaque`) | `403` | nothing |
| Lease with no token, or no account id | `403` | nothing |
| Ledger refuses or cannot answer (401, 503, timeout) | `403` | nothing |
| Balance zero or negative, or account unknown | `402 {"error":"model_locked"}` | nothing |
| Every check passes | the request goes on | one `Authorization`, one `x-account-id`, the lease's values; no balance header |
