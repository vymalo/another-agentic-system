# The orchestrator's configuration file: Every key (continued) (13 of 16)

[All parts](../every-key-continued-2.md)

A key is 64 hexadecimal characters (32 random bytes: `openssl rand -hex 32`; 64 zeros is refused), in a secret file or a variable. **Losing every key loses every stored credential** (people authorize again), and a backup of the database does not restore them without the key. To rotate: add a key, make it `current`, restart every replica and wait until none runs the old configuration, run `orchestrator secrets rewrap` (it opens every secret, the ones under the current key too), and when it reports nothing failed or changed and a second run finds everything current, remove the old key from `keys`. **Never change the bytes behind an id** (overwrite the file or variable a key is read from, or remove a key and add a different one under its name): add a new id, because a row says only which id sealed it, and every row under the old bytes stops opening. A secret sealed under a key that is not listed cannot be read, and only that server is unavailable.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `secrets` | the store of a person's own credentials. Absent: none. Present: `store` is required | — | now (ADR 0046, slice 3) |
