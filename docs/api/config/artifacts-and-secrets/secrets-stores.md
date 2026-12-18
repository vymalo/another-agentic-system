# Every key: the secret stores

| Key | Type, default |
|---|---|
| `secrets.pg.keys` | 1 to 16 `{ id, key }`. **`key` is a secret**: 64 hexadecimal characters, either case, outer white space cut. `id` is 1 to 64 of `A-Z a-z 0-9 . _ -`, unique; it is written beside every secret the key seals and is part of what the seal authenticates |
| `secrets.pg.current` | the `id` of one of `keys`; required. Seals every new secret and every secret `rewrap` re-seals |
| `secrets.openbao.address` | required with `store: openbao`: an `https` URL with a host and no credential, query or fragment (`https://bao.internal:8200`) |
| `secrets.openbao.mount` | the KV v2 mount, `secret`: 1 to 128 of `A-Z a-z 0-9 . _ -` with `/` between names (no leading or trailing `/`, no `.` or `..` name) |
| `secrets.openbao.token` | **secret**, required with `store: openbao`. The adapter calls `data` (read, write), `metadata` (read) and `destroy` (update) under `<mount>/…/orchestrator/`; a policy on those three paths is enough |
| `secrets.openbao.caFile` | none. PEM certificates the server's certificate is also checked against (a private authority), read at startup, relative to the file's directory. Unreadable or empty is refused naming the key |
