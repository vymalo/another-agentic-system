# The receiving side (feature `verify`)

`verify::Verifier::new(audience, skew_secs).pin(public_key)` is the contract's reference for the orchestrator's tests and a Rust tool server. It runs checks 1 to 5: the header; check 2 by `open_claims` itself (the strict object, `typ`, a pinned key found by `kid`, the signature; pinned keys are Ed25519, so an object naming another algorithm does not verify); the audience; the time; the request (method, path, SHA-256 of the body in constant time).

- At most two keys are pinned; `pin` refuses bytes that are not an Ed25519 key (`VerifyError::InvalidKey`).
- `.verify(&[header values], &Incoming, now).await` returns `Verified { kid, cti, iat, exp, keep_until, thread, owner }` or the first `VerifyError`, whose `.check()` is the contract's check number.
- It leaves to the caller what needs state or policy: check 6 (record `(kid, cti)` until `keep_until`, refuse a second sight) and check 7 (authorise the owner).
