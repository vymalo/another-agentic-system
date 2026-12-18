# Tests

`cargo test -p orch-sdk`:

- **`tests/schema.rs`:** the procedures of both schemas are exactly the 48 operations of the test's list. The four streams are the four AG-UI operations. The server's route tables (`orch_rpc::CHAT`, `PUBLIC`) name exactly these procedures and ask for the four streams as `application/cbor-seq`. A client (also with compact keys) is built against `http://localhost:1` without sending anything.
- **`tests/wire.rs`:** the chat API's examples read into the generated types and write back unchanged, and the points in [what a schema cannot say](limits.md) are pinned.
