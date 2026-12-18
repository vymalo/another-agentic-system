# Tests

Run `cargo test -p orch-signed-request`. It runs the crate with feature `verify`.

**`tests/vectors.rs`** holds the worked example byte for byte. `tests/vectors/v1.json` has a throwaway seed, a request and the 379 bytes `cratestack-cose` 0.17.2 wrote on 2026-11-02. They are also in [the contract page](../../../../docs/api/signed-tool-requests-v1/time.md#worked-example), and a test fails when page and file disagree. It also checks:

- The receiving side accepts it, with the skew on both sides of the lifetime.
- Each check fails in its own place. The cases are a bad header, a wrong key or signature and a damaged object. Others are another audience, a time outside the lifetime, and another method, path or body.
- The thread and owner are bound by the signature.
- A lifetime over 60 s, or an `exp` before `iat`, is refused. A `GET` and a `DELETE` bind the digest of nothing.
- Sixty-four headers get sixty-four distinct `cti`s.
- Every signer limit holds. A PKCS#8 PEM is read, and anything else is refused without quoting it.
- At most two keys are pinned, and both verify during a rotation.

The doctest of `src/lib.rs` signs and verifies a request. [The cratestack tests](cratestack-test.md) use the library as a tool server would.
