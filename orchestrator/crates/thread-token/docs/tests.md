# Tests

`cargo test -p orch-thread-token`:

- **`tests/vectors.rs`:** two known-answer vectors (a fixed key, claims and time, and the token they give), computed with an implementation sharing no code with this one (Python `hmac`, `hashlib`, `base64`, 2026-10-01) and written in [`thread-tools-v1`](../../../../docs/api/thread-tools-v1/trying-it.md#known-answer-vectors). Also the `kid`; the lifetime's boundaries (valid from 30 s before `iat` to 29 s after `exp`); every header a forger with the key could write (`none`, `HS512`, `typ` variants, extra members, a missing `kid`) refused by the header alone; disagreeing claims refused even when signed; key and issuer checks; `Debug` never shows a key or token.
- **`tests/upload.rs`:** a known-answer vector (Python, 2026-10-14, the made-up key 1 of `vectors.rs`); an id reads back with the current and previous key, never with another; no one-character change is accepted; truncated, extended and malformed ids; an id is not a token and a token not an id; the domain line is signed; disagreeing claims are neither minted nor read; the longest id fits the bound.
- **`tests/properties.rs`** (proptest): what is minted reads back; no one-character change, deletion or insertion is accepted; another key never reads a token; the lifetime is the claims' plus the skew; garbage is refused without a panic.
