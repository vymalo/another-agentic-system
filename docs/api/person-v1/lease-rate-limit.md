# Identity: the lease rate limit

Part of [the identity extension (v1)](../person-v1.md), [the lease](the-lease.md).

Each lease key may make `links.github.leaseRatePerMinute` requests a minute, leases and renewals together (default 30, a token bucket with that burst). The next request is `429`, and nothing of the person is read.

A request with no known key takes from one shared bucket of the same size. It answers `401` until the bucket is empty, then `429`. This slows guessing and cannot use up a real key's requests.

`links.github.leaseRateLimit.backend` says where the count lives: `memory` (default, per replica), or `postgres` or `redis` (shared). A store that cannot answer is `503` with `Retry-After`, never an allowance.
