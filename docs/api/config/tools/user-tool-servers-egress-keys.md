# Every key: userToolServers egress

| Key | Type, default |
|---|---|
| `userToolServers.egress.allow` | host patterns, at most 256, none (every public host). A **host name**, an **address** in the standard library's strict form (`203.0.113.7`, `[2001:db8::7]`; `010.0.0.1`, `127.1`, `0x7f.1`, `2130706433` are refused) or `*.` and a **domain** (`*.example.com`: any subdomain at any depth, not the domain). Lower case, punycode, one trailing dot ignored; a repeat is an error; an error names the entry's path and never quotes it |
| `userToolServers.egress.deny` | host patterns, same form, at most 256, none. A host or resolved address that matches is refused, whatever else |
| `userToolServers.egress.allowHttp` | boolean, `false`: also take `http` URLs, for a development stack. **Refused when `server.environment` is `production`** (on or off, so a file copied from staging is heard at once). A process that has it on warns |
