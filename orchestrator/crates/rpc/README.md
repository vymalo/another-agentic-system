# orch-rpc

The chat API as CrateStack RPC ([ADR 0125](../../../docs/architecture/09-architecture-decisions.md)): the server side of the schemas in [`orchestrator/schema`](../../schema), whose client is [`orch-sdk`](../sdk/README.md). Since 0.18 the orchestrator serves the chat API only this way.

| Module | Schema | Mounted at | Behind |
|---|---|---|---|
| `orch_rpc::conversation`, `collab`, `agents`, `identity` | `schema/chat.cstack` as four modules in `schema/modules/`, 118 procedures | `/rpc/procedure.<name>` | the identity layer |
| `orch_rpc::public` | `schema/public.cstack`, 5 procedures | `/public/rpc/procedure.<name>` | the public routes' rate limit, no identity |

It depends on [`orch-ports`](../ports/README.md) (the `Principal`), [`orch-agui-proto`](../agui-proto/README.md) (the compact stream it decodes) and CrateStack's `cratestack-api` 0.25.0 (`db = None`). It does not depend on [`orch-api`](../api/README.md): `orch-api` builds its handlers' router and hands it in as an `axum::Router`.

`chat_router(internal)` and `public_router(internal)` build the routers; the chat router is one front over the four modules ([modules](docs/modules.md)). They speak CBOR and JSON and serve compact field keys to a client that offers them. Each procedure is a **forwarder**: see [how a procedure runs](docs/forwarding.md).

- [The four modules](docs/modules.md), and what a batch may hold
- [The caller](docs/caller.md), [answers and errors](docs/answers.md)
- [Streams and files](docs/streams-files.md)
- [What the old routes had](docs/old-routes.md)
- [The contract lock](docs/contract-lock.md): why an added field does not refuse installed apps, and when to record a generation
- [Testing feature and tests](docs/tests.md), [build profile](docs/build-profile.md)

The generated client against the real router is `orch-api`'s `tests/sdk_parity.rs`.
