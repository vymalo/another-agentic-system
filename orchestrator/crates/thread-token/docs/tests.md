# Tests

`cargo test -p orch-thread-token`:

- **`tests/vectors.rs`:** two known-answer vectors: a fixed key, claims and time, and the token they give. An implementation sharing no code with this one (Python `hmac`, `hashlib`, `base64`, 2026-10-01) computed them, and they are written in [`thread-tools-v1`](../../../../docs/api/thread-tools-v1/trying-it.md#known-answer-vectors). Also the `kid`. The lifetime's boundaries (valid from 30 s before `iat` to 29 s after `exp`). Every header a forger with the key could write (`none`, `HS512`, `typ` variants, extra members, a missing `kid`) refused by the header alone. Disagreeing claims refused even when signed. Key and issuer checks. `Debug` never shows a key or token.
- **`tests/upload.rs`:** a known-answer vector (Python, 2026-10-14, the made-up key 1 of `vectors.rs`). An id reads back with the current and previous key, never with another. No one-character change is accepted. Truncated, extended and malformed ids. An id is not a token and a token not an id. The domain line is signed. Disagreeing claims are neither minted nor read. The longest id fits the bound.
- **`tests/properties.rs`** (proptest): what is minted reads back. No one-character change, deletion or insertion is accepted. Another key never reads a token. The lifetime is the claims' plus the skew. Garbage is refused without a panic.
