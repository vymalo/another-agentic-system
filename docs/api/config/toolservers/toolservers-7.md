# The orchestrator's configuration file: toolServers (7 of 15)

[All parts](../toolservers.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `toolServers[].signing.ttlSecs` | 1 to 60, `30`. How long a signed request lives (`exp - iat`). The contract allows 60 seconds at most, and a tool server refuses an object that lives longer | — | now |

A server's `signing.key` is a secret of the contract too, by the same rules.
It is a reference, resolved at startup, and `--print-config` prints it as the reference.
It is **the nineteenth in the schema**, counting the ones that later changes added:

* the run routes' `server.internal.token` and `server.internal.agents` (ADR 0084);
* `secrets.openbao.token`, the twentieth;
* `server.internal.meter` (ADR 0108), the twenty-first;
* `server.internal.injector` (ADR 0084, amended 2026-11-30), the twenty-second.
