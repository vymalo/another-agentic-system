# Running an agent (AG-UI)

[Index](../reference.md).

Running an agent, following a thread live, its history and an agent's capabilities.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `runAgent` | stream | Runs an agent on a message and streams the frames of the run. | `agentId`: `String`, `body`: `Json`, `promptUserSignature?`: `String` | stream of `AguiFrame` |
| `connectThread` | stream | Follows a thread live and streams its frames, from a point if given. | `threadId`: `String`, `lastEventId?`: `Int`, `mode?`: `ConnectMode`, `deviceId?`: `String` | stream of `AguiFrame` |
| `connectSharedThread` | stream | Follows a shared thread live and streams its frames. | `token`: `String`, `lastEventId?`: `Int`, `mode?`: `ConnectMode` | stream of `AguiFrame` |
| `getThreadHistory` | query | Reads a page of a thread's history. | `threadId`: `String`, `before?`: `Int`, `limit?`: `Int`, `since?`: `Int`, `after?`: `Int` | `HistoryPage` |
| `getSharedThreadHistory` | query | Reads a page of a shared thread's history. | `token`: `String`, `before?`: `Int`, `limit?`: `Int`, `since?`: `Int`, `after?`: `Int` | `HistoryPage` |
| `getAgentCapabilities` | query | Reads what an agent can do. | `agentId`: `String` | `AgentCapabilities` |
