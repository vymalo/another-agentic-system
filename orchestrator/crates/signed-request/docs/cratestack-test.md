# The cratestack tests

**`tests/cratestack.rs`** uses `cratestack-cose` directly, as a tool server would: the real `open_claims`, with the library's resolver, opens what the orchestrator signs for stretching inputs (empty body, 100 000 bytes, non-ASCII owner, longest path and owner, nil and maximal thread) and returns the `kid`, algorithm, four claims and five members in order; another `typ` and `external_aad` are refused; the library's `Ed25519Signer` writes the vector's bytes; the reference verifier accepts what that signer signs and answers `WrongType` for another `typ`.
