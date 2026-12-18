# Tests

Run `cargo test -p orch-identity`.

- **`tests/vectors.rs`** holds known-answer vectors. A fixed seed, key, claims and time give an exact assertion and JWKS. Python (`cryptography`, `hmac`, 2026-12-10) computed them with no code shared with this crate, and they are written in [`person-v1.md`](../../../../docs/api/person-v1.md#known-answer-vectors). The file also checks that:
  - the pseudonym is pinned;
  - every header a forger could write is refused (`none`, `HS256`, another `typ`, extra members, a missing `kid`, a key outside the set);
  - the lifetime's boundaries hold;
  - claims that disagree, or carry another member, are refused even when signed;
  - a JWKS key of another type is left out;
  - `Debug` never shows a key or token.
- **`tests/properties.rs`** (proptest) checks four things. What is minted reads back. No one-character change is accepted. Another key never reads an assertion. Garbage is refused without a panic.
