# Tests

Run `cargo test -p orch-thread-token`.

- **`tests/vectors.rs`** holds two known-answer vectors: a fixed key, claims and time, and the token they give. Python (`hmac`, `hashlib`, `base64`, 2026-10-01), sharing no code with this crate, computed them. They are in [`thread-tools-v1`](../../../../docs/api/thread-tools-v1/trying-it.md#known-answer-vectors). The file also checks:
  - the `kid` and the lifetime's boundaries (valid from 30 s before `iat` to 29 s after `exp`);
  - every header a forger with the key could write is refused by the header alone;
  - disagreeing claims are refused even when signed;
  - `Debug` never shows a key or token.
- **`tests/upload.rs`** holds a known-answer vector for the upload id (Python, 2026-10-14, with the made-up key 1 of `vectors.rs`). An id reads back with the current and previous key and never with another. No one-character change is accepted. An id is not a token and a token is not an id. The domain line is signed.
- **`tests/properties.rs`** (proptest) checks three things. What is minted reads back. No one-character change, deletion or insertion is accepted. Garbage is refused without a panic.
