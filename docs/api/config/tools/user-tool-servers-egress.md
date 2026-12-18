# userToolServers: egress and OAuth

The URL a person types is **untrusted**. By default it must be `https` and every host is allowed. But a connection is refused to a private, loopback, link-local (the cloud metadata address included), multicast or reserved address. The judgement is on **the address the connection is made to**, not the name. `egress` is the deployment's say on top: `deny` always wins. A non-empty `allow` refuses every host it does not name. A host named **exactly** in `allow` (or an address) may resolve to a private address (an operator's choice). A `*.` entry never lifts that ban (`*.vercel.app` names every project a stranger can make). Nothing lifts the ban on link-local, multicast and other special ranges. The same policy applies to every URL the broker fetches (metadata, authorization server, token endpoint).

| Key | Type, default |
|---|---|
