# Tests

Run `cargo test -p orch-prompt-envelope`.

- `tests/binding.rs` checks the shared vectors of `p` ([`tests/vectors/`](../tests/vectors/README.md)). A JSON body and a CBOR body give one props hash and one `p`, and changing any request member changes `p`.
- `tests/intake.rs` checks the `iat` window (300 s old, 60 s ahead) and a `p` that is not the request's. It also checks a malformed envelope, the error codes, and who must sign. `Debug` of a checked envelope holds no value.
- `tests/jcs.rs` checks the canonical form: UTF-16 member order, escapes, nesting, RFC 8785 appendix B's numbers and the hash.
- `src/envelope.rs` checks an envelope as a `COSE_Sign1` of the platform's profile, and each way out of it.
- The doctest of `src/lib.rs` builds a binding and changes it.
