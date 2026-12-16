# orch-rpc

The chat API as CrateStack RPC ([ADR 0125](../../../docs/architecture/09-architecture-decisions.md)): the server side of the
schemas in [`orchestrator/schema`](../../schema), whose client side is [`orch-sdk`](../sdk/README.md). The orchestrator serves the
chat API **only** this way since 0.18, a hard cutover.

| Module | Schema | Mounted at | Behind |
|---|---|---|---|
| `orch_rpc::chat` | `schema/chat.cstack`, 92 procedures | `/rpc/procedure.<name>` | the identity layer |
| `orch_rpc::public` | `schema/public.cstack`, 5 procedures | `/public/rpc/procedure.<name>` | the public routes' rate limit, no identity |

## Where it sits

It depends on [`orch-ports`](../ports/README.md) (the `Principal` it carries) and [`orch-agui-proto`](../agui-proto/README.md)
(the compact stream it decodes), and on CrateStack's server facade `cratestack-api` 0.23.1 (`db = None`: no database). It does
**not** depend on [`orch-api`](../api/README.md): `orch-api` depends on it, builds the router of its handlers and hands it in as an
`axum::Router`.

## How a procedure runs

`chat_router(internal)` and `public_router(internal)` build the CrateStack routers. They speak CBOR and JSON, and serve compact field keys to a client that offers them.

Each procedure is a **forwarder**. It turns its arguments back into the request that a handler of the HTTP edge serves. It sends that request to `internal` with `tower::ServiceExt::oneshot`, **on a task of its own**. So the handler's stack starts at the base of a worker's, not on top of the generated dispatcher's. In a debug build that dispatcher has a frame of about 600 KiB that grows with each procedure. The task is aborted when the call is dropped. It turns the answer back into the output.

One table per schema (`CHAT`, `PUBLIC`, in `src/registry.rs`) is the whole mapping, with a row per procedure. A row gives the verb and path of the handler, where `{placeholders}` are arguments of that name. It says which optional arguments are query parameters. It says which are headers: `promptUserSignature` is `Prompt-User-Signature` and `lastEventId` is `Last-Event-ID` and `deviceId` is `X-Vymalo-Device` (of `connectThread` only). It says whether the argument `body` is the JSON body. A `macro_rules!` writes the 88 methods of the generated `ProcedureRegistry` from it.

