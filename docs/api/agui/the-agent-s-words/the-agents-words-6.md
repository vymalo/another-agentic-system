# AG-UI binding: The agent's words (6 of 11)

[All parts](../the-agent-s-words.md)

The goldens [`turn-output.agui.json`](../../examples/agui/turn-output.agui.json) (a sentence before a tool call, a step, the
announced answer, the closing line as working text and the status that keeps it) and its log
[`turn-output.events.json`](../../examples/turn-output.events.json) show it.

### Live text

The words of a reply that is still being written ([ADR 0027](../../../architecture/09-architecture-decisions.md),
fed by the A2A extension `text-stream/v1`) are shown **while they are written**, and are in the log only once, final.
They travel as frames that are **not a fold of the log**: they are made per connection, beside the projection, by a
pure overlay (`LiveOverlay` of `orch-agui-projection`), and they never change what the projection says. A client that
ignores them still reads every reply, whole, when the log says it.

| What happened | Frames |
|---|---|
| A piece of reply `S` that starts at offset 0, with the invocation open | `TEXT_MESSAGE_START{messageId:S, role:"assistant", name:agentId, subagentRunId, metadata:{"vymalo.actor", "vymalo.live":{}}}` → `TEXT_MESSAGE_CONTENT{delta, subagentRunId, metadata:{"vymalo.live":{offset}}}` |
