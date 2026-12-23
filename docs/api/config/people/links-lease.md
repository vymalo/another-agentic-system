# Every key: links redirects and leases

| Key | Type, default |
|---|---|
| `links.github.redirectUris` | 1 to 8 pages the browser may come back to: `https`, or `http` on `127.0.0.1` or `[::1]` with a port (a desktop app's listener). A request names one exactly. List each as a callback URL of the App |
| `links.github.leaseTtlSecs` | 60 to 3600, `600`; seconds a lease of the person's access token lasts (used when an agent has a `leaseKey`) |
| `links.github.leaseRenewMaxSecs` | 0 to 86400, `14400`; seconds after its first lease that a coder may go on [renewing](../../person-v1/the-lease.md) without a fresh assertion; `0` turns renewal off, which the coder needs until it accepts an answer with [`renewal`](../../person-v1/the-lease.md) |
| `links.github.leaseRatePerMinute` | 1 to 600, `30`; the most lease and renewal requests a minute of one lease key; more is `429` with `Retry-After` |
