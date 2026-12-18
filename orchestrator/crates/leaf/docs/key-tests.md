# The key and tests

## The key

`adam-leaf` makes the Ed25519 key in memory. It never writes the key to a file or the environment, and has no accessor for the private half. A log line names the `kid`, never a key, token or body. The `files` source is for tests and for operators with their own tooling. A deployment uses `issuer`.

## Tests

`cargo test -p orch-leaf` checks that:

- A call signed as a single message, and one signed as a stream, verify with `adam_cose_stream` under the leaf's key. Both fail under another key, path or method.
- Each call has a fresh nonce, and `exp` never passes the leaf's end.
- A missing or ended leaf is not ready and signs nothing.
- After a start from memory, no private key is in the environment or on disk.

The `testkit` feature has `TestLeaf`, a hand-written key and certificate for the `files` source, and an in-memory source.
