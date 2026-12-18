# The envelope

AES-256-GCM (RustCrypto `aes-gcm` 0.11.1, `Apache-2.0 OR MIT`, `rust-version` 1.85; verified 2026-10-14). A random 96-bit nonce from the OS (`getrandom`) for every seal. The associated data is authenticated and not stored:

```text
aad = v (1 byte) ‖ len(owner) ‖ owner ‖ len(server) ‖ server ‖ version ‖ len(kid) ‖ kid
```

Every `len` and the `version` are eight bytes, big-endian. The lengths make the encoding unambiguous. `v` binds the format and `kid` the key. A row does not open if it is copied to another owner or server, or from a credential to its pending flow. It does not open if it is given another version. It also fails if its `kid` is edited, even to a key of the same bytes. `Corrupt`. The vault's aad has a `vault` domain in front. So a row copied between `vault_secrets` and `user_secrets` does not open either.

Tests pin both: `the_associated_data_is_pinned_byte_for_byte`, and `a_seal_is_what_openssl_makes_of_the_same_key_nonce_and_associated_data` (vectors from OpenSSL 3.0.13 via Python `cryptography` 49.0.0 with a separate aad encoder). Changing either makes every stored secret unreadable, so it would be a migration.

`KeyBytes` and `SecretMaterial` are wiped on drop. Seal and open buffers are `Zeroizing` with room for the tag, so they never move and leave a copy. The cipher's key schedule is wiped with `aes-gcm`'s `zeroize` feature. A driver's copy of a bound parameter is the ciphertext.

Limit: [how many seals one key may make](seal-limit.md).
