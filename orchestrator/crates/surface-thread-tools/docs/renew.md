# Renewal and rate limit

`POST /thread-tools/{threadId}/person/lease/renew` (`renew_path`) renews a lease that has not ended. It takes the lease key and the `renewal` handle of the last answer: an Ed25519 JWS of its own `typ` (`orch_identity::RenewalClaims`) that ends with its lease and holds no token. The signature is the only check of the handle; then the same call into the application as a lease reads the thread, agent, pseudonym, job and link again. No state is kept: an older handle lives until its own `exp`.

- `GithubLease::with_renewal(max)` sets how long a chain may go on (zero is off).
- `with_rate_per_minute(n)` sets the token bucket of each lease key, lease and renewal together. A request with no known key takes from one shared bucket.
- A `RateLimiter` of `orch-ports` holds the count. The default is the process's memory (`MemoryRateLimiter`), so each replica counts for itself. `with_rate_limiter(store)` gives a Postgres or Redis store, so replicas share one count.
- A refused request is `429` with `Retry-After`; a store that cannot answer is `503`.

Test: `tests/renew.rs` runs renewal and the rate limit over a real port.
