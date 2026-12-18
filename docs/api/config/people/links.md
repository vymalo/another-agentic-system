# Every key: links

*Built 2026-12-12* ([ADR 0064](../../../architecture/09-architecture-decisions.md), slice 3 of 4). The accounts a person may link to their own, today GitHub. Optional: **without it nothing can be linked**, `listMyLinks` says `available: false` and the other procedures answer 404. A person authorizes the GitHub App in their browser; the orchestrator seals the tokens in the store [`secrets`](../artifacts-and-secrets/secrets.md) names (the section needs `secrets`, not `userToolServers`). A process that serves routes builds the flow; a `worker` only reads link rows to tell an agent which account is linked. The App is the one the coder uses: the orchestrator holds its client secret, the coder its private key. Keep "Expiring user authorization tokens" on in the App's settings: a token that does not expire is refused and the link is not made. A person needs the permission [`account.link`](../roles/permissions-granted.md) to start a link; completing and unlinking need none.

| Key | Type, default |
|---|---|
| `links.github.clientId` | 1 to 128 characters, no space or control character |
| `links.github.clientSecret` | **secret**, sent to GitHub in the token exchange and revocations |
| `links.github.webUrl` | `https://github.com`; `http(s)` URL with a host, no credentials, query, fragment or trailing slash. Set for GitHub Enterprise Server or a test mock |
| `links.github.apiUrl` | `https://api.github.com`; same shape |

The Helm chart renders `links.github` from `orchestrator.links.github` ([chart README](../../../../deploy/chart/links-github.md)). It is off by default. The values use the keys above, and the two secrets are AWS properties. `leaseRateLimit.backend` is `postgres` with more than one replica unless set, else `memory`; the render refuses `memory` set with more than one replica. `redis.caFile` comes from `leaseRateLimit.redis.caConfigMap`. The render refuses what the orchestrator refuses.
