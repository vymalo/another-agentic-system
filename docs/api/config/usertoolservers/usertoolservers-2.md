# The orchestrator's configuration file: userToolServers (2 of 15)

[All parts](../usertoolservers.md)

| `secrets` | The definitions of servers | Credentials (a token, a key, an OAuth grant) |
|---|---|---|
| a section | in the orchestrator's Postgres | kept sealed, by the credential broker (OAuth discovery, PKCE `S256`, refresh, short leases) |
| **absent** | in the orchestrator's Postgres | **nowhere to keep one: only servers that need no authentication (`none`) can be added**, and the broker refuses every call (fail closed). The process starts and says so in one warning; when servers already hold a credential (the section was removed after they were stored: a lost key, a response to a compromise) it says how many, they stay unavailable until the section is back with its keys, and **their owners can still delete them** |