- **The request.** Path values are escaped as one segment. The query holds the arguments that are not `null`. The body is `args.body` with every `null` object member dropped, at any depth. CrateStack writes an absent optional as `null`, and several REST bodies refuse it. The body is sent as `application/json`.
- **The caller.** `ChatAuth` reads the `Principal` that the identity layer put in the request's extensions. It carries it in the `CratestackContext`. The one claim `id`, which the schema's `auth Caller` names, is what `@allow(auth() != null)` tests. The whole principal is JSON in the extension `orch.principal`. The forwarder puts it back in the extensions of the request to `internal`, which is the router **in front of** the identity layer. A call with no principal is `Unauthorized`. `PublicAuth` is nobody.
- **The answer.** A 2xx JSON body is the output: `{}` for a 202 or a 204, and a JSON array for a list. A non-2xx Problem is the error of the same status class. 400 and 413 are `BadRequest`, and 401 and 403 are refusals. 404, 406, 409, 412 (and 426), 415, 422 (`Validation`), 429, 503 and 504 have their own. A 5xx is `Internal`. The Problem's `code` leads the message as `<code>: <detail>`, and is in `details.code` of a 401 or a 403. The Problem's other members are the `details` of the error, whatever the status: `at`, `offset`, `question`, `rule`, `offered`, `limit`, `inUse`, `max`, `reason` and `minClientVersion`. CrateStack 0.23.1 carries them (`CratestackError::with_details`). An error that a stream carries before its first frame has no details.
- **The streams.** `runAgent` and the three connects ask the handler for `application/cbor-seq` (ADR 0118, `agui/1`). They decode its body incrementally (`orch_agui_proto::compact::Decoder`) and yield each item as it arrives. `[1, id, event]` is `AguiFrame{kind: event}`, `[2, seq]` is `{kind: cursor}` and `[6]` is `{kind: keepalive}`. CrateStack answers a stream before its first item. A refusal from the handler (a 404, a 409, a 422) is therefore the stream's one item. That item is an error with the code and the message. The HTTP status is 200.
- **Files** (ADR 0133). `exportThread`, `readArtifact`, `readSharedArtifact`, `readFile` and `readPublicSharedArtifact` answer a stream of `FileFrame`. The handler's answer is read as it comes. Its headers (`Content-Type`, `Content-Disposition`, `Cache-Control`, `ETag`, `Content-Length`) become the `head` item. Then come `data` items of at most 256 KiB (`forward::MAX_PIECE_BYTES`). A `3xx` with a `Location` is one `redirect` item. A refusal is the first and only item, as for the AG-UI streams. `uploadAttachment` and `uploadFile` take the argument `data` (`Bytes`) as the raw body of the request. `mediaType` becomes its `Content-Type`, and `filename` the `filename` of its `Content-Disposition`. `Route::upload` and `Route::file` mark these procedures. The file never becomes a JSON value, which keeps a 10 MiB file out of a 10-million-member array. The body of `/rpc` is at most `MAX_BODY_BYTES` (16 MiB), because a file is sent as CBOR.
- **Headers.** Every answer of the signed-in schema is `Cache-Control: private, no-store` and `X-Robots-Tag: noindex, nofollow`. A stream adds `no-transform` and `X-Accel-Buffering: no`.

## What the old route had that a procedure does not

- The headers of an answer: `Retry-After`, `Location` and `ETag`.
- The status of a success. `201`, `202` and `204` are `200`.
- An HTTP status for a refusal before a stream.
- A refusal of a body member that the type does not name. The types drop it, where the REST body refused it.
- The detection of a body that carries the same member twice.
- The difference between an absent member and `null`.

## The `testing` feature

`orch_rpc::testing::Client` has the shape of `reqwest::Client`. It sends the calls of the old REST and AG-UI routes as the procedure calls that replaced them. It reads the table of this crate the other way round. It answers as the old route did. A success is `200` with an absent member left out. An error is a Problem. A stream is the SSE that the AG-UI route sent.

The tests of `orch-api` and `orch-surface-agui` use it, so they keep their words and prove their behaviour through `/rpc`. A path that is no procedure's (a path that was removed) is sent as it is. An upload goes as CBOR. A file comes back as the route answered it. That is `200` with the bytes and the head's headers, or `302` with `Location` for a redirect. The feature is never enabled in a build.

## Tests

`cargo test -p orch-rpc` runs `tests/forward.rs`. It drives the routers with a fake handler behind them. The arguments become the path, the query, the headers and the body. Each status maps. A stream shows its first frame before the body ends, and reads a frame cut into single bytes. A refusal before a stream is checked. A call with no identity is refused. JSON and CBOR answer the same value. The unit tests of the route and error mapping run too. `tests/stack_headroom.rs` runs a call whose handler uses 700 KiB of stack on a thread of 1.25 MiB. A forwarder that stacked the handler on the dispatcher aborts there, not in production. Keep the stack of that test; do not raise it.

## Build profile

The workspace `Cargo.toml` builds this crate with `opt-level = 1` in the `dev` profile (`[profile.dev.package.orch-rpc]`), which the `test` profile inherits. The generated dispatcher has a frame of about 600 KiB at `opt-level = 0` that grows with each procedure. At level 1 it is much smaller. This is a second guard beside the handler's own task, not a replacement for it. The cost is a slower build of this one crate in debug (about 40 s more after a change to it). Release builds, and so the image of the e2e stack, are already optimised.

The generated client against the real router is `orch-api`'s `tests/sdk_parity.rs`.
