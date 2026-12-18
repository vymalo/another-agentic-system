# The orchestrator's configuration file: userToolServers (3 of 15)

[All parts](../usertoolservers.md)

The URL a person types is **untrusted**. By default it must be `https` and every host is allowed, but a connection is refused to a private, loopback, link-local (the cloud's metadata address among them), multicast or reserved address, judged on the **address the connection is made to** and not on the name (so a name that answers a public address to a check and a private one to the connection gets nowhere). `egress` is the deployment's say on top: `deny` always wins; a non-empty `allow` refuses every host it does not name. A host named **exactly** in `allow` (or an address) may resolve to a private address, which is an operator's choice; a `*.` entry never lifts that ban (`*.vercel.app` names every project a stranger can make) and nothing in `allow` lifts the ban on link-local, multicast and the other special ranges (a pattern like `*.internal` would otherwise name `metadata.google.internal`). The same policy is applied to every URL the broker fetches for a server (its metadata, the authorization server, the token endpoint).

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `userToolServers` | the section. Absent: off, and `--print-config` prints nothing of it | — | now (ADR 0046, slice 4a) |
