# Run leases: callers and tombstones

## `SharedTokens`

`SharedTokens` is today's `RunCallerAuth`. It holds one bearer token each for the orchestrator, each agent, the injector (`with_injector`, `server.internal.injector`) and the meter (`with_meter`). Three services may have one too: the one that erases accounts (`with_eraser`), the one through which staff block a person (`with_blocker`) and the one that reads the answer reports (`with_report_reader`). Tokens are compared by SHA-256 digest in constant time (`subtle`). The meter's token reads an account and nothing else. The injector's reads a lease and nothing else. The eraser's asks for an erase and nothing else. The blocker's asks for a block or a lift and nothing else. The report reader's reads the reports and nothing else. S9 replaces it with a TokenReview or mTLS (ADR 0084 decision 5). The routes do not change.

## `erase_router`

`erase_router(auth, erase)` is the door of `DELETE /internal/accounts/{account}` (`src/erase_route.rs`). It lets the eraser through and hands the `AccountId` to `erase`. Any other known caller gets 404, no caller 401, and an id that is no account id 422. What the erase does is the application's.

## `block_router`

`block_router(auth, switch)` is the door of `POST /internal/blocks` and `/lift` (`src/block_route.rs`), built the same way. It hands a `BlockAsk` to `switch`. A body it cannot read is 422 `invalid_block`, and no refusal quotes it.

## `report_router`

`report_router(auth, list, open)` is the door of `GET /internal/answer-reports` and `/{id}` (`src/report_route.rs`), built the same way. It hands a `ReportPageAsk` to `list` and the id to `open`. A query it cannot read is 422 `invalid_page`. An id that is no UUID is 404 `report_not_found`.

## Account tombstones (ADR 0108)

`DELETE` marks the binding ended (`RunBindingStore::end`, which sweeps tombstones past the bound, default `ACCOUNT_TOMBSTONE` 24 h). Only the account route reads it afterwards, and a lease is never lent after the end. An ended run is not rebound to another agent or person: the bind is `409 run_already_bound` and the tombstone dropped.

**Breaking for implementers of `RunLeases` and `RunBindingStore`:** `account` returns `AccountId`. `delete` is `end(run, ended_at, sweep_before)`. `person_of` and `RunLeaseError::AccountNotOpaque` are new. `run_leases_conformance!` takes a second maker with a zero bound.
