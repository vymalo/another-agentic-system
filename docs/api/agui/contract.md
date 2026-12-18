# AG-UI: the schema contract

Part of the [AG-UI binding](../agui.md).

[`chat.cstack`](../../../orchestrator/schema/chat.cstack) describes the routes as the procedures `runAgent`, `connectThread` and `getAgentCapabilities` ([reference](../reference.md)). A client calls `POST /rpc/procedure.<name>` ([ADR 0125](../../architecture/09-architecture-decisions.md)).

- **The run input stays JSON.** `runAgent` takes the AG-UI `RunAgentInput` as `body`, typed `Json`: its messages are a union the schema language cannot say.
- **Streams.** `runAgent`, `connectThread` and `connectSharedThread` stream `AguiFrame` ([ADR 0118](../../architecture/09-architecture-decisions.md)): `[1, id, event]` an event (`id` is the resume `seq`), `[2, seq]` a cursor, `[6]` a keep-alive. A refusal before the first frame is the stream's one item, an error.
- No operation returns the log's own `Event`.
