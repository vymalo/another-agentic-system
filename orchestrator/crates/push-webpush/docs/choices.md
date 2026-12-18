# What is chosen here

- `Urgency` is `high` for `needs_you` and `idle`, `normal` otherwise.
- The `Topic` is 24 octets of an HKDF output over the thread and class, keyed with the device's authentication secret. So a push service cannot read a thread from it or link two devices.
- The plaintext is padded to a multiple of 256 octets (RFC 8188 allows it after the delimiter). So its length does not tell `needs_you` from `done`.
- A VAPID token lives 12 hours (RFC 8292 allows 24).

## Dependencies

`p256` 0.14 and `hkdf` 0.13 (RustCrypto) do ECDH, ECDSA and HKDF, on `sha2` 0.11, which `p256` already needs. Also `aes-gcm` (the sealed secrets' cipher), `reqwest` with rustls on aws-lc-rs (the process's one TLS backend) and `getrandom`. `hkdf` is the only crate the lock file gains. All are `MIT OR Apache-2.0`, which `deny.toml` allows.
