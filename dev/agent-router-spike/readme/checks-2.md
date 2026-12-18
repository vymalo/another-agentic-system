# The balance checks

Part of the [S9 scenario](../README.md), after [the checks](checks.md).

- **Funded.** `run-1`'s lease names `acct-run-1`; the ledger answers credit; `200`; the ledger records it was asked for that account with the injector's secret. The gateway journal holds **no** `x-budget-remaining` (the filter removed it), so the balance never leaves the injector.
- **Zero.** `zero-run` (account `acct-zero-run`, unknown to the ledger, which answers `200` with `0`) is **`402`** with `{"error":"model_locked"}` and an unmoved journal.
- **Unknown account.** `unknown-run` is the same `402`. Unknown and zero are one refusal. A zero the ledger can vouch for is the fail-closed answer, and a 404 would be a second, weaker shape.
- **Unreadable.** `unreadable-run` (ledger `503`) is `403` with no gateway request: an outage is not a person's spending, never counted as zero.
- **A client's own.** `zero-run` with a client-sent `x-budget-remaining: 42` is still `402`: the header is the ledger's, replaced like `Authorization`.
- **Control 1a.** With the `EnvoyExtensionPolicy` deleted, `zero-run` is `200` and journaled: the 402 can fail.
- **Control 1b.** With the `SecurityPolicy` deleted (nothing stamps a balance), the Lua filter answers `503 budget_unavailable` with the journal unmoved: it fails closed without the authorizer.
