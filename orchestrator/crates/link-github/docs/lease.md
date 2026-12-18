# The lease

`GithubLinks::lease(owner, ttl, now)` hands out the person's access token for `ttl` (the last slice of ADR 0064). It refreshes first when the token would end within `ttl` or within the 2-minute margin, so the lease, ending at `now + ttl`, is never longer than the token.

| Case | Result |
|---|---|
| no link | `NotLinked` |
| a link that needs the person again, or a refresh GitHub refuses | `NeedsRelink`; the refusal marks the link |
| GitHub down for a refresh | `ProviderUnavailable`; the link stays |

The checks of who may ask are the application's (`App::lease_github_token`) and the route's (`POST /thread-tools/{threadId}/person/lease` of `orch-surface-thread-tools`). The flow knows only the owner. The token is in the answer and in no log, error or `Debug`.

## Tests

`cargo test -p orch-link-github` runs `tests/flow.rs` against a mock GitHub (an `axum` server on a loopback port) over in-memory stores: link, refresh, the lease, unlink and both revocations, the refusals and the foreign state. A sentinel token must be in no error, `Debug` or log line.
