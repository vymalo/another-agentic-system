# orch-rpc

The chat API as CrateStack RPC ([ADR 0124](../../../docs/architecture/09-architecture-decisions.md)): the server side of the
schemas in [`orchestrator/schema`](../../schema), whose client side is [`orch-sdk`](../sdk/README.md). The orchestrator serves the
chat API **only** this way since 0.18, a hard cutover.

| Module | Schema | Mounted at | Behind |
|---|---|---|---|
| `orch_rpc::chat` | `schema/chat.cstack`, 44 procedures | `/rpc/procedure.<name>` | the identity layer |
| `orch_rpc::public` | `schema/public.cstack`, 4 procedures | `/public/rpc/procedure.<name>` | the public routes' rate limit, no identity |

## Where it sits

It depends on [`orch-ports`](../ports/README.md) (the `Principal` it carries) and [`orch-agui-proto`](../agui-proto/README.md)
(the compact stream it decodes), and on CrateStack's server facade `cratestack-api` 0.22.0 (`db = None`: no database). It does
**not** depend on [`orch-api`](../api/README.md): `orch-api` depends on it, builds the router of its handlers and hands it in as an
`axum::Router`.

## How a procedure runs

`chat_router(internal)` and `public_router(internal)` build the CrateStack routers (CBOR and JSON codecs; compact field keys
are served to a client that offers them). Each procedure is a **forwarder**: it turns its arguments back into the request a
handler of the HTTP edge serves, sends it with `tower::ServiceExt::oneshot` to `internal`, and turns the answer back into the
output. One table per schema (`CHAT`, `PUBLIC`, in `src/registry.rs`) is the whole mapping, a row per procedure: the verb and
path of the handler (`{placeholders}` are arguments of that name), which optional arguments are query parameters, which are
headers (`promptUserSignature` is `Prompt-User-Signature`, `lastEventId` is `Last-Event-ID`), and whether the argument `body` is
the JSON body. A `macro_rules!` writes the 48 methods of the generated `ProcedureRegistry` from it.

- **The request.** Path values are escaped as one segment. The query holds the arguments that are not `null`. The body is
  `args.body` with every `null` object member dropped, at any depth (CrateStack writes an absent optional as `null`, which
  several REST bodies refuse). It is sent as `application/json`.
- **The caller.** [`ChatAuth`] reads the `Principal` the identity layer put in the request's extensions and carries it in the
  `CratestackContext` (the one claim `id` the schema's `auth Caller` names, for `@allow(auth() != null)`, and the whole
  principal as JSON in the extension `orch.principal`). The forwarder puts it back in the extensions of the request to
  `internal`, which is the router **in front of** the identity layer. A call with no principal is `Unauthorized`.
  [`PublicAuth`] is nobody.
- **The answer.** A 2xx JSON body is the output (`{}` for a 202 or a 204, a JSON array for a list). A non-2xx Problem is the
  error of the same status class: 400 and 413 `BadRequest`, 401 and 403 refusals, 404, 406, 409, 412 (and 426), 415, 422
  `Validation`, 429, 503 and 504, a 5xx `Internal`. The Problem's `code` leads the message as `<code>: <detail>`, and is in
  `details.code` of a 401 or a 403. CrateStack 0.22 carries nothing else of a Problem on an error that is not a 401 or a 403.
- **The streams.** `runAgent` and the three connects ask the handler for `application/cbor-seq` (ADR 0118, `agui/1`),
  decode its body incrementally (`orch_agui_proto::compact::Decoder`) and yield each item as it arrives: `[1, id, event]` is
  `AguiFrame{kind: event}`, `[2, seq]` is `{kind: cursor}`, `[6]` is `{kind: keepalive}`. CrateStack 0.22 answers a stream before
  its first item, so a refusal from the handler (a 404, a 409, a 422) is the stream's one item, an error with the code and the
  message, and the HTTP status is 200.
- **Headers.** Every answer of the signed-in schema is `Cache-Control: private, no-store` (a stream adds `no-transform`, and
  `X-Accel-Buffering: no`) and `X-Robots-Tag: noindex, nofollow`.

## What the old route had that a procedure does not

The members of a Problem other than `code` (`at`, `offset`, `question`, `rule`, `offered`, `limit`, `inUse`, `max`, `reason`,
`minClientVersion`), the headers of an answer (`Retry-After`, `Location`, `ETag`), the status of a success (`201`, `202` and `204`
are `200`), an HTTP status for a refusal before a stream, a body member the type does not name (the types drop it, where the REST
body refused it), a body that carries the same member twice, and the difference between an absent member and `null`.

## The `testing` feature

`orch_rpc::testing::Client` has the shape of `reqwest::Client` and sends the calls of the old REST and AG-UI routes as the
procedure calls that replaced them, reading the table of this crate the other way round; it answers as the old route did
(a success is `200` with an absent member left out, an error a Problem, a stream the SSE the AG-UI route sent). The tests of
`orch-api` and `orch-surface-agui` use it, so they keep their words and prove their behaviour through `/rpc`. A path that is no
procedure's (the export, a download, a path that was removed) is sent as it is. Never enabled in a build.

## Tests

`cargo test -p orch-rpc`: `tests/forward.rs` drives the routers with a fake handler behind them (the arguments become the path,
the query, the headers and the body; each status maps; a stream shows its first frame before the body ends and reads a frame
cut into single bytes; a refusal before a stream; a call with no identity is refused; JSON and CBOR answer the same value), and
the unit tests of the route and error mapping. The generated client against the real router is `orch-api`'s `tests/sdk_parity.rs`.
