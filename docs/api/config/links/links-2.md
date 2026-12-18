# The orchestrator's configuration file: links (2 of 6)

[All parts](../links.md)

| Key | Type, default | When |
|---|---|---|
| `links.github.clientSecret` | **secret**. The App's client secret, sent to GitHub in the token exchange and in the revocations | now |
| `links.github.webUrl` | `https://github.com`. An `http` or `https` URL with a host, no credentials, query, fragment or trailing slash. Set it for GitHub Enterprise Server or a test mock | now |
| `links.github.apiUrl` | `https://api.github.com`. The same shape | now |
| `links.github.leaseTtlSecs` | 60 to 3600, `600`. Seconds a lease of the person's access token lasts. Used when an agent has a `person.agents.<id>.leaseKey` | now |
| `links.github.leaseRenewMaxSecs` | 0 to 86400, `14400`. Seconds after its first lease that a coder may go on [renewing](../../person-v1/the-lease.md) without a fresh assertion. `0` turns renewal off | now |
| `links.github.leaseRatePerMinute` | 1 to 600, `30`. The most lease and renewal requests a minute of one lease key. More is `429` with `Retry-After`. Where the count is kept is `leaseRateLimit` | now |
