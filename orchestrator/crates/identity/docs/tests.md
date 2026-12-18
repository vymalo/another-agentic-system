# Tests

`cargo test -p orch-identity`:

- **`tests/vectors.rs`:** known-answer vectors. A fixed seed, key, claims and time give an exact assertion and JWKS. Python (`cryptography`, `hmac`, 2026-12-10) computed them with no code shared with this crate. They are written in [`person-v1.md`](../../../../docs/api/person-v1.md#known-answer-vectors). It also pins the pseudonym. Refuses every header a forger could write (`none`, `HS256`, another `typ`, extra members, a missing `kid`, a key outside the set). Checks the lifetime's boundaries. Refuses claims that disagree or carry another member, even signed. Leaves out a JWKS key of another type. And `Debug` never shows a key or token.
- **`tests/properties.rs`** (proptest): what is minted reads back; no one-character change is accepted; another key never reads an assertion; garbage is refused without a panic.
