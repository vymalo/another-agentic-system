# The orchestrator's configuration file: links

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### `links`

*Built 2026-12-12 ([ADR 0064](../../architecture/09-architecture-decisions.md), slice 3 of 4, the first part).* The accounts a person may link to their own. Today that is GitHub. The section is optional. **Without it nothing can be linked.** `listMyLinks` then says `available: false`, and the other procedures of the links answer 404.

A person authorizes the GitHub App in their browser. The orchestrator seals the tokens in the store that [`secrets`](every-key-continued-2.md) names. A coder can then ask GitHub whether the person may touch a repository. The section needs `secrets`. It does not need `userToolServers`. A process that serves routes (`all`, `control-plane`) builds the flow. A `worker` builds nothing for it, and only reads the link rows to tell an agent which account a person linked.

The App is the same one the coder uses. The orchestrator holds its client secret, and the coder holds its private key. In the App's settings, keep "Expiring user authorization tokens" on. A token that does not expire is refused, and the link is not made.

| Key | Type, default | When |
|---|---|---|
| `links.github.clientId` | 1 to 128 characters, no space or control character | now |
| `links.github.clientSecret` | **secret**. The App's client secret, sent to GitHub in the token exchange and in the revocations | now |
| `links.github.webUrl` | `https://github.com`. An `http` or `https` URL with a host, no credentials, query, fragment or trailing slash. Set it for GitHub Enterprise Server or a test mock | now |
| `links.github.apiUrl` | `https://api.github.com`. The same shape | now |
| `links.github.leaseTtlSecs` | 60 to 3600, `600`. Seconds a lease of the person's access token lasts. Used when an agent has a `person.agents.<id>.leaseKey` | now |
| `links.github.leaseRenewMaxSecs` | 0 to 86400, `14400`. Seconds after its first lease that a coder may go on [renewing](../person-v1/the-lease.md) without a fresh assertion. `0` turns renewal off | now |
| `links.github.leaseRatePerMinute` | 1 to 600, `30`. The most lease and renewal requests a minute of one lease key. More is `429` with `Retry-After`. Where the count is kept is `leaseRateLimit` | now |
| `links.github.leaseRateLimit.backend` | `memory` (default), `postgres` or `redis`. `memory`: each replica counts for itself, and a restart empties the count. `postgres`: the orchestrator's own database, table `rate_buckets`, one statement per request, a bucket forgotten two minutes after its last request. `redis`: the Redis of `redis`, one script per request, keys that expire. With `postgres` and `redis` the replicas share one count. A store that cannot answer is `503`, not an allowance | now |
| `links.github.leaseRateLimit.redis.url` | **secret**. `redis://` or `rediss://` with the user and password. Needed with `backend: redis`, refused with another backend. A Redis that cannot be reached stops the process at startup, naming this key | now |
| `links.github.leaseRateLimit.redis.cluster` | `false`. The URL is a seed node of a Redis cluster | now |
| `links.github.leaseRateLimit.redis.caFile` | The PEM file of the CA a `rediss://` server's certificate is checked against, beside the default roots. Absent: the default roots | now |
| `links.github.leaseRateLimit.redis.prefix` | `orchestrator:lease:`. 1 to 100 characters, no space, control character or brace. Give the Redis user of this process write access to it | now |
| `links.github.redirectUris` | 1 to 8 pages the browser may come back to. Each is `https`, or `http` on `127.0.0.1` or `[::1]` with a port (a desktop app's listener). A request names one of them exactly. List each one as a callback URL of the App | now |

`links.github.clientSecret` and `links.github.leaseRateLimit.redis.url` are two more of the secrets of the contract, which `the_secrets_are_the_thirty_the_contract_names` in `crates/config/tests/schema.rs` lists. A secret that does not resolve stops the process at startup with an error that names the key and never its text.

*Built 2026-12-14, the last slice of [ADR 0064](../../architecture/09-architecture-decisions.md).* The lease route hands the token to a coder for one job. It is `POST /thread-tools/{threadId}/person/lease` on the thread-tools surface, and an agent that holds a [lease key](person.md) may call it. The token is refreshed first when it would end within the lease, so a lease is never longer than the token. See [the lease](../person-v1/the-lease.md).

A person needs the permission [`account.link`](roles-and-permissions.md#roles-and-permissions) to start a link. The chart gives it to its `user` and `admin` roles. Completing a link and unlinking need no permission.

```yaml
secrets:
  store: pg
  pg:
    keys: [{ id: k1, key: { file: /run/secrets/user-secrets-key } }]
    current: k1
links:
  github:
    clientId: Iv1.0123456789abcdef
    clientSecret: { file: /run/secrets/github-client-secret }
    redirectUris:
      - https://chat.example.com/settings/connections/github
```

#### The procedures

The links are served as [CrateStack procedures](../chat-rpc.md), not as REST (the owner's decision of 2026-12-12). The REST paths below are the handlers behind them.

| Procedure | Handler | Needs | Does |
|---|---|---|---|
| `listMyLinks` | `GET /api/me/links` | a signed-in person | Reads the caller's own links. Nobody lists another person's |
| `startGithubLink` | `POST /api/me/links/github` | `account.link` | Takes `{redirectUri}`. Answers `{authorizeUrl, expiresAt}`. Ten a minute per person, in each process |
| `completeGithubLink` | `POST /api/me/links/github/complete` | the person who started | Takes `{code, state}`. Answers the link |
| `deleteGithubLink` | `DELETE /api/me/links/github[?force=true]` | a signed-in person | Revokes the authorization at GitHub, then removes the link. Answers `{revokedAtGitHub}` |

The browser comes back to a page of the client, not to a public route of the orchestrator. The client reads `code` and `state` and sends them to `completeGithubLink` with the person's own bearer. A person who is lured into completing a stranger's flow therefore completes nothing. A `state` that is unknown, used, ended or another person's is one answer, `unknown_flow`, and a state that was another person's is used up.

The refusals have these codes: `unknown_flow` (404), `account_taken` (409), `redirect_not_listed`, `no_refresh_token` and `authorization_refused` (422), `rate_limited` (429), and `provider_unavailable` or `links_unavailable` (503). A procedure's answer carries no `Retry-After`.

If GitHub cannot be reached, an unlink keeps the link and answers 503. With `force`, the link is removed here and `revokedAtGitHub` is `false`. The person can then remove the authorization at github.com.
