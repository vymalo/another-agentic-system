# The orchestrator's configuration file: userToolServers (4 of 15)

[All parts](../usertoolservers.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `userToolServers.enabled` | boolean, `false`. When `true`, **no `toolServers[].id` may start with `u-`** (a startup error naming the key: the ids of a person's servers do, and the two must never meet in the relayed name `<id>__<tool>`) | — | now |
| `userToolServers.egress.allow` | list of host patterns, at most 256, none (every public host). A **host name** (`mcp.example.com`), an **address** in the standard library's strict form (`203.0.113.7`, `[2001:db8::7]` or `2001:db8::7`; `010.0.0.1`, `127.1`, `0x7f.1` and `2130706433` are refused, because the URL parser would read them as other addresses than they look like) or `*.` and a **domain** (`*.example.com`: any subdomain at any depth, not the domain itself). Names are compared lower case, an internationalised name as punycode, one trailing dot ignored; an entry twice in one list is an error. A key path names a bad entry and never quotes it | — | now |
| `userToolServers.egress.deny` | list of host patterns, same form, at most 256, none. A host or a resolved address that matches is refused, whatever else | — | now |
