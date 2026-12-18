# Account links and the link flow (ADR 0064)

## `AccountLinks`

Who linked which external account. No secret. Calls: `get`, `put`, `mark_needs_relink`, `remove`.

- One person has one link per provider; `put` replaces it. One account links to one person: a second person gets `AccountLinkError::AccountTaken`.
- `mark_needs_relink` acts only on the id you give.
- `LinkProvider` is a closed enum with one value, `GitHub`. `ExternalId`, `ExternalLogin` and `AccountLink` print nothing of the person, id or login.
- `MemoryAccountLinks`, `NoAccountLinks` (refuses), `account_links_conformance!`. `PgAccountLinks` and `SqliteStore` implement it.

## `LinkFlow`

The port of the flow: `begin`, `complete`, `unlink`, `status`, `lease`, each with provider and `now`. It owes four things: a `state` is the caller's; tokens expire; one account links to one person; a revoke comes before the delete. Only `lease` hands a token out (`TokenLease`), to a caller the application checked. `LinkFlowError` holds none of those. The one adapter is `orch-link-github`.

Tokens are sealed by the `SecretStore` under `SecretServer::link(provider)` (`link:github`) and `link_pending_flow` (`link:github#flow`). Earlier keys are unchanged.

## Breaking for implementers

- `SecretServer::server_id()` is an `Option`: a link's key names no server.
- `PendingAuthorizations::put` takes `target: impl Into<PendingTarget> + Send`; a `&UserToolServerId` still converts. `take` gives a `PendingAuthorization` whose `target()` is `Server` or `Link`; `server()` is an `Option`; `into_parts()` gives the target.
