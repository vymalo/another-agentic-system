# Secret keys: rotation, and OpenBao

A key is 64 hexadecimal characters (32 random bytes: `openssl rand -hex 32`; 64 zeros is refused) in a secret file or variable. **Losing every key loses every stored credential** (people authorize again), and a database backup does not restore them without the key.

**To rotate:**

1. add a key and make it `current`;
2. restart every replica and wait until none runs the old configuration;
3. run `orchestrator secrets rewrap` (it opens every secret, the ones under the current key too);
4. when it reports nothing failed or changed and a second run finds everything current, remove the old key from `keys`.

**Never change the bytes behind an id.** Never overwrite the file or variable a key is read from. Never remove a key and add a different one under its name. Add a new id. A row says only which id sealed it, so every row under the old bytes stops opening. A secret sealed under a key that is not listed cannot be read. Only that server is unavailable.
