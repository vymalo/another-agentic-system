# The checks

Part of the [S9 scenario](../README.md). `cargo xtask cluster spike` makes these, all of which can fail:

- **The main case.** `X-Run-Id: run-1`, its own service-account bearer and a client-sent `x-account-id`: `200`. The gateway journal shows exactly **one** `Authorization`, `Bearer anr250-lease-marker-7f3c-run-1` (the broker's token for `run-1`), never the client's bearer or the service-account token. It shows exactly **one** `x-account-id`, `acct-run-1`, never the client's. The broker saw `run-1` and the injector's token.
- **Control 1.** With the `SecurityPolicy` deleted, the request reaches the gateway with the **client's** header (so the check can fail); re-applied, the injected header is back. With both policies deleted, the client's `Authorization` arrives.
- **Control 2.** Without `X-Run-Id`, an authenticated request is refused (`403`) and the journal gains nothing.
- **Identity.** No bearer, and a token minted for another audience, are `401` and the journal does not move. The header is trusted only for a caller the TokenReview accepts.
- **Control 3a, 3b, 3c.** `expired-run` (broker `410`), `absent-run` (`404`) and `noaccount-run` (a token but no `accountId`) are refused (`403`) with the journal unmoved. A lease that cannot be resolved never becomes an empty `Authorization` or `x-account-id`.
