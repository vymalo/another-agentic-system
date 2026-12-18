# links: secrets and the lease route

`links.github.clientSecret` and `links.github.leaseRateLimit.redis.url` are among the contract's secrets (the test `the_secrets_are_the_thirty_one_the_contract_names`). A secret that does not resolve stops the process at startup naming the key and never its text.

*Built 2026-12-14* (the last slice of ADR 0064): the lease route hands the token to a coder for one job. It is `POST /thread-tools/{threadId}/person/lease` on the thread-tools surface, callable by an agent holding a [lease key](person.md). The token is refreshed first when it would end within the lease, so a lease is never longer than the token. See [the lease](../../person-v1/the-lease.md).
