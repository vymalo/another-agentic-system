# What the scenario builds, 5 and 6

Part of [the S9 scenario](../README.md), after [1 to 4](setup.md).

5. A **mock of the ledger's budget read** (`manifests/16-ledger.yaml`): `GET /budget/v1/remaining?account_id=<account>` answers `{"budget_account_id","period","remaining_micros"}` only with the injector's secret. `acct-run-1` has credit (`42` micro-USD); every other account is unknown and answers `200` with `0`, the real ledger's rule; `acct-unreadable-run` answers `503 budget_unavailable`. Read-only: the read is never a debit.
6. An **`AIServiceBackend` + `Backend` + `AIGatewayRoute`** (`manifests/20-aigateway.yaml`): a model named by `x-ai-eg-model: spike-model`, routed to the gateway. This is the route under test.

Next: [7 to 9](setup-3.md).
