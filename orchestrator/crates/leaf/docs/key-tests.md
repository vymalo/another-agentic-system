# The key and tests

**The key.** `adam-leaf` makes the Ed25519 key in memory, never writes it to a file or the environment, and has no accessor for the private half. A log line names the `kid`, never a key, token or body. The `files` source is for tests and operators with their own tooling; a deployment uses `issuer`.

**Tests** (`cargo test -p orch-leaf`): a call signed as a single message and as a stream verifies with `adam_cose_stream` under the leaf's key and fails under another key, path or method; each call has a fresh nonce and `exp` never passes the leaf's end; a missing or ended leaf is not ready and signs nothing; after a start from memory no private key is in the environment or on disk. The `testkit` feature has `TestLeaf` (a hand-written key and certificate for the `files` source) and an in-memory source.
