# The contract

[`chat.cstack`](../../../../orchestrator/schema/chat.cstack) describes these routes as the procedures `runAgent`, `connectThread` and `getAgentCapabilities`, beside the resource API ([reference](../../reference.md)). A client calls `POST /rpc/procedure.<name>` ([ADR 0125](../../../architecture/09-architecture-decisions.md)); the `/agui/*` routes themselves are gone.

- **The run input stays JSON.** `runAgent` takes the AG-UI `RunAgentInput` as its argument `body`, typed `Json`: its messages are a union the schema language cannot say. The vendored schema `orchestrator/crates/agui-proto/schema/ag-ui-1.0.schema.json` is not copied into the contract.
- **Streams.** `runAgent`, `connectThread` and `connectSharedThread` are streams of `AguiFrame`, the compact items of [ADR 0118](../../../architecture/09-architecture-decisions.md). `[1, id, event]` is an event (`id` is the resume `seq`), `[2, seq]` a cursor, `[6]` a keep-alive. A refusal before the first frame is the stream's one item, an error.
- **Removed operations.** `createThread`, `postMessage`, `listEvents` and `streamEvents` are gone. No operation returns the log's own `Event`; the log is what this document projects.
