# Tests

`cargo test -p orch-identity`:

- **`tests/vectors.rs`:** known-answer vectors. A fixed seed, key, claims and time give an exact assertion and JWKS, computed by Python (`cryptography`, `hmac`, 2026-12-10) with no code shared with this crate and written in [`person-v1.md`](../../../../docs/api/person-v1.md#known-answer-vectors). It also pins the pseudonym; refuses every header a forger could write (`none`, `HS256`, another `typ`, extra members, a missing `kid`, a key outside the set); checks the lifetime's boundaries; refuses claims that disagree or carry another member, even signed; leaves out a JWKS key of another type; and `Debug` never shows a key or token.
- **`tests/properties.rs`** (proptest): what is minted reads back; no one-character change is accepted; another key never reads an assertion; garbage is refused without a panic.
