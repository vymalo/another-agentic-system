# The `testing` feature and tests

## `testing`

`orch_rpc::testing::Client` has the shape of `reqwest::Client`. It sends the calls of the old REST and AG-UI routes as the procedure calls that replaced them. It reads this crate's table the other way round. It answers as the old route did. A success is `200` with an absent member left out. An error is a Problem. A stream is the SSE the AG-UI route sent. A path that is no procedure's is sent as it is. An upload goes as CBOR. A file comes back as `200` with the bytes and the head's headers, or as `302` with `Location`.

The tests of `orch-api` and `orch-surface-agui` use it, so they keep their words and prove their behaviour through `/rpc`. It is never enabled in a build.

## Tests

`cargo test -p orch-rpc` runs `tests/forward.rs` with a fake handler behind the routers.

- Arguments become the path, query, headers and body, and each status maps.
- A stream shows its first frame before the body ends, and reads a frame cut into single bytes.
- A refusal before a stream, and a call with no identity, are refused.
- JSON and CBOR answer the same value.

`tests/stack_headroom.rs` runs a call whose handler uses 700 KiB of stack on a 1.25 MiB thread. A forwarder that stacked the handler on the dispatcher aborts there, not in production. Do not raise that stack.

`tests/dispatcher_stack.rs` runs one call of each module (`conversation`, `collab`, `agents`, `identity`, `public`) on a 1 MiB thread. A generated dispatcher whose frame grows past that aborts the test. Do not raise the budget; split the module.

`tests/schema_modules.rs` keeps the [five modules](modules.md) equal to `chat.cstack`. Every part is in one module. The files are what the generator writes. The procedures and their contract digests are the same. The route tables match. A module has at most 40 procedures.

`tests/front.rs` runs the front router. A call reaches its module. An unknown op gets the `404` of CrateStack. A batch of one module runs, and a batch of two gets a `400`.

`tests/contract_lock.rs` guards the [contract lock](contract-lock.md).

- Each schema is in its lock.
- Every recorded release's procedure is one the compiled server accepts.
- Over the real router, an installed app of an older release is served and reads an answer that carries newer fields.
- A made-up digest is still refused.

The generator lives in the same file: `ORCH_UPDATE_CONTRACT_LOCK`, and the ignored test `record_released_contracts`.
