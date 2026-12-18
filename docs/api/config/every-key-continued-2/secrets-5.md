# The orchestrator's configuration file: Every key (continued) (15 of 16)

[All parts](../every-key-continued-2.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `secrets.openbao.token` | **secret**, required with `store: openbao`: the token the orchestrator reads and writes with, by reference. The adapter calls `data` (read, write), `metadata` (read) and `destroy` (update) under `<mount>/…/orchestrator/`, so a policy on those three paths and no other is enough | — | now |
| `secrets.openbao.caFile` | none. A file of PEM certificates the server's certificate is also checked against, besides the system's roots (a private authority); read at startup, relative to the file's directory. A file that is unreadable or holds no certificate is refused naming the key | — | now |
