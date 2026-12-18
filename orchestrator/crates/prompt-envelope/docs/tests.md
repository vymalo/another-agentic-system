# Tests

`cargo test -p orch-prompt-envelope`:

- **`tests/binding.rs`:** the shared vectors of `p` ([`tests/vectors/`](../tests/vectors/README.md)), the `jcs-edges` case included. A JSON and a CBOR run body give one props hash and one `p`. Each request member changed once changes `p`.
- **`tests/intake.rs`:** the `iat` window (300 s old, 60 s ahead). A `p` that is not the request's. A malformed envelope. Error codes and reasons. `Debug` of a checked envelope holds no value. Who must sign.
- **`tests/jcs.rs`:** members sorted by UTF-16, not code point. The escapes. Nesting. RFC 8785 appendix B's number samples and numbers as a request parses them. The hash form.
- **`src/envelope.rs`:** an envelope as a `COSE_Sign1` of the platform's profile, and each way out of it.
- **The doctest of `src/lib.rs`:** a binding built, and changed once its content is.
