# The orchestrator's configuration file: Every key (continued) (14 of 16)

[All parts](../every-key-continued-2.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `secrets.store` | `pg` \| `openbao`; required with the section. Any other name is refused at load (exit 78) naming the key. Names only what this build compiled in: `pg` needs the Cargo feature `secrets-pg`, `openbao` needs `secrets-openbao` (both on by default), else exit 78 naming it. The section of the store chosen is required, and the other store's section is refused | — | now |
| `secrets.pg.keys` | 1 to 16 keys, each `{ id, key }`. **`key` is a secret**: 64 hexadecimal characters, in either case, white space around them cut. `id` is 1 to 64 characters of `A-Z a-z 0-9 . _ -`, unique in the list; it is written beside every secret the key seals and is part of what the seal authenticates | — | now |
| `secrets.pg.current` | the `id` of one of `keys`; required. Seals every new secret and every secret `rewrap` re-seals | — | now |
| `secrets.openbao.address` | required with `store: openbao`. An `https` URL with a host and no credential, query or fragment (`https://bao.internal:8200`): the token is sent with every call and never in the clear | — | now |
| `secrets.openbao.mount` | the KV v2 mount, `secret`. 1 to 128 characters of `A-Z a-z 0-9 . _ -` with `/` between names (no leading or trailing `/`, no `.` or `..` name) | — | now |
