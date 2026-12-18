# The orchestrator's configuration file: links (4 of 6)

[All parts](../links.md)

| Key | Type, default | When |
|---|---|---|
| `links.github.redirectUris` | 1 to 8 pages the browser may come back to. Each is `https`, or `http` on `127.0.0.1` or `[::1]` with a port (a desktop app's listener). A request names one of them exactly. List each one as a callback URL of the App | now |

`links.github.clientSecret` and `links.github.leaseRateLimit.redis.url` are two more of the secrets of the contract, which `the_secrets_are_the_thirty_the_contract_names` in `crates/config/tests/schema.rs` lists. A secret that does not resolve stops the process at startup with an error that names the key and never its text.

The Helm chart renders `links.github` from `orchestrator.links.github` ([chart README](../../../../deploy/chart/links-github.md)). It is off by default. The values use the keys above, and the two secrets are AWS properties. `leaseRateLimit.backend` is `postgres` with more than one replica unless set, else `memory`. The render refuses what the orchestrator refuses.

*Built 2026-12-14, the last slice of [ADR 0064](../../../architecture/09-architecture-decisions.md).* The lease route hands the token to a coder for one job. It is `POST /thread-tools/{threadId}/person/lease` on the thread-tools surface, and an agent that holds a [lease key](../person.md) may call it. The token is refreshed first when it would end within the lease, so a lease is never longer than the token. See [the lease](../../person-v1/the-lease.md).

A person needs the permission [`account.link`](../roles-and-permissions/every-key-continued.md#roles-and-permissions) to start a link. The chart gives it to its `user` and `admin` roles. Completing a link and unlinking need no permission.
