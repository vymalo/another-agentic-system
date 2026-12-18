# The API: CrateStack RPC, more

Part of [The API: CrateStack RPC](the-api-cratestack-rpc.md).

- **Streams** (`apiFrames`): `runAgent` and the connects answer a sequence of CBOR items. Each item is an `AguiFrame`: an event with the `id` that closes its group, a cursor, or a keep-alive. They are read one at a time as the bytes arrive (`application/cbor-seq`). The request is JSON and the items are CBOR. `stream-codec.ts` is pure JavaScript, because the browser build of `@cratestack/cbor` is WebAssembly, which the page's content security policy does not allow. A refusal before the stream opens is its one item, an `RpcRefusal` here.
  `ThreadAgent` feeds `frame.event` to the same AG-UI handling as before and resumes with `lastEventId` = the `id` of the last group.
- **Auth**: the requests go through the same authenticated `fetch`; the DPoP proof binds `POST` and `/rpc/procedure.<name>`.

Continued: [the-api-cratestack-rpc-3](the-api-cratestack-rpc-3.md).
