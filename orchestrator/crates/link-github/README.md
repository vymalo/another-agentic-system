# orch-link-github

Links a person's GitHub account ([ADR 0064](../../../docs/architecture/09-architecture-decisions.md), decision 4). The one adapter of the `LinkFlow` port of [`orch-ports`](../ports/README.md), written once over three other ports: the `SecretStore` seals the tokens, the `PendingAuthorizations` keep the `state` of a begun flow, the `AccountLinks` keep the non-secret facts. The composition root chooses the adapter behind each.

It is the web application flow of a GitHub App, with PKCE `S256`. The GitHub App's settings must keep "Expiring user authorization tokens" on.

| Call | Does |
|---|---|
| `begin` | Checks `redirect_uri` against `links.github.redirectUris`. Seals a PKCE verifier. Keeps a `state` of 128 random bits, as a digest, for 10 minutes. Answers GitHub's authorization URL |
| `complete` | Takes the `state` once, only if the caller's. Redeems the code with the client secret and verifier. Reads the account with `GET /user`. Writes the link, then seals the tokens |
| `unlink` | Refreshes the access token if under 2 minutes are left. `DELETE /applications/{client_id}/grant`. Removes the link and sealed tokens |
| `status` | The person's link, or none |

The HTTP client follows no redirect, uses no environment proxy and times out. GitHub's addresses come from the operator's configuration.

- [What it keeps and what it owes](docs/owes.md)
- [The lease](docs/lease.md)
