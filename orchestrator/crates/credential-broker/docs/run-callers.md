# Run leases: callers and tombstones

## `SharedTokens`

Today's `RunCallerAuth`: one bearer token each for the orchestrator, the injector (`with_injector`, `server.internal.injector`), the meter (`with_meter`) and each agent, compared by SHA-256 digest in constant time (`subtle`). The meter's token reads an account and nothing else; the injector's reads a lease and nothing else. S9 replaces it with a TokenReview or mTLS (ADR 0084 decision 5); the routes do not change.

## Account tombstones (ADR 0108)

`DELETE` marks the binding ended (`RunBindingStore::end`, which sweeps tombstones past the bound, default `ACCOUNT_TOMBSTONE` 24 h); only the account route reads it afterwards, and a lease is never lent after the end. An ended run is not rebound to another agent or person: the bind is `409 run_already_bound` and the tombstone dropped.

**Breaking for implementers of `RunLeases` and `RunBindingStore`:** `account` returns `AccountId`; `delete` is `end(run, ended_at, sweep_before)`; `person_of` and `RunLeaseError::AccountNotOpaque` are new; `run_leases_conformance!` takes a second maker with a zero bound.
