# orch-link-github

Links a person's GitHub account ([ADR 0064](../../../docs/architecture/09-architecture-decisions.md), decision 4). It is the one adapter of the `LinkFlow` port of [`orch-ports`](../ports/README.md). It is written once over three other ports. The `SecretStore` seals the tokens. The `PendingAuthorizations` keep the `state` of a flow that has begun. The `AccountLinks` keep the non-secret facts. The composition root chooses which adapter stands behind each.

It is the web application flow of a GitHub App, with PKCE `S256`. The GitHub App's own settings must keep "Expiring user authorization tokens" on.

| Call | Does |
|---|---|
| `begin` | Checks the `redirect_uri` against the deployment's list (`links.github.redirectUris`). Seals a PKCE verifier. Keeps a `state` of 128 random bits, as a digest, for 10 minutes. Answers GitHub's authorization URL |
| `complete` | Takes the `state` once, only if it is the caller's. Redeems the code with the client secret and the verifier. Reads the account with `GET /user`. Writes the link, then seals the tokens |
| `unlink` | Refreshes the access token if fewer than 2 minutes are left. Calls `DELETE /applications/{client_id}/grant`. Then removes the link and the sealed tokens |
| `status` | The person's link, or none |

## What it keeps

| Where | What | Secret |
|---|---|---|
| `AccountLinks` | The GitHub id and login, the state, two times | no |
| `SecretStore`, key `link:github` | The access token, the refresh token and when the access token ends | **sealed** |
| `SecretStore`, key `link:github#flow` | The PKCE verifier, the redirect address and the digest of the state, until the flow is used | **sealed** |
| `PendingAuthorizations`, target `link:github` | The digest of the `state`, the person and when it ends | no |

## What it owes

- **A state is the person's who began.** An unknown, used, ended or foreign `state` is one answer, `UnknownFlow`. A foreign `state` is burned: it was taken, so the stranger's flow is over and the person who was lured learns nothing.
- **Expiring tokens only.** An answer with no `expires_in` or no `refresh_token` is refused. The token is revoked at GitHub and nothing is kept.
- **One GitHub account, one person.** A second person is refused with `AccountTaken`. The token just made is revoked, one token and not the grant, which would end the first person's link.
- **A link with no tokens is not a link.** If the tokens cannot be sealed, the row is removed and the token is revoked.
- **Unlink is revoke, then delete.** GitHub being down keeps the link, unless the caller forces the removal.
- **One refresh at a time.** A refresh token is used once. Within a process a lock of each person serialises refreshes. Across processes the sealed tokens change by compare-and-swap. A refresh that GitHub refuses first looks for tokens another replica renewed a moment before.
- **No secret escapes.** The tokens, the verifier, the client secret and the code are in no error, log line or `Debug`. A type that holds one prints `[redacted]` and wipes its text on drop. What the wipe does not cover is the buffers an HTTP client and a JSON parser make.

The HTTP client follows no redirect, uses no proxy of the environment and times out. The addresses of GitHub come from the configuration, which is the operator's.

## The lease

`GithubLinks::lease(owner, ttl, now)` hands out the person's access token for `ttl` (the last slice of ADR 0064). It refreshes the token first when it would end within `ttl` or within the 2-minute margin. So the lease, which ends at `now + ttl`, is never longer than the token. A person with no link is `NotLinked`. A link that needs the person again, or a refresh GitHub refuses, is `NeedsRelink`, and the refusal marks the link. GitHub being down for a refresh is `ProviderUnavailable`, and the link stays. The checks of who may ask are the application's (`App::lease_github_token`) and the route's (`POST /thread-tools/{threadId}/person/lease` of `orch-surface-thread-tools`). The flow knows only the owner. The token is in the answer and in no log, error or `Debug`.

## Tests

`cargo test -p orch-link-github` runs `tests/flow.rs` against a mock GitHub, an `axum` server on a loopback port, over the in-memory stores. It covers link, refresh, the lease, unlink and both revocations. It covers the refusals and the foreign state. A sentinel token must be in no error, `Debug` or log line.
