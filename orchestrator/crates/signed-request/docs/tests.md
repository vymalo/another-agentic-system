

# Tests

`cargo test -p orch-signed-request` (runs the crate with feature `verify`).

**`tests/vectors.rs`:** the worked example byte for byte (`tests/vectors/v1.json`: a throwaway seed, a request and the 379 bytes `cratestack-cose` 0.17.2 wrote on 2026-11-02, also in [the contract page](../../../../docs/api/signed-tool-requests-v1/time.md#worked-example); a test fails when page and file disagree). It also checks:

- the receiving side accepts it, with the skew on both sides of the lifetime;
- each check fails in its own place: a missing, repeated, over-long or non-base64url header, a query, a `Content-Encoding`; another key, no key, a flipped bit in the signature, payload or protected header, trailing bytes, another tag, a cut object, a non-minimal head, a non-empty unprotected header, another algorithm; another audience; a time outside the lifetime and skew; another method, path or body;
- the thread and owner are bound by the signature;
- a lifetime over 60 s or an `exp` before `iat` is refused, 60 accepted; `GET` and `DELETE` bind the digest of nothing; 64 headers get 64 distinct `cti`s;
- every signer limit; a PKCS#8 PEM read (CRLF, surrounding white space) and anything else refused without quoting it; at most two pinned keys, both verifying during a rotation.

**The doctest** of `src/lib.rs` signs and verifies a request.

Next: [the cratestack tests](cratestack-test.md).
