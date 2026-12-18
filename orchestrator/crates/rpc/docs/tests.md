# The `testing` feature and tests

## `testing`

`orch_rpc::testing::Client` has the shape of `reqwest::Client`. It sends the calls of the old REST and AG-UI routes as the procedure calls that replaced them, reading this crate's table the other way round, and answers as the old route did: a success is `200` with an absent member left out, an error is a Problem, a stream is the SSE the AG-UI route sent. A path that is no procedure's is sent as it is. An upload goes as CBOR. A file comes back as `200` with the bytes and the head's headers, or `302` with `Location`.

The tests of `orch-api` and `orch-surface-agui` use it, so they keep their words and prove their behaviour through `/rpc`. It is never enabled in a build.

## Tests

`cargo test -p orch-rpc` runs `tests/forward.rs` with a fake handler behind the routers: arguments become path, query, headers and body; each status maps; a stream shows its first frame before the body ends and reads a frame cut into single bytes; a refusal before a stream; a call with no identity is refused; JSON and CBOR answer the same value. The route and error mapping unit tests run too.

`tests/stack_headroom.rs` runs a call whose handler uses 700 KiB of stack on a 1.25 MiB thread. A forwarder that stacked the handler on the dispatcher aborts there, not in production. Do not raise that stack.
